#!/usr/bin/env python3
"""Something nearly like the lamp's name was heard in a line, and the line was let go. Did whoever judged it know of the sound as they were asked?

    python3 -B near_told.py --journal FILE [--journal FILE]... [--from HH:MM[:SS]] [--to HH:MM[:SS]] RUN...        RUN as slow.py reads it
    python3 -B near_told.py --test

FILE is `pai-mind`'s journal, `-o short-unix`. It prints counts, clocks, scores, times and the ends of line ids: no word anybody said.

`pai-mind` tells its judge "you heard something much like your name: 80 of 100", so the near sound and the words do meet in one question (`for_me.rs`), if the sound
was there when it was asked. A line's best hearing is the mind's own (`score` of its settled verdict); from 0.5 to under 0.9 it is a near one. Each such line is one of:
  by name      called, and the name stood in its words
  judged yes   called, by the judge's word
  told         let go, and the last question about it was asked after the near sound had come
  not told     let go, and that question went out before the sound had come, or with a sound under 0.5 alone
  not asked    let go, and the journal has no answer of a judge for it

Set before the first run:
- Played calls (every line a call, as the list over music): five let go or more, else "too few" and they are read one by one. Half of them or more "not told": the fact
  comes too late, and that is a fault in `pai-mind`, to be shown in a red test. Half or more "told": the judge had it and weighed it so, and no fact is missing.
- Among people, a whole day: lines let go with a hearing of 0.7 and more. Over 1 an hour, and a judge that believed the sound more would cost row 6 more than row 1
  gets by it: then nothing is built on it. At 1 or under it is worth a count with a model."""
import argparse
import bisect
import collections
import gzip
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED += ("name/heard",)
LEAST, SURE, HIGH = 0.5, 0.9, 0.7
BEFORE_MS = 1_500  # NameHeard::BEFORE_US
BANDS = ((0.5, 0.7), (0.7, 0.8), (0.8, 0.9))
WAYS = ("by name", "judged yes", "told", "not told", "not asked")
SAID = re.compile(r"^(\d+\.\d+) .*pai-call: line (\S+) was said to: (\w+).*\(asked, (\d+) ms\)")


def journal(names):
    """By line: each answer of the judge, (when it was asked, whom it named)."""
    asked = collections.defaultdict(list)
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if found := SAID.search(text):
                    at, line, to, took = found.groups()
                    asked[line].append((float(at) * 1000 - int(took), to))
    return {line: sorted(some) for line, some in asked.items()}


