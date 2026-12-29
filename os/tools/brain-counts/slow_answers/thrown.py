#!/usr/bin/env python3
"""At each pause of anybody's an answer is begun ahead, in case the line is for the lamp. Why is it thrown away, and how often for the same line?

    thrown.py JOURNAL... --stretch 08:02-12:16 [--stretch ...] [--day 2026-12-29]     # `pai-mind`'s journal, `-o short-unix` or `short-iso-precise`
    thrown.py --test

No model, no bus, seconds. It prints codes, counts and milliseconds, no word and no whole id.

The PM (#13122, 29 Dec 20:17): of 3,032 questions "whether they want not to be heard" 2,728 were given up without a word. That question goes out with each answer begun ahead (`Mind::begun`), so what throws those away throws it away too:
- `not_called`                the line was for somebody else: asked ahead, and never needed
- `said_on`                   they said more behind the pause: the same line asked about again, with more words
- all else                    the room or the line had changed (`mind.md`, "thrown away")
**What I take from it, set before the run:** the larger of the first two, if it's half of all or more, is the answer to "which of the two is it". Neither half: both, and I say how much each.
The last table: how many answers were thrown away for one line. 5 and more for a tenth of the lines or more, and beginning anew at each new piece is a load of its own.
And "taken up": how often the question was answered at all, and how often the answer was yes. What nobody needed can't be seen in that."""
import argparse
import collections
import datetime
import re
import sys
import zoneinfo

ZONE = zoneinfo.ZoneInfo("Asia/Ho_Chi_Minh")
THROWN = re.compile(r"pai-mind: line (\S+): the talk begun beside the question is thrown away: (\w+)(?:, (\d+) ms after it was begun)?")
UNHEARD = re.compile(r"pai-mind: line (\S+): they want not to be heard: (nobody can tell|yes|no), known after (\d+) ms")
FIRST = re.compile(r"pai-mind: line (\S+): not to be heard, known before the talk's first word")


def at_ms(text):
    head = text.split(" ", 1)[0]
    try:
        return float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp() * 1000
    except ValueError:
        return None


def read(lines):
    """[(at, line, kind, what, ms)]"""
    out = []
    for text in lines:
        for kind, found in (("thrown", THROWN.search(text)), ("asked", UNHEARD.search(text)), ("first", FIRST.search(text))):
            at = found and at_ms(text)
            if at:
                out.append((at, found[1], kind, found[2] if kind != "first" else "yes", int(found[3]) if kind != "first" and found[3] else None))
    return sorted(out, key=lambda one: one[0])


def tell(rows, name):
    middle = lambda some: sorted(some)[len(some) // 2] if some else "-"
    thrown = [row for row in rows if row[2] == "thrown"]
    why, lines = collections.Counter(row[3] for row in thrown), collections.Counter(row[1] for row in thrown)
    out = [f"## {name}: {len(thrown)} thrown away, of {len(lines)} lines", "", "| why | answers | of 100 | begun before, ms in the middle |", "|---|---:|---:|---:|"]
    for code, many in why.most_common():
        out.append(f"| {code} | {many} | {100 * many / len(thrown):.0f} | {middle([row[4] for row in thrown if row[3] == code and row[4] is not None])} |")
    ahead, again = why["not_called"], why["said_on"]
    said = "too few" if len(thrown) < 50 else "asked ahead and never needed" if 2 * ahead >= len(thrown) else "the same line asked about again" if 2 * again >= len(thrown) else "both"
    out += ["", f"-> {said}: not_called {ahead}, said_on {again}, all else {len(thrown) - ahead - again}", "", "| thrown away for one line | lines |", "|---|---:|"]
    for least, most in ((1, 1), (2, 2), (3, 4), (5, 9), (10, 10**9)):
        out.append(f"| {least if least == most else f'{least} to {most}' if most < 10**9 else f'{least} and more'} | {sum(least <= many <= most for many in lines.values())} |")
    five = sum(many >= 5 for many in lines.values())
    out.append(f"\n-> 5 and more: {five} of {len(lines)}{', a load of its own' if lines and 10 * five >= len(lines) else ''}")
    asked = [row for row in rows if row[2] == "asked"]
    out.append(f"\nnot to be heard, answered: {len(asked)}, {middle([row[4] for row in asked])} ms in the middle; yes {sum(row[3] == 'yes' for row in asked)}, nobody can tell {sum(row[3].startswith('nobody') for row in asked)}; "
               f"known before the talk's first word: {sum(row[2] == 'first' for row in rows)}\n")
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("journals", nargs="+")
    asks.add_argument("--stretch", action="append", required=True)
    asks.add_argument("--day")
    args = asks.parse_args(argv)
    rows = []
    for journal in args.journals:
        with open(journal, encoding="utf-8", errors="replace") as text:
            rows += read(text)
    when = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE)
    for stretch in args.stretch:
        begins, ends = stretch.split("-")
        print(tell([row for row in rows if begins <= when(row[0]).strftime("%H:%M") < ends and args.day in (None, when(row[0]).strftime("%Y-%m-%d"))], stretch))


def test():
    base = 1_798_000_000
    line = lambda n, text: f"{base + n}.250000 lamp pai-mind[7]: pai-mind: line {text}"
    away = "the talk begun beside the question is thrown away: "
    some = [line(n, f"a-line-{n}: {away}not_called") for n in range(40)] + [line(50 + n, f"a-line-99: {away}said_on, {300 + n} ms after it was begun") for n in range(12)]
    some += [line(70, "a-line-3: they want not to be heard: yes, known after 712 ms"), line(71, "a-line-3: not to be heard, known before the talk's first word"), line(72, "a-line-4: they want not to be heard: nobody can tell, known after 2000 ms"), "2026-12-29 nonsense", line(73, "a-line-5: something else")]
    rows = read(some)
    assert len(rows) == 55 and rows[0][0] == (base + 0.25) * 1000, rows[:2]
    said = tell(rows, "a stretch")
    assert "| not_called | 40 | 77 | - |" in said and "| said_on | 12 | 23 | 306 |" in said and "-> asked ahead and never needed: not_called 40, said_on 12, all else 0" in said, said
    assert "| 1 | 40 |" in said and "| 10 and more | 1 |" in said and "5 and more: 1 of 41\n" in said and "answered: 2, 2000 ms in the middle; yes 1, nobody can tell 1; known before the talk's first word: 1" in said, said
    assert "a-line" not in said and "too few" in tell([], "none")
    assert read(["2026-12-29T08:02:01.250000+07:00 lamp pai-mind[7]: pai-mind: line x: " + away + "ended"])[0][3] == "ended"
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
