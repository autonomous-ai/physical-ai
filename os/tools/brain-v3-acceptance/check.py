#!/usr/bin/env python3
"""Brain v3, the first loop's acceptance: checks one scene's bus recording.

Reads a `pai-bus record-all` file (one JSON object per line) and says, for one
of the five scenes in docs/brain-v3-acceptance.md, whether what must be on the
bus afterwards is there. Every check prints PASS, FAIL or WARN with the line
numbers (`n`) it rests on; any FAIL makes the exit status 1.

    check.py SCENE RECORDING [--asked model.asked.jsonl] [--line TEXT] [--stand standing]

SCENE is one of: line, posture, reminder, reminder-stalled, hello.
Times are the bus header's `at_us` (the scene's clock); `recv_us` when a
header has none. Shapes are the contract's (docs/brain-v3-contract.md).
"""
import argparse
import base64
import json
import sys

SCENES = ("line", "posture", "reminder", "reminder-stalled", "hello")
# The contract's own topics: none may carry a person's words.
CONTRACT_TOPICS = (
    "body/posture", "robot/outcome", "hearing/turn", "hearing/line",
    "skills/impulses", "policy/decisions", "mind/decision", "world/state",
    "world/events", "learn/notes", "gate/senses", "gate/hold",
)
ANSWER_MS = 3000  # decision 7: never past three seconds
RENEW_GRACE_US = 2_000_000  # an impulse may be renewed once more after its outcome


class Message:
    def __init__(self, n, at_us, topic, payload, gap, clock):
        self.n, self.at_us, self.topic, self.payload, self.gap, self.clock = n, at_us, topic, payload, gap, clock


def read(path):
    messages = []
    with open(path, encoding="utf-8") as lines:
        for raw in lines:
            raw = raw.strip()
            if not raw:
                continue
            row = json.loads(raw)
            header = row.get("header")
            if header is None or "payload_b64" not in row:
                continue  # the recording's head, declarations, notices, skipped media
            try:
                payload = json.loads(base64.b64decode(row["payload_b64"]))
            except (ValueError, UnicodeDecodeError):
                continue
            at = header.get("at_us") or row.get("recv_us") or 0
            messages.append(Message(row.get("n"), at, header.get("topic"), payload, row.get("gap", 0), header.get("clock")))
    messages.sort(key=lambda m: (m.at_us, m.n or 0))
    return messages


class Report:
    def __init__(self):
        self.failed = False

    def say(self, verdict, name, detail):
        if verdict == "FAIL":
            self.failed = True
        print(f"{verdict} {name}: {detail}")

    def check(self, ok, name, detail):
        self.say("PASS" if ok else "FAIL", name, detail)
        return ok


def on(messages, topic):
    return [m for m in messages if m.topic == topic]


def ns(found):
    return "n=" + ",".join(str(m.n) for m in found[:8]) + ("…" if len(found) > 8 else "")


def latest_before(messages, topic, at_us):
    found = [m for m in on(messages, topic) if m.at_us <= at_us]
    return found[-1] if found else None


def speaking_spans(messages):
    """When anyone is speaking, as the world view says it: [(start, end)].
    The contract's `people[].speaking`; today's `someone_talking` while the
    view has no `people[]` yet."""
    spans, start = [], None
    for m in on(messages, "world/state"):
        people = m.payload.get("people")
        speaking = (any(p.get("speaking") for p in people) if people is not None
                    else bool(m.payload.get("someone_talking")))
        if speaking and start is None:
            start = m.at_us
        elif not speaking and start is not None:
            spans.append((start, m.at_us))
            start = None
    if start is not None:
        spans.append((start, float("inf")))
    return spans


def inside(spans, at_us):
    return any(start <= at_us < end for start, end in spans)


def voice_did(messages):
    return [m for m in on(messages, "robot/outcome")
            if m.payload.get("who") == "voice" and m.payload.get("outcome") == "did"]


def started(outcome):
    return outcome.at_us - int(outcome.payload.get("took_ms") or 0) * 1000


def heard_lines(messages):
    return [m for m in on(messages, "voice/heard")
            if m.payload.get("finished", True) and m.payload.get("text")]


def asked(path):
    if not path:
        return None
    with open(path, encoding="utf-8") as lines:
        return [json.loads(line) for line in lines if line.strip()]


def request_text(request):
    return json.dumps(request.get("body", request), ensure_ascii=False).lower()