def lay_out(told, asked):
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    times = [at for at, _ in clocks]
    if not clocks:
        return []

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    # Each hearing by when it was told, and when it had been said.
    heard = [(at, at - (body.get("ago_ms") or 0), body.get("score") or 0) for at, topic, body in told if topic == "name/heard"]
    finals, out = {}, {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final") and body.get("start_us"):
            finals.setdefault(body["line"], (wall(body["start_us"], at), at, bool((body.get("words") or "").strip())))
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            out[body["line"]] = (at, body)
    some = []
    for name, (at, body) in out.items():
        score, final = body.get("score") or 0, finals.get(name)
        # The bus carries 0.9 as 0.8999...: told to three places it is the bar itself.
        if final is None or not final[2] or not LEAST <= round(score, 3) < SURE or body.get("kind") in ("stop", "pause"):
            continue
        start, over, _ = final
        its = [(came, value) for came, said, value in heard if start - BEFORE_MS <= said <= over and value <= score + 0.001]
        asks = asked.get(name, [])
        last = asks[-1] if asks else None
        known = max((value for came, value in its if last and came <= last[0]), default=0)
        first = min((came for came, value in its if value >= LEAST), default=None)
        if body["called"]["open"]:
            way = "by name" if body["called"].get("why") == "name" else "judged yes"
        else:
            way = "not asked" if last is None else "told" if known >= LEAST else "not told"
        some.append({"line": name, "at": start, "score": score, "way": way, "said_to": body.get("said_to") or "-", "known": known,
                     "late": None if last is None or first is None else first - last[0], "asks": len(asks)})
    return sorted(some, key=lambda one: one["at"])


def tell(some, hours, lines):
    out = [f"{len(some)} lines with words and a near hearing of its name, in {hours:.1f} h", "", "| best hearing | lines | " + " | ".join(WAYS) + " |", "|---|---:|" + "---:|" * len(WAYS)]
    for low, high in BANDS:
        these = [one for one in some if low <= round(one["score"], 3) < high]
        out.append(f"| {low} to {high} | {len(these)} | " + " | ".join(str(sum(one["way"] == way for one in these)) for way in WAYS) + " |")
    let_go = [one for one in some if one["way"] in ("told", "not told", "not asked")]
    high = [one for one in let_go if round(one["score"], 3) >= HIGH]
    ways = collections.Counter(one["way"] for one in let_go)
    out += ["", f"let go: {len(let_go)}, said to be for: {dict(collections.Counter(one['said_to'] for one in let_go))}",
            f"as played calls: too few, {len(let_go)} let go, 5 wanted; read them one by one" if len(let_go) < 5 else
            f"as played calls: {'the fact comes too late' if 2 * ways['not told'] >= len(let_go) else 'the judge had it' if 2 * ways['told'] >= len(let_go) else 'no one cause'}: {dict(ways)}",
            f"as a day among people: {len(high)} let go with {HIGH} and more, {len(high) / hours:.1f} an hour: " + ("nothing to build on it" if len(high) / hours > 1 else "worth a count with a model")]
    for one in let_go if lines else []:
        late = "-" if one["late"] is None else f"{one['late'] / 1000:+.1f}"
        out.append(f"  {slow.clock(one['at'])}  {one['score']:.2f}  {one['way']}, for {one['said_to']}: the sound came {late} s from the last of {one['asks']} questions, which knew {one['known']:.2f}   {one['line'][-14:]}")
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser()
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--lines", action="store_true", help="each line let go, by clock")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0]) < args.ends]
    asked = journal(args.journal)
    some = lay_out(told, asked)
    if not told or not asked:
        sys.exit(f"nothing to read: {len(told)} rows of the bus, {len(asked)} lines the judge was asked about in the journal")
    times = [at for at, _, _ in told]
    print(tell(some, max((max(times) - min(times)) / 3_600_000, 1 / 60), args.lines))


def test():
    base = 1_798_000_000_000
    us = lambda ms: (ms + 7_000_000) * 1000
    row = lambda ms, topic, **body: (base + ms, topic, body)

    def line(name, ms, score, called=False, why=None, said_to="person", heard=(), words="w w w"):
        out = [row(at, "name/heard", score=value, ago_ms=ago) for at, value, ago in heard]
        return [*out, row(ms + 2_000, "hearing/line", line=name, final=True, start_us=us(ms), words=words),
                row(ms + 2_600, "call/verdict", line=name, settled=True, score=score, said_to=said_to, called={"open": called, "why": why}, at_us=us(ms + 2_600))]

    told = [
        *line("told", 10_000, 0.8, heard=[(10_300, 0.6, 100), (10_500, 0.8, 200)]),
        *line("late", 20_000, 0.79, heard=[(22_300, 0.79, 900)]),
        # Nearly nothing was known as it was asked, and the rest came behind it.
        *line("low", 30_000, 0.86, heard=[(30_300, 0.3, 0), (32_300, 0.86, 900)]),
        *line("unasked", 40_000, 0.7, heard=[(40_200, 0.7, 0)]),
        *line("yes", 50_000, 0.75, True, "for_me", "lamp", [(50_200, 0.75, 0)]),
        *line("name", 60_000, 0.89, True, "name", None, [(60_200, 0.89, 0)]),
        # None of ours: a sure sound, none, and no word in it.
        *line("sure", 70_000, 0.9, heard=[(70_200, 0.9, 0)]),
        *line("none", 80_000, None),
        *line("wordless", 90_000, 0.8, heard=[(90_200, 0.8, 0)], words=""),
    ]
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        for name, ms in (("told", 11_000), ("told", 12_100), ("late", 22_100), ("low", 32_100), ("yes", 52_100)):
            file.write(f"{(base + ms + 400) / 1000:.6f} lamp pai-mind[1]: pai-call: line {name} was said to: Person (asked, 400 ms)\n")
        file.flush()
        asked = journal([file.name])
    assert len(asked["told"]) == 2 and abs(asked["told"][1][0] - base - 12_100) < 2, asked
    some = lay_out(told, asked)
    assert {one["line"]: one["way"] for one in some} == {"told": "told", "late": "not told", "low": "not told", "unasked": "not asked", "yes": "judged yes", "name": "by name"}, some
    by = {one["line"]: one for one in some}
    assert by["told"]["known"] == 0.8 and by["low"]["known"] == 0.3 and abs(by["late"]["late"] - 200) < 2, by
    text = tell(some, 1, True)
    assert "too few, 4 let go" in text and "4 let go with 0.7 and more, 4.0 an hour: nothing to build" in text and "| 0.8 to 0.9 | 3 | 1 | 0 | 1 | 1 | 0 |" in text, text
    many = [dict(by["late"], line=str(n)) for n in range(5)]
    assert "the fact comes too late" in tell(many, 10, False) and "0.5 an hour: worth a count" in tell(many, 10, False)
    assert "the judge had it" in tell([dict(by["told"], line=str(n)) for n in range(5)], 1, False)
    print("near_told: fits")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
