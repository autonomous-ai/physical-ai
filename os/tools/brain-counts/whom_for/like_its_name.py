#!/usr/bin/env python3
"""How many of the lines "is that word its name?" is asked about had something like its name in the sound? (#13331, 31 December)

    python3 -B like_its_name.py BUS [BUS ...]      # bus.jsonl(.gz), one line {"t": topic, "at": ms, "b": body}; seconds, no model
    python3 -B like_its_name.py --test

"Is that word its name?" is asked of our Qwen for each of them today. With the change it is asked only of those with a sign: a score of the
ear for the name in the line's verdict, or a verdict that the name called it. `confirmed, no sign` are calls whose misread name would no
longer be put right: that is what the change can lose. Numbers only, no word of a line."""
import collections
import gzip
import json
import re
import sys

SOUNDS, GREETINGS = ("um", "uh", "oh", "ah", "okay", "ok"), ("hey", "hi", "hello")
WORD = re.compile(r"[^\W_]+(?:['\u2019]+[^\W_]*)*")


def asked_about(text):
    """As `address` of `pai-msgs` has it: a greeting, and behind it one word that is no "Lamp" and that a mark or the end follows. Of any other
    line nobody is asked: "Okay, coffee?", "Good morning, Matt", "Hey can you help me"."""
    words = list(WORD.finditer(text))
    while words and words[0][0].lower() in SOUNDS:
        words.pop(0)
    if len(words) < 2 or words[0][0].lower() not in GREETINGS:
        return False
    behind = text[words[1].end():].strip()
    return words[1][0].lower() not in ("lamp", *GREETINGS) and (not behind or behind[0] in ",.!?，。！？")


def count(rows):
    words, verdicts, told = {}, collections.defaultdict(list), collections.Counter()
    for row in rows:
        body = row["b"]
        if row["t"] == "hearing/line" and body.get("final") and body.get("words"):
            words[body["line"]] = body["words"]
        elif row["t"] == "call/verdict" and body.get("line"):
            verdicts[body["line"]].append(body)
    for line, said in words.items():
        settled = [one for one in verdicts[line] if one.get("settled")]
        if not asked_about(said) or not settled:
            continue
        sign = settled[-1].get("score") is not None or any(one["called"].get("why") == "name" for one in verdicts[line])
        whose = "confirmed" if settled[-1].get("name_confirmed") else "for the lamp" if settled[-1]["called"].get("open") else "for others"
        told[whose, sign] += 1
    return told


def read(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as lines:
        for line in lines:
            if "hearing/line" in line[:80] or "call/verdict" in line[:80]:
                yield json.loads(line)


def test():
    def rows(words, **verdict):
        return [{"t": "hearing/line", "b": {"line": "l", "final": True, "words": words}},
                {"t": "call/verdict", "b": {"line": "l", "settled": True, "called": {"open": False}, **verdict}}]
    assert count(rows("Hey Matt, coffee?")) == {("for others", False): 1}
    assert count(rows("Hey Matt, coffee?", score=0.6)) == {("for others", True): 1}
    assert count(rows("Hey Lynn", name_confirmed=True, called={"open": True, "why": "for_me"})) == {("confirmed", False): 1}
    for never in ("Okay, coffee?", "Hey can you help me", "Hello, hello", "Good morning, Matt."):
        assert not count(rows(never)), never
    assert count(rows("Okay. Hey, Matt!")) == {("for others", False): 1}
    assert not count(rows("Hey Lamp, hello")) and not count(rows("Coffee?"))


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        sys.exit(print("test: green"))
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    told = collections.Counter()
    for path in sys.argv[1:]:
        told += count(read(path))
    for whose in ("confirmed", "for the lamp", "for others"):
        print(f"{whose:13} with a sign {told[whose, True]:4} · without {told[whose, False]:4}")
    print(f"asked today {sum(told.values())}, with the change {sum(n for (_, sign), n in told.items() if sign)}")