# The checks every scene shares.
def common(messages, report):
    timed = [m for m in messages if m.topic in CONTRACT_TOPICS or m.topic == "voice/heard"]
    clocks = {}
    for m in timed:
        clocks.setdefault(m.clock or "wall", set()).add(m.topic)
    report.check(len(clocks) <= 1, "one-clock",
                 f"every timed topic is stamped on one clock ({next(iter(clocks), 'none')})" if len(clocks) <= 1
                 else "times on more than one clock, so no time here can be compared: "
                 + "; ".join(f"{clock}: {sorted(topics)}" for clock, topics in sorted(clocks.items())))
    texts = [m.payload["text"].lower() for m in heard_lines(messages) if len(m.payload["text"].split()) >= 2]
    leaks = [m for m in messages if m.topic in CONTRACT_TOPICS
             and any(t in json.dumps(m.payload, ensure_ascii=False).lower() for t in texts)]
    report.check(not leaks, "no-words", "no contract topic carries a line's words" if not leaks
                 else f"a person's words on {sorted({m.topic for m in leaks})} ({ns(leaks)})")
    outcomes = on(messages, "robot/outcome")
    asks = {}
    for m in outcomes:
        asks.setdefault(m.payload.get("ask"), []).append(m)
    twice = [ms for ms in asks.values() if len(ms) > 1]
    report.check(not twice, "one-outcome-per-ask",
                 f"{len(asks)} asks, each ended once" if not twice
                 else f"{len(twice)} asks ended more than once ({ns([m for ms in twice for m in ms])})")
    gaps = [m for m in messages if m.topic in CONTRACT_TOPICS and m.gap]
    if gaps:
        report.say("WARN", "recording-gaps", f"the recorder missed messages on {sorted({m.topic for m in gaps})} ({ns(gaps)})")


def answered_line(messages, report, text, requests):
    """Scene 1's core, also scene 2's: the line, one decision, a spoken answer in time."""
    lines = [m for m in heard_lines(messages) if not text or text.lower() in m.payload["text"].lower()]
    if not report.check(bool(lines), "the-line", f"heard at n={lines[0].n}" if lines else "no `voice/heard` line in the recording"):
        return None
    line = lines[0]
    later_lines = [m for m in heard_lines(messages) if m.at_us > line.at_us]
    until = later_lines[0].at_us if later_lines else float("inf")
    decisions = [m for m in on(messages, "mind/decision")
                 if m.payload.get("cause") == "line" and line.at_us <= m.at_us < until]
    report.check(len(decisions) == 1, "one-decision",
                 f"`mind/decision` for the line: {len(decisions)} ({ns(decisions)})")
    said = [m for m in decisions if m.payload.get("said")]
    report.check(bool(said), "decided-to-speak", "the decision says `said: true`" if said else "no decision with `said: true`")
    answers = [m for m in voice_did(messages) if line.at_us <= started(m) < until]
    if report.check(bool(answers), "spoken", f"the voice's outcome `did` at n={answers[0].n}" if answers
                    else "no `robot/outcome` from the voice with `did` after the line"):
        late_ms = (started(answers[0]) - line.at_us) / 1000
        report.check(late_ms <= ANSWER_MS, "in-time", f"speech began {late_ms:.0f} ms after the line (at most {ANSWER_MS})")
    if requests is not None:
        sent = [r for r in requests if line.payload["text"].lower() in request_text(r)]
        report.check(len(sent) == 1, "one-model-call", f"the scripted model was asked with the line {len(sent)} time(s)")
    return line, decisions, requests


def scene_line(messages, report, args, requests):
    answered_line(messages, report, args.line, requests)


def scene_posture(messages, report, args, requests):
    got = answered_line(messages, report, args.line or "standing", requests)
    if not got:
        return
    line, decisions, _ = got
    at = decisions[0].at_us if decisions else line.at_us
    posture = latest_before(messages, "body/posture", at)
    report.check(posture is not None and posture.payload.get("stand") == args.stand, "body-posture",
                 f"`body/posture` before the decision: {posture.payload.get('stand') if posture else None} (want {args.stand})")
    world = latest_before(messages, "world/state", at)
    stand = (((world.payload.get("self") or {}).get("posture") or {}).get("stand")) if world else None
    report.check(stand == args.stand, "world-posture", f"`world/state.self.posture.stand` the mind could read: {stand} (want {args.stand})")
    if requests is not None:
        sent = [r for r in requests if line.payload["text"].lower() in request_text(r)]
        report.check(any(args.stand in request_text(r) for r in sent), "posture-in-the-call",
                     f"the model call for the line carries \"{args.stand}\"")


def says(m):
    """Whether an outcome is the lamp speaking: the voice's own, or one whose act is a say (the plain words'
    outcome, which the choice or the skill writes). A glow or a nod for the same decision is no saying.
    The act leads its name (`say`, `say.reminders` as pai-skills names it, `move.nod`, `light.glow`)."""
    act = (m.payload.get("what") or "").split(".")[0]
    return m.payload.get("who") == "voice" or act == "say"


