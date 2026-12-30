#!/usr/bin/env python3
"""The answers that waited for "whether they want the rest": was that about the answer just cut off, or about an older one?

    which_rest.py --journal JOURNAL [--journal ...] [--from HH:MM] [--to HH:MM] BUS...       BUS: mind/decision
    which_rest.py --test

`rest.rs` asks two questions side by side: of the answer that was cut just now, and one of all those kept from before. An answer waits for both, the second after the first.
 - older: the journal has "of N rests kept from before they want" up to the end of that wait
 - just now: the last answer to a line before this one was cut, by `mind/decision`
It prints counts, times and the ends of line ids, no word anybody said.

What it's for: two heads ask about an older answer only where somebody had said "wait" (`7b2c6c91bf`, `1a3ac5e775`). They end the whole wait where the older one stood alone, and the part behind the first question where both did.
Bar, set before any run: "nearly all of it" is three in four of the seconds waited over a second. Where both were asked nothing is counted as won."""
import argparse
import gzip
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among
import slow

BEFORE = re.compile(r"^(\d+\.\d+) .*pai-mind: of (\d+) rests kept from before they want: (.+)$")
LONG_MS, AHEAD_MS = 1_000, 6_000


def kept_before(names):
    out = []
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            out += [(float(found[1]) * 1000, found[3].strip()) for text in file if (found := BEFORE.search(text.rstrip()))]
    return sorted(out)


def cut_before(decisions):
    """The lines whose answer came right behind one that was cut. `decisions`: (at, body), in the order they were told."""
    out, cut, last = set(), None, None
    for _, body in decisions:
        if body.get("cause") != "line" or not body.get("said"):
            continue
        line = body.get("cause_id")
        if line != last and cut is not None and cut != line:
            out.add(line)
            cut = None
        last = line
        if body.get("over"):
            cut = line if body["over"] == "cut" else None
    return out


def sort(waits, began, before, just):
    """(line, ms, "older" | "just now" | "both" | "neither", what they wanted of the older) of each answer that waited."""
    out = []
    for line, ms in waits.items():
        if line not in began:
            continue
        at = began[line]
        mine = [wanted for then, wanted in before if at - AHEAD_MS <= then <= at + ms + 100]
        kind = {(True, False): "older", (False, True): "just now", (True, True): "both", (False, False): "neither"}[bool(mine), line in just]
        out.append((line, ms, kind, mine[-1] if mine else ""))
    return out


def tell(some):
    out = ["| about | answers that waited | over 1 s | the middle, ms | the longest | seconds in all, of those over 1 s |", "|---|---:|---:|---:|---:|---:|"]
    long = lambda kind: [ms for _, ms, one, _ in some if one == kind and ms >= LONG_MS]
    for kind in ("older", "just now", "both", "neither"):
        times = [ms for _, ms, one, _ in some if one == kind]
        out.append(f"| {kind} | {len(times)} | {len(long(kind))} | {slow.middle(times) if times else 0} | {max(times, default=0)} | {sum(long(kind)) / 1000:.1f} |")
    every = sum(sum(long(kind)) for kind in ("older", "just now", "both", "neither"))
    out.append(f"an older rest was wanted in {sum(wanted.isdigit() for *_, wanted in some)}")
    out += [f"  {ms} ms, {kind}   {line[-14:]}" for line, ms, kind, _ in sorted(some, key=lambda one: -one[1]) if ms >= LONG_MS]
    share = sum(long("older")) / every if every else 0
    return [*out, f"the older one alone: {100 * share:.0f} of 100 of those seconds. " + ("**nearly all of it**" if share >= 0.75 else "**not nearly all of it**")]


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    slow.WANTED = ("mind/decision",)
    just = set()
    for run in args.runs:
        just |= cut_before([(at, body) for at, _, body in slow.rows(run)])
    began = {line: one[0] for line, one in among.journal(args.journal).items() if args.begins <= slow.clock(one[0])[:5] < args.ends}
    waits = {line: named["wait: the rest"] for line, named in among.by_name(args.journal).items() if "wait: the rest" in named}
    print("\n".join(tell(sort(waits, began, kept_before(args.journal), just))))


def test():
    say = lambda line, over=None, said=True: (0, {"cause": "line", "cause_id": line, "said": said} | ({"over": over} if over else {}))
    just = cut_before([say("a"), say("a", "cut"), say("b"), say("b", "whole"), say("c"), say("c", "cut"), say("c2", said=False), say("d"), say("d", "cut"), say("e")])
    assert just == {"b", "d", "e"}, just
    base = 1_798_000_000.0
    with tempfile.NamedTemporaryFile("w+", suffix=".txt") as file:
        file.write(f"{base + 12:.3f} lamp pai-mind[1]: pai-mind: of 2 rests kept from before they want: none\n{base + 33:.3f} lamp pai-mind[1]: pai-mind: of 1 rests kept from before they want: 1\n")
        file.flush()
        before = kept_before([file.name])
    ms = lambda s: (base + s) * 1000
    some = sort({"a": 2_100, "b": 3_000, "d": 3_500, "x": 50}, {"a": ms(10), "b": ms(20), "d": ms(30), "x": ms(50)}, before, just)
    assert [(line, kind, wanted) for line, _, kind, wanted in some] == [("a", "older", "none"), ("b", "just now", ""), ("d", "both", "1"), ("x", "neither", "")], some
    text = "\n".join(tell(some))
    assert "| older | 1 | 1 | 2100 |" in text and "wanted in 1" in text and "24 of 100" in text and "not nearly" in text, text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
