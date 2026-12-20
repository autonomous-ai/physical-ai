#!/usr/bin/env python3
"""Tests for check.py: each scene passes on a recording that has what it must,
and fails on one that breaks it. Synthetic recordings in record-all's format.

    python3 -I check-test.py
"""
import base64
import contextlib
import io
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import check  # noqa: E402

S = 1_000_000  # one second in microseconds


class Recording:
    def __init__(self):
        self.rows = [{"recording": {"format": 1, "boot": None, "recv_us": 0, "recv_unix_ms": 0}}]

    def add(self, at_s, topic, payload, clock="pai-sim-scene", **extra):
        at = int(at_s * S)
        row = {"n": len(self.rows), "recv_us": at,
               "header": {"topic": topic, "at_us": at, "clock": clock},
               "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()}
        row.update(extra)
        self.rows.append(row)
        return self

    def world(self, at_s, speaking=False, open_="settled", stand="standing"):
        return self.add(at_s, "world/state", {"people": [{"track": 1, "speaking": speaking}], "open": open_,
                                              "self": {"posture": {"stand": stand, "share": 100}}})

    def outcome(self, at_s, ask, cause, took_ms=800, who="voice", outcome="did", what="say"):
        return self.add(at_s, "robot/outcome", {"ask": ask, "cause": cause, "who": who, "what": what,
                                                "outcome": outcome, "why": None, "by": None,
                                                "at_us": int(at_s * S), "took_ms": took_ms})

    def run(self, scene, *more):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "rec.jsonl")
            with open(path, "w") as out:
                for row in self.rows:
                    out.write(json.dumps(row) + "\n")
            argv = [scene, path] + [a.replace("{dir}", folder) for a in more]
            for name, content in getattr(self, "files", {}).items():
                with open(os.path.join(folder, name), "w") as out:
                    out.write(content)
            printed = io.StringIO()
            with contextlib.redirect_stdout(printed):
                status = check.main(argv)
            return status, printed.getvalue()


def line_scene(speech_at=1.5, text="Hey Lamp, what time is it?", decisions=1, leak=False):
    r = Recording().world(0.5).add(1.0, "voice/heard", {"text": text, "finished": True})
    for k in range(decisions):
        r.add(1.2 + k * 0.1, "mind/decision", {"id": f"d{k}", "cause": "line", "cause_id": "l1", "acts": [],
                                               "said": True, "quiet": None,
                                               **({"note": text} if leak else {})})
    return r.outcome(speech_at + 0.8, "a1", "d0", took_ms=800)


def reminder_scene(say_at=6.0, took_ms=1000, twice=False, go_while_speaking=False, renewed_after=False, wait=True):
    r = Recording()
    r.world(0.0, speaking=False).world(2.0, speaking=True).world(5.0, speaking=False)
    owed = {"impulses": [{"id": "i1", "skill": "reminders", "kind": "owed", "words": True, "plain": "Time for the call."}]}
    last = 12 if renewed_after else int(say_at) + 1
    for t in range(3, last + 1):
        r.add(t, "skills/impulses", owed)
    if wait:
        r.add(3.1, "policy/decisions", {"impulse": "i1", "verdict": "wait", "why": "speaking"})
    r.add(4.0 if go_while_speaking else 5.2, "policy/decisions", {"impulse": "i1", "verdict": "go", "why": "opening", "to": "mind"})
    r.outcome(say_at + took_ms / 1000, "a1", "i1", took_ms=took_ms)
    if twice:
        r.outcome(say_at + 3, "a2", "i1")
    return r


def hello_scene(go_open="arrived", speaking_at_go=False):
    r = Recording()
    r.add(1, "world/events", {"kind": "left", "at_us": S}).add(400, "world/events", {"kind": "arrived", "at_us": 400 * S})
    r.world(400.5, speaking=speaking_at_go, open_=go_open)
    hello = {"impulses": [{"id": "h1", "skill": "welcome-back", "kind": "moment", "words": True, "plain": None}]}
    r.add(401, "skills/impulses", hello).add(402, "skills/impulses", hello)
    r.add(402.5, "policy/decisions", {"impulse": "h1", "verdict": "go", "why": "opening", "to": "mind"})
    r.add(402.6, "mind/decision", {"id": "m1", "cause": "moment", "cause_id": "h1", "acts": [], "said": True, "quiet": None})
    return r.outcome(404, "a9", "m1", took_ms=1000)


FAILED = []


def expect(name, got, status, needle=None):
    code, printed = got
    ok = code == status and (needle is None or needle in printed)
    print(("ok   " if ok else "FAIL ") + name)
    if not ok:
        FAILED.append(name)
        print(printed)