def owed_said(messages, report, kind, pick):
    """The impulse `pick` chooses, its decisions, and the speaking it caused."""
    impulses = {}
    for m in on(messages, "skills/impulses"):
        for i in m.payload.get("impulses") or []:
            if i.get("kind") == kind and pick(i):
                impulses.setdefault(i.get("id"), []).append(m)
    if not report.check(bool(impulses), "impulse", f"a `{kind}` impulse on `skills/impulses`: {sorted(impulses)}"):
        return None
    ident = sorted(impulses, key=lambda k: impulses[k][0].at_us)[0]
    first = impulses[ident][0]
    decisions = [m for m in on(messages, "policy/decisions") if m.payload.get("impulse") == ident]
    moments = {m.payload.get("id") for m in on(messages, "mind/decision") if m.payload.get("cause_id") == ident}
    # Said by any actor: the voice's outcome (its cause the mind's decision),
    # or the one the choice or the skill writes for its plain words. Only
    # speaking counts: the decision's glow or nod is not a second saying.
    caused = [m for m in on(messages, "robot/outcome")
              if m.payload.get("outcome") == "did" and m.payload.get("cause") in ({ident} | moments) and says(m)]
    return ident, first, impulses[ident], decisions, caused


def said_once_at_an_opening(messages, report, kind, pick, need_wait):
    spans = speaking_spans(messages)
    got = owed_said(messages, report, kind, pick)
    if not got:
        return None
    ident, first, renewals, decisions, caused = got
    if need_wait:
        report.check(inside(spans, first.at_us), "due-while-speaking",
                     f"the impulse came at n={first.n}, " + ("while the person spoke" if inside(spans, first.at_us)
                                                             else "when nobody spoke: the scene doesn't make the case"))
        waits = [m for m in decisions if m.payload.get("verdict") == "wait"]
        report.check(bool(waits), "waited", f"`policy/decisions` wait: {len(waits)} ({ns(waits)})")
    goes = [m for m in decisions if m.payload.get("verdict") == "go"]
    report.check(len(goes) == 1, "one-go", f"`policy/decisions` go: {len(goes)} ({ns(goes)})")
    bad = [m for m in goes if inside(spans, m.at_us)]
    report.check(not bad, "go-at-an-opening", "every go came while nobody spoke" if not bad else f"a go while the person spoke ({ns(bad)})")
    report.check(len(caused) == 1, "said-once", f"`did` speaking outcomes caused by it: {len(caused)} ({ns(caused)})")
    over = [m for m in caused if inside(spans, started(m))]
    report.check(not over, "not-over-the-person", "not said over the person" if not over else f"said while the person spoke ({ns(over)})")
    if caused:
        after = [m for m in renewals if m.at_us > caused[0].at_us + RENEW_GRACE_US]
        report.check(not after, "not-kept-after", "the impulse stopped once it was said" if not after
                     else f"still renewed after it was said ({ns(after)})")
    return ident, goes, caused


def scene_reminder(messages, report, args, requests):
    said_once_at_an_opening(messages, report, "owed", lambda i: bool(i.get("plain")), need_wait=True)


def scene_reminder_stalled(messages, report, args, requests):
    got = said_once_at_an_opening(messages, report, "owed", lambda i: bool(i.get("plain")), need_wait=True)
    if not got:
        return
    _, goes, caused = got
    if goes and caused:
        ms = (started(caused[0]) - goes[0].at_us) / 1000
        report.check(ms <= ANSWER_MS, "plain-in-time", f"the plain words began {ms:.0f} ms after the go (at most {ANSWER_MS})")
    if requests is not None:
        report.check(bool(requests), "mind-was-asked", f"the scripted model got {len(requests)} call(s) (it stalls)")


def scene_hello(messages, report, args, requests):
    events = on(messages, "world/events")
    left = [m for m in events if m.payload.get("kind") == "left"]
    back = [m for m in events if m.payload.get("kind") == "arrived" and left and m.at_us > left[0].at_us]
    if not report.check(bool(back), "came-back", f"`world/events` left at n={left[0].n if left else None}, arrived again at n={back[0].n if back else None}"):
        return
    got = said_once_at_an_opening(messages, report, "moment",
                                  lambda i: any(w in (i.get("skill") or "") for w in ("welcome", "hello")), need_wait=False)
    if not got:
        return
    _, goes, _ = got
    for go in goes:
        world = latest_before(messages, "world/state", go.at_us)
        opening = world.payload.get("open") if world else None
        report.check(opening in ("arrived", "settled"), "hello-opening", f"`world/state.open` at the go: {opening} (want arrived or settled)")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("scene", choices=SCENES)
    parser.add_argument("recording")
    parser.add_argument("--asked", help="the scripted model's model.asked.jsonl")
    parser.add_argument("--line", help="the line the scene says (default: the first heard)")
    parser.add_argument("--stand", default="standing", help="the posture the posture scene expects")
    args = parser.parse_args(argv)
    messages = read(args.recording)
    report = Report()
    common(messages, report)
    globals()["scene_" + args.scene.replace("-", "_")](messages, report, args, asked(args.asked))
    print("FAIL" if report.failed else "PASS", args.scene)
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
