#!/usr/bin/env python3
"""How many answers the voice has to hold until the whole talk is over, as no sentence ends in them.

The voice says a first piece at a sentence's end or its fourth word, and any later one at a sentence's end (`pai-speak`, `cut.rs`). What has neither
waits for the talk's end, and that waits for the look back behind the words (agent-builder on #13080, 8176676918). No model; counts and seconds, no word.

  no_full_stop.py --from 08:02 --to 14:53 DAY   needs act/progress hearing/line mind/decision voice/saying
"""
import argparse, collections, sys

import slow

ENDS = (".", "!", "?", "。", "！", "？")
FIRST_WORDS = 4


def held(text):
    """`first`: nothing of it is said before the talk ends. `tail`: it begins at once, and its last words are held. None: every word goes as it's written."""
    text = text.strip()
    if not text:
        return None
    if text.endswith(ENDS):
        return None
    words = text.split()
    # The space behind the fourth word is what lets it go, so of four words alone the mind's own space behind them does.
    return "first" if len(words) < FIRST_WORDS and not any(word.endswith(ENDS) for word in words[:-1]) else "tail"


def answers(told):
    lines, decided, about, words, wait = {}, {}, {}, collections.defaultdict(dict), {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "hearing/line" and body.get("final"):
            lines[body["line"]] = at
        elif topic == "mind/decision" and body.get("cause") == "line":
            decided[body["id"]] = body["cause_id"]
        elif topic == "act/progress" and body.get("kind") == "speech":
            line = next((name for name in (decided.get(body.get("cause"), body.get("cause")), body.get("asked_by")) if name in lines), None)
            if line:
                about[body["id"]] = line
                if body["status"] == "started":
                    wait.setdefault(body["id"], (at - lines[line]) / 1000)
        elif topic == "voice/saying" and not body.get("private_read"):
            words[body["of"]][body["at"]] = body["words"]
    return [(about[of], held("".join(text for _, text in sorted(parts.items()))), wait.get(of)) for of, parts in words.items() if of in about]


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    said = answers(told)
    print(f"{len(said)} answers whose words are in the record; by topic: {dict(collections.Counter(topic for _, topic, _ in told))}\n")
    print("| its words | answers | from the line's reading to its first sound, the middle, s |\n|---|---:|---:|")
    for kind, name in (("first", "no sentence ends and under four words: all of it is held"), ("tail", "it begins at once, its last words are held"), (None, "nothing is held")):
        some = [seconds for _, how, seconds in said if how == kind]
        print(f"| {name} | {len(some)} | {slow.middle([one for one in some if one is not None]):.1f} |")


def test():
    assert [held(text) for text in ("Done ", "Okay, it's on ", "Noon. ", "It is on now ", "Hi! And you ", "It's sunny today. ", " ")] == ["first", "first", None, "tail", "tail", None, None]
    told = [(1_000, "hearing/line", {"line": "a", "final": True}), (1_100, "mind/decision", {"id": "d", "cause": "line", "cause_id": "a"}),
            (4_000, "act/progress", {"id": "d-s1", "kind": "speech", "status": "started", "cause": "d"}),
            *[(4_000 + n, "voice/saying", {"of": "d-s1", "at": 0, "words": "Done "}) for n in range(2)],
            (5_000, "voice/saying", {"of": "own", "at": 0, "words": "Hm "}), (5_000, "voice/saying", {"of": "d-s1", "at": 0, "words": "Secret ", "private_read": True})]
    assert answers(told) == [("a", "first", 3.0)], answers(told)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
