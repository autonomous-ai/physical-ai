#!/usr/bin/env python3
"""Three answers in ten are begun only with the yes, and their first words come 0.98 s behind it instead of 0.43 (`what_is_last.py`, tests-9674 on #13392, 8261749309). Why weren't they begun at the pause?

    python3 -B -I why_begun_late.py [--from HH:MM --to HH:MM] JOURNAL...      `pai-mind`'s journal, plain, gzip or xz; no model, no word, no id printed
    python3 -B -I why_begun_late.py --test

Of each line answered with words, by the journal's own rows:
  thrown away: WHY            one was begun at the pause, and let go of as the yes came or just before: something in it was no longer so
  never begun, it had seemed  nothing had called the line and no talk was open (`Call::may_be_meant`), but the mind had said of its words so far, while they were spoken, that it seems for the lamp (contract 0.399)
  never begun, it hadn't      the same, and nobody had said so
How it was called stands beside it, by the verdict's own row.
And what it would cost to begin at "it seems": of the lines that weren't for the lamp, how many had seemed so.
**Bar, set before any run:** "never begun, it had seemed" is at least one in ten of all answers, and of 100 lines for others at most 5 had seemed so. Both held: worth a build. Whatever single WHY makes one in ten and more is a piece of its own. Under 30 answers: no verdict."""
import argparse, collections, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import slow
import what_is_last as last

THROWN = re.compile(r"pai-mind: line (\S+): the talk begun beside the question is thrown away: ([a-z_]+)")
SEEMS = re.compile(r"pai-call: line (\S+), \d+ words so far, seems for the lamp: (true|false)")
SETTLED = re.compile(r"pai-call: line (\S+) settled: (called by (\w+)|not called)")
SEEMED, HADNT = "never begun, it had seemed", "never begun, it hadn't"


def lay_out(lines, begins="00:00", ends="24:00"):
    """[(why it was begun late or None, how it was called, ms to its first words)] of the lines answered, and {line: had seemed} of those for others."""
    begun, thrown, seems, called, out, others = set(), {}, {}, {}, [], {}
    for text in lines:
        at = last.CLOCK.search(text[:40])
        if at and not begins <= at[1] < ends:
            continue
        if found := last.BEGUN.search(text):
            begun.add(found[1])
            thrown.pop(found[1], None)
        elif found := THROWN.search(text):
            thrown[found[1]] = found[2]
        elif found := SEEMS.search(text):
            seems[found[1]] = seems.get(found[1], False) or found[2] == "true"
        elif found := SETTLED.search(text):
            called[found[1]] = found[3]
            if found[3] is None:
                others[found[1]] = seems.get(found[1], False)
            else:
                others.pop(found[1], None)
        elif found := last.CAME.search(text):
            line = found[1]
            why = None if line in begun else "thrown away: " + thrown[line] if line in thrown else SEEMED if seems.get(line) else HADNT
            out.append((why, called.get(line) or "not said", int(found[2])))
    return out, others


def report(some, others, out=print):
    if not some:
        return out("no answer in it: NOT COUNTED")
    late = [one for one in some if one[0]]
    out(f"{len(some)} answers, {len(late)} begun only with the yes, {100 * len(late) / len(some):.0f} of 100\n\n| why | of them | of 100 answers | called by | from the yes to its first words, ms: middle · nine in ten |\n|---|---:|---:|---|---:|")
    whys = collections.Counter(one[0] for one in late)
    for why, many in whys.most_common():
        its = [one for one in late if one[0] == why]
        by = " · ".join(f"{name} {n}" for name, n in collections.Counter(one[1] for one in its).most_common())
        ms = [one[2] for one in its]
        out(f"| {why} | {many} | {100 * many / len(some):.0f} | {by} | {last.middle(ms)} · {last.middle(ms, 0.9)} |")
    wrongly = sum(others.values())
    out(f"\nlines for others: {len(others)}, had seemed for the lamp {wrongly}" + (f", {100 * wrongly / len(others):.1f} of 100" if others else ""))
    worth = 10 * whys[SEEMED] >= len(some) and 20 * wrongly <= len(others)
    pieces = [why for why, many in whys.items() if why.startswith("thrown") and 10 * many >= len(some)]
    out("\n**" + (f"under 30 answers: no verdict ({len(some)})" if len(some) < 30 else ("begin at \"it seems\": worth a build" if worth else "begin at \"it seems\": missed") + "".join(f"; a piece of its own: {why}" for why in pieces)) + "**")


def test():
    row = lambda text: f"Dec 31 21:02:05 lamp pai-mind[7]: {text}\n"
    came = lambda line, ms: row(f"pai-mind: line {line}: whole; first words {ms} ms, the end 1900 ms after it came; 0 acts")
    call = lambda line, why: row(f"pai-call: line {line} settled: called by {why} after 300 ms")
    journal = [row("pai-mind: line a: its talk was begun beside the question, 340 ms ago"), call("a", "Name"), came("a", 400), row("pai-mind: line b: the talk begun beside the question is thrown away: other_words, 300 ms after it was begun"), call("b", "Name"), came("b", 900),
               row("pai-call: line c, 4 words so far, seems for the lamp: true (asked, 300 ms)"), call("c", "ForMe"), came("c", 1_000), call("d", "ForMe"), came("d", 1_100),
               row("pai-call: line e, 5 words so far, seems for the lamp: true (asked, 300 ms)"), row("pai-call: line e settled: not called after 90 ms, a secret"), row("pai-call: line f settled: not called after 90 ms")]
    some, others = lay_out(journal)
    assert some == [(None, "Name", 400), ("thrown away: other_words", "Name", 900), (SEEMED, "ForMe", 1_000), (HADNT, "ForMe", 1_100)] and others == {"e": True, "f": False}, (some, others)
    said = []
    report(some[:1] * 20 + some[1:2] * 6 + some[2:3] * 5, {n: n < 4 for n in range(100)}, said.append)
    text = "\n".join(said)
    assert "31 answers, 11 begun only with the yes, 35 of 100" in text and "| thrown away: other_words | 6 | 19 | Name 6 | 900 · 900 |" in text and "secret" not in text, text
    assert said[-1] == "\n**begin at \"it seems\": worth a build; a piece of its own: thrown away: other_words**", said[-1]
    report(some[:1] * 40 + some[2:3] * 9, {n: n < 9 for n in range(100)}, said.append)
    assert said[-1] == "\n**begin at \"it seems\": missed**"
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("journals", nargs="*"), asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00"), asks.add_argument("--test", action="store_true")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.journals:
        asks.error("which journals?")
    every, others = [], {}
    for n, name in enumerate(args.journals):
        with slow.opened(name) as file:
            some, its = lay_out(file, args.begins, args.ends)
        every, others = every + some, {**others, **{(n, line): seemed for line, seemed in its.items()}}
    report(every, others)


if __name__ == "__main__":
    main()
