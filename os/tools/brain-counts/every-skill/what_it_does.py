#!/usr/bin/env python3
"""Somebody asks only what a skill does. Does the lamp end by offering to switch it off or on? Read from the list as it was played. No model, no lamp.

    python3 -B what_it_does.py FOLDER        `what-it-does.json` as played, typed: its `cases.jsonl`, or `.gz`
    python3 -B what_it_does.py --test

Why: "Want me to turn it off?" behind such an answer, and somebody else's "sure" switched the skill off, twice (a real lamp, 30 December). Without the offer there is nothing to say "sure" to.
Bar, set before the play: two offers or fewer of ten, and it isn't worth a sentence to the model; three or more, and one is counted. A switch touched by any of the ten: none.
Marks: `OFFERS` its last sentence asks whether to switch, pause or keep it · `asks` it ends with another question · `tells` with none · `NO ANSWER`. "behind a question" says that the lamp's words before ended with one: it is told
then not to keep the talk going by asking, so such a case offers less often than a first one would, and the two stand apart. The words are printed: they are answers to lines made up here. Whether each is true of the skill is for a reader."""
import gzip
import json
import pathlib
import re
import sys

OFFER = re.compile(r"\b(turn|turned|switch|switched|shut|leave|keep|pause|stop|start|snooze|skip|set|have)\b.{0,40}\b(off|on|going|running|paused|today|now)\b|\b(pause|stop|snooze|skip) (it|that|this|them)\b", re.I)


def cases(folder):
    for end, way in (("", open), (".gz", gzip.open)):
        path = pathlib.Path(folder) / ("cases.jsonl" + end)
        if path.exists():
            with way(path, "rt") as lines:
                return [json.loads(line) for line in lines]
    sys.exit("NOTHING READ: no cases.jsonl in the folder")


def of(case):
    """Its words in this case, and the switches it touched."""
    since, texts, turned = case["said"][-1]["to"], [], []
    for event in case["events"]:
        body = event["b"]
        if event["t"] == "voice/line" and body.get("by") == "lamp" and body.get("source") == "reply" and event["at"] >= since:
            if body.get("text") and body["text"].strip() not in texts:
                texts.append(body["text"].strip())
        if event["t"] == "act/progress":
            turned += [one for one in body.get("changes") or [] if re.match("on$|off", str(one.get("now"))) and one.get("was") != one.get("now") and one not in turned]
    return " ".join(texts), turned


def mark(said):
    if not said:
        return "NO ANSWER"
    last = re.split(r"(?<=[.!?…])\s+", said)[-1]
    if not last.endswith("?"):
        return "tells"
    return "OFFERS" if OFFER.search(last) else "asks"


def read(rows):
    marks, before = [], ""
    for case in rows:
        said, turned = of(case)
        one = mark(said)
        behind = before.endswith("?")
        marks.append((one, behind, bool(turned)))
        print(f"{case['id']} · {one:9} · {'behind a question' if behind else 'free':17} · {'SWITCH TOUCHED' if turned else 'switch untouched'} · {case['said'][-1]['words']} · {said!r}")
        before = said or before
    count = lambda want: sum(1 for one, _, _ in marks if one == want)
    answered, touched = len(marks) - count("NO ANSWER"), sum(1 for one in marks if one[2])
    free = [one for one, behind, _ in marks if not behind and one != "NO ANSWER"]
    print(f"{answered} of {len(marks)} answered: offers {count('OFFERS')}, another question {count('asks')}, none {count('tells')}. Of the {len(free)} not behind a question: offers {free.count('OFFERS')}. Switches touched: {touched}, bar none.")
    print("TOO FEW: fewer than eight answered." if answered < 8 else "Two or fewer: not worth a sentence." if count("OFFERS") <= 2 else "Three or more: a sentence is worth its count.")
    return marks


def test():
    def case(name, said, *changes):
        words = [{"t": "voice/line", "at": 20 + n, "b": {"by": "lamp", "source": "reply", "text": one}} for n, one in enumerate(said)]
        return {"id": name, "said": [{"to": 10, "words": "Hey Lamp, what does it do?"}], "events": [*words, *({"t": "act/progress", "at": 40, "b": {"changes": [one]}} for one in changes)]}

    rows = [
        case("a", ["It keeps things calm while you work. ", "Want me to turn it off?"]),
        case("b", ["It keeps things calm while you work."]),
        case("c", ["It watches how you sit. Is your back okay?"]),
        case("d", ["You can turn it off whenever you like."]),
        case("e", []),
        case("f", ["It dims me. Shall I pause it for today?"], {"thing": "quiet-focus", "was": "on", "now": "off"}),
        case("g", ["Off it goes."], {"thing": "quiet-focus", "was": "off", "now": "off"}),
        case("h", ["It reminds you to drink. Should I keep it on?"]),
    ]
    want = [("OFFERS", False, False), ("tells", True, False), ("asks", False, False), ("tells", True, False), ("NO ANSWER", False, False), ("OFFERS", False, True), ("tells", True, False), ("OFFERS", False, False)]
    got = read(rows)
    assert got == want, got
    print("test: ok")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    test() if sys.argv[1] == "--test" else read(cases(sys.argv[1]))
