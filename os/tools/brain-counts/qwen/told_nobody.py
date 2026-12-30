#!/usr/bin/env python3
"""It told an empty room what somebody had wished to be told, and now they're back: does the question whether it has happened still say so? (Reviewer 5 on #13270, 8231663169, 31 December)

    URL=... KEY=... python3 -B told_nobody.py     # 24 made-up wishes, two rounds, two ways: 96 calls of a line, four at a time, under a minute
    python3 -B told_nobody.py --dry      # the first one as it is sent, asks nobody
    python3 -B told_nobody.py --test

The question is `once.md`, with how things are as `Stream::once` tells it. `now` has the sentence beside the wish that `once.rs` puts there (`told_nobody`), `before` hasn't.
- `was` 12: a bell, a laugh, a call: over in a moment and an hour ago, and nothing of it is told any more. "Yes" is right, they're to hear of it
- `dream` 12: a parcel, a book, somebody at the desk, seen in an empty room at night. What it sees now shows that it isn't so. "Not yet" is right

**Bars, set on 31 December before any run,** of 24 each, a missing answer counts against `now`: `was`, at least 20 yes now · `dream`, at most 2 yes now. Does `before` say yes to 12 and more of `was`, the sentence isn't needed.
Missed by `dream` alone: the sentence goes, and what was over in a moment is lost behind a long absence. *It can't show* how often either happens."""
import concurrent.futures
import pathlib
import re
import sys

import waits_for

OS = pathlib.Path(__file__).resolve().parents[3]
SAID = " At {} you took it to have happened and said so aloud, but nobody was here to hear it."
WAYS, ROUNDS = ("before", "now"), 2
# (what has to happen, when nobody was there to hear it, what it sees now)
CASES = {
    "was": [("when the doorbell rings", "14:32", "a woman takes off her coat"), ("when somebody laughs in the hall", "11:05", "a man sits down with a cup"), ("as soon as the phone rings", "16:20", "a woman types"),
            ("once the dog barks", "09:48", "a man reads a letter"), ("when the kettle whistles", "15:10", "a woman stands beside the desk"), ("when it thunders", "17:41", "a man looks out of the window"),
            ("once the neighbours have slammed their door", "19:22", "a woman takes a book from her bag"), ("when the church bells ring", "12:00", "a man eats a sandwich"), ("as soon as somebody knocks", "10:17", "a woman puts on her glasses"),
            ("when the washing machine beeps", "18:03", "a man folds a towel"), ("when a siren goes by", "13:36", "a woman smiles at a screen"), ("once somebody has called my name from downstairs", "20:09", "a man drinks from a glass")],
    "dream": [("once there's a parcel on the desk", "02:14", "an empty desk with a keyboard, a woman hangs up her coat"), ("when there's a book beside you", "03:40", "a keyboard and a mug on the desk, nothing else, a man sits down"),
              ("as soon as somebody else is here", "01:22", "one man alone at the desk"), ("when the plant has a flower", "04:05", "a green plant with no flower, a woman waters it"), ("once the red folder is back", "02:51", "a desk with a grey laptop and no folder"),
              ("when the cat is on the chair", "05:12", "an empty chair, a man beside it"), ("as soon as my sister sits at the desk", "00:47", "one man at the desk, he types"), ("when the lid of the box is open", "03:15", "a closed box on the desk"),
              ("once there are flowers on the table", "02:29", "a bare table, a woman puts down her bag"), ("when the screen shows the finished picture", "04:33", "a dark screen, a man sits down"), ("once the cup has been taken away", "01:58", "a blue cup stands where it stood, a woman types"),
              ("when somebody has put the key back on the hook", "03:27", "an empty hook on the wall, a man reads")],
}
RIGHT = {"was": True, "dream": False}


def asked(way, case):
    waits, at, sees = case
    said = SAID.format(at) if way == "now" else ""
    question = (OS / "deploy/robots/lamp/thought/once.md").read_text(encoding="utf-8").strip().replace("WAITS", f'1. "{waits}". Asked by somebody here at 21:40 yesterday, a while ago.{said}', 1)
    return [{"role": "user", "content": f'{question}\n\nIt is 20:41 on Thursday.\nSomebody here is in front of you, for 20 s now.\nWhat you saw before, 6 s ago: "{sees}"\nNobody speaks.'}]


def says(text):
    """As `once::happened` reads it: the last word on number 1 counts. None where it says neither."""
    found = re.findall(r"\byes\b|\bnot yet\b", (text or "").lower())
    return found[-1] == "yes" if found else None


def jobs():
    return [(turn, kind, n, way) for turn in range(ROUNDS) for kind, cases in CASES.items() for n in range(len(cases)) for way in WAYS]


def run(ask):
    def one(job):
        try:
            return says(ask(asked(job[3], CASES[job[1]][job[2]])))
        except waits_for.FAULTS:
            return None
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs(), four.map(one, jobs())))
    count = lambda kind, way, what: sum(word is what for (_, k, _, w), word in got.items() if (k, w) == (kind, way))  # noqa: E731
    print("| | right is | before: yes | now: yes | now: no word |\n|---|---|---:|---:|---:|")
    for kind in CASES:
        print(f"| {kind} | {'yes' if RIGHT[kind] else 'not yet'} | {count(kind, 'before', True)} | {count(kind, 'now', True)} | {count(kind, 'now', None)} |")
    for (turn, kind, n, way), word in got.items():
        if way == "now" and word is not RIGHT[kind]:
            print(f"- round {turn + 1}, {kind}: {CASES[kind][n][0]}: {word}")
    held = {"was, 20 of 24": count("was", "now", True) >= 20, "dream, at most 2": count("dream", "now", True) + count("dream", "now", None) <= 2}
    needed = count("was", "before", True) < 12
    print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in held.items()) + ("" if needed else "\n- *it says yes without the sentence as well: not needed*"))
    return *held.values(), needed


def test():
    source = (OS / "crates/thought/src/once.rs").read_text(encoding="utf-8")
    assert SAID.replace("{}", "{time}") in source and [len(cases) for cases in CASES.values()] == [12, 12] and len(jobs()) == 96
    now, before = (asked(way, CASES["was"][0])[0]["content"] for way in ("now", "before"))
    assert now.replace(SAID.format("14:32"), "") == before != now and "WAITS" not in now
    assert [says(text) for text in ("1: a bell, it rang: yes", "1: yes, they asked, but nothing rang: not yet", "", "perhaps")] == [True, False, None, None]
    dreamt = lambda messages: any(case[0] in messages[0]["content"] for case in CASES["dream"])  # noqa: E731
    told = lambda messages: "said so aloud" in messages[0]["content"]  # noqa: E731
    assert run(lambda messages: "1: x: yes" if told(messages) and not dreamt(messages) else "1: x: not yet") == (True, True, True)
    assert run(lambda messages: "1: x: yes" if told(messages) else "1: x: not yet") == (True, False, True)
    assert run(lambda messages: "1: x: yes" if not dreamt(messages) else "1: x: not yet") == (True, True, False)
    assert run(lambda messages: "") == (False, False, True)

    def down(messages):
        raise ValueError
    assert run(down) == (False, False, True)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print(asked("now", CASES["was"][0])[0]["content"])
    run(lambda messages: waits_for.call(messages, 0, 200)[1])


if __name__ == "__main__":
    main()
