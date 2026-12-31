#!/usr/bin/env python3
"""Somebody has called the lamp among others and said all of it; the others talk on, and the line stays open (Builder 4 on #13392, 8260950710). With others' words behind it, the question "whose are they, and are they done?" says
"they may go on" in 86 to 93 of 100, whatever it's told (8263084137). But there was a moment before that, when the words ended with the caller's last one. What did the lamp do with it?

    python3 -B -I at_their_last_word.py RUN...        the folders of caller_by_voice.py
    python3 -B -I at_their_last_word.py --test

Of each line in which others speak behind the caller, one of these, by the questions whose words end within 0.4 s of the caller's last sound:
  done, and dropped     it said "done"; more words came, and the yes was lost
  "they may go on"      asked just there, with nothing of anybody behind it, and it said no: the question is wrong of a whole request
  asked, no answer      others' words, or a cut, came first
  never asked there     no question had just those words: one was still out, or the reader told them only together with others' words
Beside it how soon the others began, and how long the line stayed open. No model, never a word.
Bar, set on 1 January before any run: whichever makes at least 1 of 3 of the lines that stayed open for 3 s and longer behind the caller is where the next piece goes. None does: no piece. Under 30 such lines: NOT COUNTED."""
import collections, os, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import caller_by_voice

NEAR_MS, OPEN_MS = 400, 3_000
ROWS = ("done, and dropped", '"they may go on"', "asked, no answer", "never asked there")


def row_of(line):
    there = [said for end, said in zip(line["ends"], line["went"]) if abs(end) <= NEAR_MS]
    return ROWS[3] if not there else ROWS[0] if "yes" in there else ROWS[1] if "no" in there else ROWS[2]


def report(lines, out=print):
    some = [line for line in lines if line["others"] is not None and line["over"] is not None]
    stayed = [line for line in some if line["over"] >= OPEN_MS]
    out(f"lines with others behind the caller: {len(some)}, open for {OPEN_MS // 1000} s and longer: {len(stayed)}\n")
    out("| at the caller's last word | all | stayed open | of 100 | the others began, s behind it | the line was over, s |\n|---|---:|---:|---:|---:|---:|")
    middle = lambda values: f"{statistics.median(values) / 1000:.1f}" if values else "-"
    count = collections.Counter(map(row_of, stayed))
    for row in ROWS:
        its = [line for line in stayed if row_of(line) == row]
        out(f"| {row} | {sum(row_of(line) == row for line in some)} | {count[row]} | {100 * count[row] / max(1, len(stayed)):.0f} | {middle([line['others'] for line in its])} | {middle([line['over'] for line in its])} |")
    where = [row for row in ROWS if 3 * count[row] >= len(stayed)]
    out("\n**" + (f"NOT COUNTED, {len(stayed)} lines" if len(stayed) < 30 else "the next piece: " + " · ".join(where) if where else "no piece") + "**")


def test():
    line = lambda ends, went, over=6_000, others=500: {"ends": ends, "went": went, "over": over, "others": others}
    yes, no, none, never = line([-900, 100, 2_000], ["no", "yes", "no"]), line([0], ["no"]), line([-300], [None]), line([-900, 900], ["yes", "yes"])
    assert [row_of(one) for one in (yes, no, none, never)] == list(ROWS)
    said = []
    report([yes] * 20 + [no] * 5 + [none] * 5 + [never] * 6 + [line([0], ["no"], over=1_000)] * 50 + [line([0], ["no"], others=None)] * 50, said.append)
    assert said[0].startswith("lines with others behind the caller: 86, open for 3 s and longer: 36"), said[0]
    assert "| done, and dropped | 20 | 20 | 56 | 0.5 | 6.0 |" in said and said[-1] == "\n**the next piece: done, and dropped**", said
    report([yes] * 10, said.append)
    assert "NOT COUNTED, 10" in said[-1]
    report([yes] * 10 + [no] * 10 + [none] * 10 + [never] * 10, said.append)
    assert said[-1] == "\n**no piece**"
    caller_by_voice.test()


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report([line for run in sys.argv[1:] for line in caller_by_voice.lines_of(run)])
    else:
        sys.exit(__doc__)