def main():
    expect("line: passes", line_scene().run("line"), 0)
    expect("line: a late answer fails", line_scene(speech_at=4.5).run("line"), 1, "FAIL in-time")
    expect("line: two decisions fail", line_scene(decisions=2).run("line"), 1, "FAIL one-decision")
    expect("line: words on a contract topic fail", line_scene(leak=True).run("line"), 1, "FAIL no-words")
    r = line_scene()
    r.files = {"asked.jsonl": json.dumps({"body": {"messages": [{"role": "user", "content": "Hey Lamp, what time is it?"}]}}) + "\n"}
    expect("line: one model call passes", r.run("line", "--asked", "{dir}/asked.jsonl"), 0, "PASS one-model-call")
    r = line_scene()
    r.add(1.1, "robot/outcome", {"ask": "a1", "who": "body", "outcome": "did", "at_us": int(1.1 * S), "took_ms": 0})
    expect("an ask ended twice fails", r.run("line"), 1, "FAIL one-outcome-per-ask")
    r = line_scene()
    r.add(1.3, "world/state", {"people": []}, clock="9f0c-kernel-boot")
    expect("two clocks fail", r.run("line"), 1, "FAIL one-clock")

    p = line_scene(text="Hey Lamp, are you standing?")
    p.add(0.4, "body/posture", {"stand": "standing", "share": 100})
    expect("posture: passes", p.run("posture"), 0)
    p = line_scene(text="Hey Lamp, are you standing?")
    p.add(0.4, "body/posture", {"stand": "folded", "share": 0})
    expect("posture: a folded body fails", p.run("posture"), 1, "FAIL body-posture")

    expect("reminder: passes", reminder_scene().run("reminder"), 0)
    r = reminder_scene()
    for row in r.rows[1:]:
        if row["header"]["topic"] == "world/state":
            body = json.loads(base64.b64decode(row["payload_b64"]))
            body = {"someone_talking": body["people"][0]["speaking"], "open": body["open"]}
            row["payload_b64"] = base64.b64encode(json.dumps(body).encode()).decode()
    expect("reminder: today's someone_talking passes", r.run("reminder"), 0, "PASS due-while-speaking")
    expect("reminder: said twice fails", reminder_scene(twice=True).run("reminder"), 1, "FAIL said-once")
    r = reminder_scene()
    r.rows = [row for row in r.rows if row.get("header", {}).get("topic") != "robot/outcome"]
    r.outcome(7.0, "voice-line-6000000", None, took_ms=1000)
    r.outcome(7.1, "plain-i1", "i1", took_ms=1100, who="skills")
    expect("reminder: plain words owned by the skill's outcome pass", r.run("reminder"), 0, "PASS said-once")
    r = reminder_scene()
    r.rows = [row for row in r.rows if row.get("header", {}).get("topic") != "robot/outcome"]
    r.outcome(7.1, "plain-i1", "i1", took_ms=1100, who="skills", what="say.reminders")
    expect("reminder: the skill's say.<skill> outcome is the saying", r.run("reminder"), 0, "PASS said-once")
    r = reminder_scene()
    causes = [json.loads(base64.b64decode(row["payload_b64"]))["cause"] for row in r.rows[1:]
              if row["header"]["topic"] == "robot/outcome"]
    r.outcome(6.05, "glow-1", causes[0], took_ms=100, who="light", what="glow")
    r.outcome(6.1, "nod-1", causes[0], took_ms=300, who="body", what="nod")
    expect("reminder: a glow and a nod beside the words are no second saying", r.run("reminder"), 0, "PASS said-once")
    expect("reminder: a go while speaking fails", reminder_scene(go_while_speaking=True).run("reminder"), 1, "FAIL go-at-an-opening")
    expect("reminder: said over the person fails", reminder_scene(say_at=4.0).run("reminder"), 1, "FAIL not-over-the-person")
    expect("reminder: kept after it was said fails", reminder_scene(renewed_after=True).run("reminder"), 1, "FAIL not-kept-after")
    expect("reminder: no wait fails", reminder_scene(wait=False).run("reminder"), 1, "FAIL waited")
    expect("reminder-stalled: in time passes", reminder_scene(say_at=7.5, took_ms=500).run("reminder-stalled"), 0)
    expect("reminder-stalled: past 3 s fails", reminder_scene(say_at=8.5, took_ms=500).run("reminder-stalled"), 1, "FAIL plain-in-time")

    expect("hello: passes", hello_scene().run("hello"), 0)
    expect("hello: at the wrong opening fails", hello_scene(go_open="busy").run("hello"), 1, "FAIL hello-opening")
    expect("hello: while they speak fails", hello_scene(speaking_at_go=True).run("hello"), 1, "FAIL go-at-an-opening")

    print(f"{len(FAILED)} failed")
    return 1 if FAILED else 0


if __name__ == "__main__":
    sys.exit(main())
