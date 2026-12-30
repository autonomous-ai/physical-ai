"""child20.py RUN…: does it hear a child as well as anybody? `child20.json` played: ten questions a child asks, each once in a voice raised to a child's and once in the same voice as it is.

    python3 -B child20.py RUN…      the folder of the list, with hearing/line hearing/turn call/verdict name/heard
    python3 -B child20.py --write   writes child20.json anew
    python3 -B child20.py --test

No child is recorded or asked, here or anywhere. The voices are this Mac's, raised: of the twenty as made here the plain ones lie at 182 to 198 Hz and the raised ones at 262 to 281, about where a child of primary school age speaks.
**Only the pitch is a child's.** A child's mouth is smaller as well, it swallows endings and stops in the middle; so a miss here says something, and a "held" only that the pitch doesn't matter.
A call is right if a line with at least half of its question's words was settled as called within 5 s of its last word (`where_it_stood.py`).
Set before any play: the raised ones right in 9 of 10. Under that, and the plain ones right in 9: it's the pitch, and which station held them stands beside it. Both under 9: it isn't the child, and no verdict on it.
Fewer than nine of either kind played: no verdict. Times and counts, no word of anybody's."""
import json, os, pathlib, sys, tempfile

import where_it_stood as W

HERE = pathlib.Path(__file__).resolve().parent
RAISED = "[[pbas +9]] "
VOICES = ("Samantha", "Karen", "Moira", "Tessa", "Samantha")
ASKED = ("what do cows eat for breakfast?", "why is the moon so small tonight?", "how many teeth does a shark have?", "can a penguin fly?", "what noise does a giraffe make?",
         "who was the very first dinosaur?", "how do bees make honey?", "what is the biggest animal in the sea?", "why do cats have whiskers?", "how far can a frog jump?")


def cases():
    for n, words in enumerate(ASKED):
        # Turn about, so that neither kind has the quieter half hour or the later one of the pair each time.
        for raised in ((True, False) if n % 2 else (False, True)):
            kind = "a child" if raised else "the same voice, not raised"
            yield {"row": "It hears whoever speaks to it", "max": 45, "quiet": 6, "begin": 6, "rest": True, "id": f"child-{n + 1:02}-{'raised' if raised else 'plain'}", "kind": kind, "want": "taken", "target": 0,
                   "say": [[0.3, (RAISED if raised else "") + "Hey Lamp, " + words]], "voices": [VOICES[n % len(VOICES)]]}


def text():
    return "[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n"


def verdict(calls):
    kinds = {kind: [one for one in calls if f"-{kind}" in one["case"]] for kind in ("raised", "plain")}
    right = {kind: sum(one["where"] == "in time" for one in some) for kind, some in kinds.items()}
    print("| | played | right | not read | the ear | the reader | the judge | the name at 0.6 · 0.9 |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for kind, some in kinds.items():
        print(f"| {kind} | {len(some)} | {right[kind]} | " + " | ".join(str(sum(one["where"] == where for one in some)) for where in W.WHERE) + f" | {sum(one['name'] >= 0.6 for one in some)} · {sum(one['name'] >= 0.9 for one in some)} |")
    says = "NO VERDICT, too few played" if min(map(len, kinds.values())) < 9 else "HELD, for the pitch" if right["raised"] >= 9 else "MISSED, by the pitch" if right["plain"] >= 9 else "NO VERDICT ON A CHILD: the plain ones miss as well"
    print(f"\n{says}")
    return says


def test():
    assert (HERE / "child20.json").read_text() == text(), "child20.json isn't what this writes"
    some = list(cases())
    assert len(some) == 20 and len({case["id"] for case in some}) == 20 and [case["kind"] for case in some[:4]].count("a child") == 2
    assert all(some[n]["voices"] == some[n + 1]["voices"] and {some[n]["say"][0][1].removeprefix(RAISED)} == {some[n + 1]["say"][0][1].removeprefix(RAISED)} for n in range(0, 20, 2))
    with tempfile.TemporaryDirectory() as run:
        clock = 1_798_000_000_000
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as bus:
            for n, case in enumerate(some):
                at, words = clock + n * 45_000, case["say"][0][1]
                rows.write(json.dumps({"id": case["id"] + "-1", "said": [{"from": at, "to": at + 2_000, "words": words}]}) + "\n")
                for later, topic, body in ((100, "hearing/turn", {"line": f"l-{n}", "state": "speaking", "since_us": 1}), (600, "name/heard", {"score": 0.95, "ago_ms": 100}), (2_600, "hearing/turn", {"line": f"l-{n}", "state": "ended", "since_us": 2}),
                                           (3_000, "hearing/line", {"line": f"l-{n}", "words": words.removeprefix(RAISED), "final": True}), (3_500, "call/verdict", {"line": f"l-{n}", "settled": True, "called": {"open": n != 1}})):
                    bus.write(json.dumps({"at": at + later, "t": topic, "b": body}) + "\n")
        calls = list(W.stations(run))
    assert len(calls) == 20 and sum(one["where"] == "in time" for one in calls) == 19
    assert verdict(calls) == "HELD, for the pitch"
    worse = [{**one, "where": "not read"} if "raised" in one["case"] and n < 6 else one for n, one in enumerate(calls)]
    assert verdict(worse) == "MISSED, by the pitch"
    assert verdict([{**one, "where": "the judge"} for one in calls]).startswith("NO VERDICT ON A CHILD") and verdict(calls[:16]).startswith("NO VERDICT, too few")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--write"]:
        (HERE / "child20.json").write_text(text())
    else:
        verdict([one for folder in sys.argv[1:] for one in W.stations(os.path.expanduser(folder.rstrip("/")))])
