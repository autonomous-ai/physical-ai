"""From a list's recordings to what the thinking knew at each step, for `cargo test -p pai-thought --lib asked_again` (tests/again.rs).

    python3 steps_of.py CASES.json … > STEPS.json        the words of the recordings are in it: it stays out of the repository

The recordings hold no `world/state` and no picture. So who is there is what the step itself wrote, a timer is there from the answer that set it until it
is due, and the talk lasts from the line heard until the voice has ended."""
import json, re, sys

LABELS = [("seeing", "seeing"), ("listening", "listening"), ("the people", "people"), ("the mood", "mood"), ("awareness", "awareness"), ("thought", "thought"),
          ("attending", None), ("habits", "habits"), ("action selection", "selection"), ("learning", "learning"), ("my notes", "notes")]
BODY = {"aim_down": "look: down", "aim_up": "look: up", "aim_left": "look: left", "aim_right": "look: right"}
ASKED = re.compile(r"(?i)\b(timer?|remind|seconds?|minutes?)\b")


def record(step):
    answers, attends = step["answers"], step.get("attends") or {}
    lines = []
    for label, key in LABELS:
        value = answers.get(key) or "nothing" if key else f"{attends.get('to', 'nothing')}, {attends.get('what', '')}".strip(", ")
        lines.append(f"{label}: {value}")
    acts = [BODY.get(a.get("what")) if a["kind"] == "body" else f"{a['kind']}: {a.get('what')}" for a in step.get("actions") or [] if a["kind"] != "timer"]
    acts = [f"- {act}" for act in acts if act]
    return "\n".join(lines + (["actions:", *acts] if acts else ["actions: none"]))


def label(words):
    found = re.search(r"(?i)(?:\bto (?!turn off$)|tell me to )([a-z ]+)[.?!]*$", words)
    return json.dumps(found[1].strip()) if found and re.search(r"(?i)remind|tell me", words) else "a timer"


def case_steps(name, events):
    offs = sorted(b["at_us"] - at * 1e6 for at, t, b in events if t == "act/progress" and b.get("at_us"))
    us = lambda at: int(at * 1e6 + offs[len(offs) // 2])
    heard, called, decided, sounds, text, due, said = {}, {}, {}, {}, {}, [], []
    for at, topic, b in events:
        if topic == "hearing/line" and b.get("final") and b.get("words"):
            heard[b["line"]] = {"at_us": heard.get(b["line"], {}).get("at_us", us(at)), "line": b["line"], "words": b["words"]}
        elif topic == "call/verdict" and b.get("called"):
            called[b["line"]] = bool(b["called"].get("open"))
        elif topic == "mind/decision":
            decided[b["id"]] = b
        elif topic == "act/progress" and b.get("kind") == "speech" and re.match(r"d-.*-s\d+$", str(b.get("id"))):
            sounds.setdefault(b["id"], {})[b["status"]] = b["at_us"]
        elif topic == "voice/line" and b.get("text"):
            text[b.get("ask")] = b["text"]
            said.append({"at_us": us(at), "text": b["text"].strip(), "cut": bool(b.get("cut")), "ask": b.get("ask"), "due": b.get("own") == "reminder"})
        elif topic == "schedule/due" and b.get("oldest") and b["oldest"]["id"] not in [d[1] for d in due]:
            due.append((us(at), b["oldest"]["id"]))
    talks = []
    for ask, when in sorted(sounds.items(), key=lambda s: s[1].get("started", 0)):
        decision = decided.get(re.sub(r"(-p\d+)?-s\d+$", "", ask)) or {}
        line = heard.get(decision.get("cause_id"))
        if decision.get("cause") == "line" and line and when.get("started"):
            talks.append((line, when["started"], when.get("done") or when.get("stopped") or when["started"] + 3_000_000, text.get(ask, "")))
    timers, asked = [], [t for t in talks if ASKED.search(t[0]["words"]) and called.get(t[0]["line"])]
    for rang, _ in due:
        before = [t for t in asked if t[1] < rang]
        if before:
            timers.append((before[0][1], rang, label(before[0][0]["words"])))
            asked.remove(before[0])
    steps, last = [], 0
    for b in sorted((b for _, t, b in events if t == "thought/step"), key=lambda b: b["at_us"]):
        now = b["at_us"]  # when it was asked
        talk = next((t for t in reversed(talks) if t[0]["at_us"] <= now < t[2]), None)
        there = 0 if re.search(r"(?i)\bno ?(one|body)\b|empty", b["answers"].get("people") or "") else 1
        signals = {"desk": {"state": "at_desk" if there else "away", "since_us": us(0), "sitting_since_us": us(0)}}
        entries = [{"n": n + 1, "kind": "heard", "at_us": h["at_us"], "since_us": h["at_us"], "ref": h["line"], "heard": {"words": h["words"], "faced": True,
                    "called": {"open": called.get(h["line"], False)}}} for n, h in enumerate(heard.values()) if h["at_us"] <= now]
        if talk:
            line, began, ended, words = talk
            so_far = words[: int(len(words) * min(1, max(0, (now - began) / max(1, ended - began))))].rsplit(" ", 1)[0] if now < ended else words
            signals["talk"] = {"line": line["line"], "since_us": line["at_us"], "said": so_far, "forgot_us": 0}
        world = {"people_in_view": there, "here": {"someone": bool(there)}, "signals": signals, "happened": {"n": len(entries), "entries": entries[-6:]}}
        keeps = "".join(f"Your voice keeps the time for {what} and says it by itself, in {max(0, (to - now) // 1_000_000)} seconds.\n" for since, to, what in timers if since <= now < to)
        steps.append({"at_us": now, "answer": record(b), "world": world, "timers": keeps,
                      "heard": [{**h, "to_lamp": called.get(h["line"])} for h in heard.values() if last < h["at_us"] <= now],
                      "said": [s for s in said if last < s["at_us"] <= now],
                      "wished": [a.get("what") for a in b.get("actions") or [] if a["kind"] == "talk"]})
        last = now
    return {"case": name, "steps": steps}


def main(paths):
    if not paths:
        sys.exit(__doc__)
    json.dump([case_steps(case["id"], case["events"]) for path in paths for case in json.load(open(path, encoding="utf-8"))], sys.stdout)


if __name__ == "__main__":
    main(sys.argv[1:])
