#!/usr/bin/env python3
"""From the last word of a question to the lamp's first sound, by when the list's player was done with that question. Row 2 of #13080.

    as_played.py FOLDER...        folders of a list, each with `cases.jsonl` (what was played, from when to when) and `bus.jsonl`, or `.gz`
    as_played.py --test

among.py takes the end of a question from what the lamp heard. Where others talk on in the same line, and the lamp never told that a second voice was in it, that end is the others', and the wait
in question isn't seen. Here it is the player's own. So that both can be compared, each table has both. A question is a sentence with "Hey Lamp" in it and words behind that.
It is answered by the first sound for the last line that began while it was played, and answers for any other line are told apart: they went to somebody else. The played end holds what quiet the voice
leaves behind its last word. It prints times, counts and the lists' own case ids: no word."""
import gzip
import json
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among as A

S = A.slow
CALL = re.compile(r"hey,? lamp\W+\w", re.I)


def cases(folder):
    path = next(path for name in ("cases.jsonl", "cases.jsonl.gz") if os.path.exists(path := os.path.join(folder, name)))
    with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) as file:
        for text in file:
            case = json.loads(text)
            if isinstance(case, dict) and case.get("said"):
                yield case


def beside(case, asks):
    """What else sounded: by the case's id for the lists that play something under it, else by whether another voice speaks in the case behind the question or before it."""
    if found := re.match(r"loud\d+-(tv|many)", str(case.get("id"))):
        return {"tv": "a television under it", "many": "four voices under it"}[found[1]]
    others = [one for one in case["said"] if one.get("voice") != asks.get("voice") and one.get("from")]
    behind = any(0 <= one["from"] - asks["to"] < 3_000 for one in others)
    return "others talk on behind it" if behind else "others talked before it" if others else "one voice alone"


def questions(folder):
    said, _ = A.lay_out(list(S.rows(folder)))
    left = {one["line"] for one in said}
    out = []
    for case in cases(folder):
        for asks in case["said"]:
            if not (asks.get("from") and asks.get("to") and CALL.search(asks.get("words") or "")):
                continue
            mine = [one for one in said if one["from"] < asks["to"] and one["until"] > asks["from"]]
            left -= {one["line"] for one in mine}
            # Ended at a pause it became two lines: whoever asked waits for the answer to the one with its end ("Hm, the first one what?" was none).
            last = max((one["from"] for one in mine), default=None)
            first = min((one for one in mine if one["from"] == last), key=lambda one: one["at"] + one["all"], default=None)
            sound = first and first["at"] + first["all"]
            out.append({"id": case.get("id"), "beside": beside(case, asks), "all": sound - asks["to"] if first else None, "heard": first and first["all"], "over": first and first["until"] - asks["to"]})
    return out, len(left)


def tell(some):
    there = [one for one in some if one["all"] is not None and one["all"] > 0]
    cells = [f"{len(there)} of {len(some)}"]
    for what in ("all", "heard"):
        times = [one[what] for one in there]
        cells += [f"{S.middle(times) / 1000:.1f} · {S.middle(times, 0.9) / 1000:.1f} · {sum(ms > S.SLOW_MS for ms in times)}" if times else "–"]
    ends = [one["over"] for one in there]
    return " | ".join([*cells, f"{S.middle(ends) / 1000:.1f} · {S.middle(ends, 0.9) / 1000:.1f}" if ends else "–"])


def main(folders):
    whole = []
    for folder in folders:
        some, others = questions(folder)
        whole += some
        print(f"{os.path.basename(folder.rstrip('/'))}: {len(some)} questions, no sound for {sum(one['all'] is None for one in some)}, sounded before the question was over: "
              f"{sum(one['all'] is not None and one['all'] <= 0 for one in some)}, answers for a line that held no question: {others}")
    print("\n| beside it | answered | as played: middle · nine in ten · over 4 s | as heard, among.py | the line's last sound behind the question's end, s |\n|---|---:|---:|---:|---:|")
    for name in [*sorted({one["beside"] for one in whole}), None]:
        print(f"| {name or 'all'} | {tell([one for one in whole if name in (None, one['beside'])])} |")
    print("\nover 4 s as played, or no sound:")
    for one in whole:
        if one["all"] is None or one["all"] > S.SLOW_MS:
            print(f"  {one['id']}: " + ("no sound" if one["all"] is None else f"{one['all'] / 1000:.1f} s, as heard {one['heard'] / 1000:.1f}, the line's last sound {one['over'] / 1000:.1f} s behind it") + f" ({one['beside']})")


def test():
    """One question others talk on over, in one line, and the lamp never told of them; one alone; one with no answer; and an answer for somebody else's line."""
    base, us = 1_798_000_000_000, lambda ms: ms * 1000
    row = lambda at, topic, **body: json.dumps({"t": topic, "at": base + at, "b": body})
    told = []
    for line, start, long, sound in (("a", 1_000, 6_000, 9_000), ("b", 20_000, 2_000, 24_000), ("x", 40_000, 1_000, 43_000), ("h", 60_000, 1_000, 63_100), ("i", 61_600, 1_400, 69_000)):
        over = start + long
        told += [row(over + 500, "hearing/line", line=line, final=True, start_us=us(start), words="w", sound={"for_ms": long}), row(over + 600, "call/verdict", line=line, settled=True, called={"open": True}, at_us=us(over + 600)),
                 row(sound, "act/progress", id="s" + line, status="started", kind="speech", what="say", cause=line, at_us=us(sound), took_ms=300)]
    said = lambda a, b, words, voice="Karen": {"from": base + a, "to": base + b, "words": words, "voice": voice}
    played = [{"id": "one", "said": [said(1_000, 3_000, "Hey Lamp, what is it?"), said(3_400, 7_000, "The rain has stopped.", "Moira")]}, {"id": "two", "said": [said(20_000, 22_000, "Hey Lamp, and this?")]},
              {"id": "loud12-many-01", "said": [said(30_000, 32_000, "Hey Lamp, who?")]}, {"id": "four", "said": [said(40_000, 41_000, "I had soup."), said(50_000, 51_000, "Hey Lamp.")]}, {"id": "halves", "said": [said(60_000, 63_000, "Hey Lamp, who was it, to go there?")]}]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join(told))
        with gzip.open(os.path.join(folder, "cases.jsonl.gz"), "wt") as out:
            out.write("\n".join(map(json.dumps, played)))
        some, others = questions(folder)
        got = [(one["id"], one["beside"], one["all"] and round(one["all"]), one["heard"] and round(one["heard"])) for one in some]
        assert got == [("one", "others talk on behind it", 6_000, 2_000), ("two", "one voice alone", 2_000, 2_000), ("loud12-many-01", "four voices under it", None, None), ("halves", "one voice alone", 6_000, 6_000)] and others == 1, (got, others)
        main([folder])
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
