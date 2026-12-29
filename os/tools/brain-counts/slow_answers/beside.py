#!/usr/bin/env python3
"""Over a whole day: every line in which somebody called the lamp and it was asked which words are theirs, because others talk too. How often is that said, how long does the line stay open, and who is silent meanwhile?

    beside.py [--from HH:MM] [--to HH:MM] RUN...        RUN as `slow.py` reads it
    beside.py --test

One line of 29 Dec was open for 9.7 s behind the last question, though the room's reader wrote 27 words more (#13080). So of each line: how often it was asked and what came back, and at its end how long nobody had asked, and
how many words the room's reader had more by then. A long silence with many words is the ear's: the better reader has none, so nobody is asked again. A line asked to its end that hears "they may go on" is the mind's question.

Seconds, clocks, states and counts of words; no word anybody said."""
import argparse
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow as S

S.WANTED = ("hearing/line", "call/pause")


def lines(told):
    """Each line that was asked about: its asks as (ms, words in the question, until when, latest voice another), its answers as (ms, "theirs", "go on" or "nobody knows"), and its end."""
    of = {}
    for at, topic, body in told:
        line = body.get("line")
        if topic == "hearing/line" and line:
            one = of.setdefault(line, {"asks": [], "answers": [], "follow": None, "heard": [], "over": None})
            words = len((body.get("words") or "").split())
            if body.get("since_name"):
                one["asks"].append((at, words, body.get("until_us"), (body.get("name_in_line") or {}).get("after_other")))
            elif body.get("final"):
                one["over"] = one["over"] or at
            elif one["over"] is None:
                one["heard"].append((at, words))
        elif topic == "call/pause" and line in of:
            one = of[line]
            if body.get("others_follow"):
                one["follow"] = one["follow"] or at
            # The answer names the moment of the words it is about; a pause of the same line has another.
            if any(body.get("until_us") == until for _, _, until, _ in one["asks"]):
                what = "theirs" if body.get("theirs") else {"no": "go on", "asked": None}.get(body.get("finished"), "nobody knows")
                if what:
                    one["answers"].append((at, what))
    return {line: one for line, one in of.items() if one["asks"] and one["over"]}


def middle(some):
    some = sorted(some)
    return (some[len(some) // 2], some[min(len(some) * 9 // 10, len(some) - 1)]) if some else (0, 0)


def show(of):
    print(f"{len(of)} lines in which it was asked whose words they are, and that are over")
    if not of:
        return
    rows = []
    for line, one in sorted(of.items(), key=lambda one: one[1]["asks"][0][0]):
        first, last = one["asks"][0][0], one["asks"][-1][0]
        by_then = [words for at, words in one["heard"] if at <= last]
        more = (one["heard"][-1][1] if one["heard"] else 0) - (by_then[-1] if by_then else 0)
        rows.append({"line": line, "at": first, "open": (one["over"] - first) / 1000, "silent": (one["over"] - last) / 1000, "more": more, "asks": len(one["asks"]), "answers": [what for _, what in one["answers"]],
                     "other": sum(after is True for *_, after in one["asks"]), "follow": one["follow"]})
    print("\n| | the middle | nine in ten |\n|---|---:|---:|")
    for name, key in (("from the first question to the line's end, s", "open"), ("from the last question to the line's end, s", "silent"), ("words the room's reader had more by then", "more"), ("questions in one line", "asks")):
        low, high = middle([row[key] for row in rows])
        print(f"| {name} | {low:.1f} | {high:.1f} |")
    every = [what for row in rows for what in row["answers"]]
    asked = sum(row["asks"] for row in rows)
    print(f"\n{asked} questions, {len(every)} answers told: " + ", ".join(f"{every.count(what)} {name}" for what, name in (("theirs", "say which words are theirs"), ("go on", '"they may go on"'), ("nobody knows", "nobody knows"))))
    print(f"lines never told which are theirs: {sum('theirs' not in row['answers'] for row in rows)} of {len(rows)}; of these the room's reader wrote more words behind the last question in "
          f"{sum('theirs' not in row['answers'] and row['more'] > 0 for row in rows)}\n")
    for row in rows:
        print(f"  {S.clock(row['at'])}  open {row['open']:.1f} s, silent at the end {row['silent']:.1f} s and {row['more']} words; asked {row['asks']}, the latest voice another's in {row['other']}: "
              f"{', '.join(row['answers']) or 'no answer told'}{'; others follow was told' if row['follow'] else ''}   {row['line'][-14:]}")


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told = [one for run in args.runs for one in S.rows(run) if args.begins <= S.clock(one[0])[:5] < args.ends]
    show(lines(sorted(told, key=lambda one: one[0])))


def test():
    base = 1_798_000_000_000
    row = lambda at, topic, **body: json.dumps({"t": topic, "at": base + at, "b": body})
    asked = lambda at, until, words, other: row(at, "hearing/line", line="a", since_name=True, until_us=until, words=words, name_in_line={"word": 0, "after_other": other})
    told = [row(0, "hearing/line", line="a", words="w w"), asked(1_000, 7, "w w", None), row(1_500, "call/pause", line="a", until_us=9, finished="yes"), row(1_600, "call/pause", line="a", until_us=7, finished="no"),
            asked(2_000, 8, "w w w", True), row(2_500, "call/pause", line="a", until_us=8, finished="yes", theirs=[0, 1]), row(4_000, "hearing/line", line="a", words="w w w w w"),
            row(6_000, "hearing/line", line="a", words="w w w w w w", final=True), row(7_000, "hearing/line", line="a", words="w", final=True),
            row(100, "hearing/line", line="b", words="w"), row(200, "hearing/line", line="b", words="w", final=True)]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join(told))
        got = lines(sorted(S.rows(folder), key=lambda one: one[0]))
    assert list(got) == ["a"], got
    one = got["a"]
    assert [what for _, what in one["answers"]] == ["go on", "theirs"] and one["over"] - one["asks"][-1][0] == 4_000, one
    show(got)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
