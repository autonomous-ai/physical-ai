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
Bar, set on 1 January before any run: whichever makes at least 1 of 3 of the lines that stayed open for 3 s and longer behind the caller is where the next piece goes. None does: no piece. Under 30 such lines: NOT COUNTED.
Then the lines open so long that were never asked there, once more: could they be asked at all? By how long nobody spoke behind the caller's last sound, by the list.
Bar for that, set before its first run: at least 1 of 3 had 0.2 s and more, which is what `pai-hear` takes for a pause (`ASKED_AT`): then it's a piece of its own, when it asks. Fewer: others spoke over their last word, no question comes too late there, and only the ear could part them.
Last, of those with such a pause (0.2 s and more): that question isn't the only one. Where the line grows quiet `pai-hear` tells an ordinary pause (`until_us`, no `since_name`), and the mind is asked "have they finished?". The first count
passed over it (1 January, 02:33). So: was one told within 0.4 s of the caller's last sound, and what came of it? Bar, before its first run: told in at least half, then it isn't when `pai-hear` asks, but what the mind answers there; else it is."""
import collections, os, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import caller_by_voice

NEAR_MS, OPEN_MS, PAUSE_MS = 400, 3_000, 200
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
    never = [line for line in stayed if row_of(line) == ROWS[3]]
    gaps = (("none, others spoke over their last word", lambda gap: gap <= 0), ("under 0.2 s", lambda gap: 0 < gap < PAUSE_MS), ("0.2 to 0.5 s", lambda gap: PAUSE_MS <= gap < 500), ("0.5 s and more", lambda gap: gap >= 500))
    out("\n| never asked there: nobody spoke for | lines | of 100 | the first question behind it, s | the line was over, s |\n|---|---:|---:|---:|---:|")
    for name, fits in gaps:
        its = [line for line in never if fits(line["others"])]
        behind = [min(end for end in line["ends"] if end > NEAR_MS) for line in its if any(end > NEAR_MS for end in line["ends"])]
        out(f"| {name} | {len(its)} | {100 * len(its) / max(1, len(never)):.0f} | {middle(behind)} | {middle([line['over'] for line in its])} |")
    could = sum(line["others"] >= PAUSE_MS for line in never)
    out(f"\na pause to ask at: {could} of {len(never)}: " + ("no verdict, under 30" if len(never) < 30 else "a piece of its own, when it asks" if 3 * could >= len(never) else "no question's any more, the ear's"))
    quiet = [line for line in never if line["others"] >= PAUSE_MS]
    told = [[said for end, said in line["pauses"] if abs(end) <= NEAR_MS] for line in quiet]
    came = collections.Counter("no ordinary pause told either" if not some else "done, and the line stayed open" if "yes" in some else '"in the middle"' if "no" in some else "told, no answer" for some in told)
    out("\n| with a pause to ask at | lines | of 100 | the line was over, s |\n|---|---:|---:|---:|")
    for name in ("no ordinary pause told either", "done, and the line stayed open", '"in the middle"', "told, no answer"):
        its = [line for line, some in zip(quiet, told) if name == ("no ordinary pause told either" if not some else "done, and the line stayed open" if "yes" in some else '"in the middle"' if "no" in some else "told, no answer")]
        out(f"| {name} | {came[name]} | {100 * came[name] / max(1, len(quiet)):.0f} | {middle([line['over'] for line in its])} |")
    many = len(quiet) - came["no ordinary pause told either"]
    out(f"\nan ordinary pause told there: {many} of {len(quiet)}: " + ("no verdict, under 10" if len(quiet) < 10 else "what the mind answers there" if 2 * many >= len(quiet) else "when pai-hear asks"))
    where = [row for row in ROWS if 3 * count[row] >= len(stayed)]
    out("\n**" + (f"NOT COUNTED, {len(stayed)} lines" if len(stayed) < 30 else "the next piece: " + " · ".join(where) if where else "no piece") + "**")


def test():
    line = lambda ends, went, over=6_000, others=500, pauses=(): {"ends": ends, "went": went, "over": over, "others": others, "pauses": pauses}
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
    for gap, wanted in ((-300, "0 of 40: no question's"), (250, "40 of 40: a piece of its own"), (150, "0 of 40: no question's")):
        report([line([-900, 900], ["yes", "yes"], others=gap)] * 40, said.append)
        assert any(wanted in row for row in said), wanted
    assert "| under 0.2 s | 40 | 100 | 0.9 | 6.0 |" in said
    for pauses, wanted in ((((100, "no"),), "told there: 40 of 40: what the mind"), (((900, "yes"),), "told there: 0 of 40: when pai-hear asks")):
        report([line([-900, 900], ["yes", "yes"], pauses=pauses)] * 40, said.append)
        assert any(wanted in row for row in said), wanted
    assert '| "in the middle" | 40 | 100 | 6.0 |' in said
    caller_by_voice.test()


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report([line for run in sys.argv[1:] for line in caller_by_voice.lines_of(run)])
    else:
        sys.exit(__doc__)
