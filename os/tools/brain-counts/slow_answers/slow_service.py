#!/usr/bin/env python3
"""Was it the question that was slow, or whoever answers it? Every ask `pai-mind` made of a model, by what it was for, and how long until its answer began.

  slow_service.py --journal JOURNAL [--from HH:MM] [--to HH:MM] [--against HH:MM-HH:MM]
  slow_service.py --test

From the journal of pai-mind alone (short-unix). It prints the program's own names of its questions, clocks and times: no word anybody said, no line's id but its end.

Nine answers of 29 Dec, 15:22 to 17:49, stood still for 1.6 to 10.4 s before the talk was asked, on two small questions: "do they want the rest?" and "is it the same request?". The second
is asked in a race with the talk's own new answer, and whoever is first ends the wait. So where that took 10 s, both were silent.
Set before the first run, by all asks with an answer, `--from` to `--to` beside `--against`:
  whoever answers  the share of asks begun after more than 2 s is at least twice as large, and in three kinds or more: then it's no question's fault, and none is mended for it
  the question     it is so in those two kinds alone: then they are, and the talk mustn't wait for them
  neither          else, and I say so
Beside each such answer: which asks ended while it stood still, and when each had begun. Those are read one by one."""
import argparse, collections, gzip, re, sys

import slow

STAMP = r"^(\d+\.\d+) .*pai-mind: "
ASK = re.compile(STAMP + r"an ask: (?:(.+?), )?told \d+ bytes, .*; headers at (\d+) ms, (?:begun at (\d+) ms|not begun)")
NONE = re.compile(STAMP + r".* gave no answer \((.+?)\): ")
GIVEN_UP = re.compile(STAMP + r"an ask was given up at (\d+) ms, without a word yet: (?:(.+?), )?told ")
LINE = re.compile(STAMP + r"line (\S+): [a-z_ ]+; first words (?:\d+ ms|none), the end (\d+) ms after it came; \d+ acts; model 1: asked at (\d+) ms")
LATE_MS, STOOD_MS = 2_000, 1_500


def read(names):
    asks, none, up, stood = [], [], [], []
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if found := ASK.search(text):
                    asks.append((float(found[1]) * 1000, found[2] or "the talk itself", int(found[3]), found[4] and int(found[4])))
                elif found := GIVEN_UP.search(text):
                    up.append((float(found[1]) * 1000, found[3] or "the talk itself", int(found[2])))
                elif found := NONE.search(text):
                    none.append((float(found[1]) * 1000, re.sub(r"[^a-z0-9 ].*", "", found[2])))
                elif (found := LINE.search(text)) and int(found[4]) >= STOOD_MS:
                    began = float(found[1]) * 1000 - int(found[3])
                    stood.append((began, began + int(found[4]), found[2]))
    return asks, none, up, stood


def within(some, begins, ends):
    return [one for one in some if begins <= slow.clock(one[0])[:5] < ends]


def verdict(now, then):
    """`now` and `then`: by kind, (how many, how many late)."""
    share = lambda some: sum(late for _, late in some.values()) / max(sum(n for n, _ in some.values()), 1)
    worse = [kind for kind, (n, late) in now.items() if n >= 5 and late and late / n >= 2 * (then.get(kind, (0, 0))[1] / max(then.get(kind, (0, 0))[0], 1))]
    small = {"whether they want the rest", "whether it is the same ask"}
    if share(now) >= 2 * share(then) and share(now) > 0 and len(worse) >= 3:
        return f"whoever answers: late {100 * share(now):.0f} of 100 against {100 * share(then):.0f}, in {len(worse)} kinds"
    if worse and set(worse) <= small:
        return "the question: only " + " and ".join(worse)
    return f"neither: late {100 * share(now):.0f} of 100 against {100 * share(then):.0f}; twice as often in " + (", ".join(worse) or "no kind")


def table(asks):
    kinds = collections.defaultdict(list)
    for _, kind, _, begun in asks:
        if begun is not None:
            kinds[kind].append(begun)
    out = ["| asked for | asks | begun: the middle, ms | nine in ten | the longest | over 2 s |", "|---|---:|---:|---:|---:|---:|"]
    for kind, took in sorted(kinds.items(), key=lambda one: -len(one[1])):
        out.append(f"| {kind} | {len(took)} | {slow.middle(took)} | {slow.middle(took, 0.9)} | {max(took)} | {sum(ms > LATE_MS for ms in took)} |")
    return out, {kind: (len(took), sum(ms > LATE_MS for ms in took)) for kind, took in kinds.items()}


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--against")
    asks.add_argument("--journal", action="append", required=True)
    args = asks.parse_args(argv)
    every, none, up, stood = read(args.journal)
    tables = []
    for begins, ends in [(args.begins, args.ends), *([tuple(args.against.split("-"))] if args.against else [])]:
        told, by = table(within(every, begins, ends))
        tables.append(by)
        gone = collections.Counter(why for _, why in within(none, begins, ends))
        late = within(up, begins, ends)
        print(f"## {begins} to {ends}\n\n" + "\n".join(told) + f"\n\nno answer from the first who was asked: {sum(gone.values())} {dict(gone)}; given up by the program over 2 s without a word: {sum(ms > LATE_MS for _, _, ms in late)} of {len(late)}\n")
    if len(tables) == 2:
        print("by what was set before the run: " + verdict(*tables) + "\n")
    print("each answer that stood still for 1.5 s and more before the talk was asked:")
    for began, until, line in within(stood, args.begins, args.ends):
        print(f"  {slow.clock(began)}  {(until - began) / 1000:.1f} s   {line[-14:]}")
        near = [(at, f"{kind}: headers {heads}, begun {begun if begun is not None else 'never'} ms") for at, kind, heads, begun in every if began - 500 <= at <= until + 3_000]
        near += [(at, f"{kind}: given up at {ms} ms without a word") for at, kind, ms in up if began - 500 <= at <= until + 500]
        near += [(at, f"no answer from the first who was asked ({why})") for at, why in none if began - 500 <= at <= until + 500]
        for at, what in sorted(near):
            print(f"      {(at - began) / 1000:+.1f} s  {what}")


def test():
    import tempfile
    ask = lambda at, kind, begun: f"{at:.3f} lamp pai-mind[1]: pai-mind: an ask: {kind}told 10 bytes, functions 0, lines 5; 9 tokens, 1 known from before; headers at {begun - 10} ms, begun at {begun} ms\n"
    base = 1_798_000_000
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write(ask(base + 5, "whether they want the rest, ", 2_500) + ask(base + 6, "", 700))
        file.write(f"{base + 7:.3f} lamp pai-mind[1]: pai-mind: some-model (llm) gave no answer (no answer in time): other (llm) is asked the same\n")
        file.write(f"{base + 8:.3f} lamp pai-mind[1]: pai-mind: an ask was given up at 2100 ms, without a word yet: whether it is the same ask, told 10 bytes, functions 0, lines 1\n")
        file.write(f"{base + 10:.3f} lamp pai-mind[1]: pai-mind: line l-1: whole; first words 5000 ms, the end 7000 ms after it came; 0 acts; model 1: asked at 4000 ms, begun at 4500 ms\n")
        file.flush()
        asks, none, up, stood = read([file.name])
        assert [(kind, begun) for _, kind, _, begun in asks] == [("whether they want the rest", 2_500), ("the talk itself", 700)], asks
        assert none[0][1] == "no answer in time" and up[0][1:] == ("whether it is the same ask", 2_100), (none, up)
        assert [(round(began), round(until)) for began, until, _ in stood] == [((base + 3) * 1000, (base + 7) * 1000)], stood
        main(["--journal", file.name])
    few = {"a": (100, 2), "b": (50, 1), "c": (50, 1), "whether they want the rest": (20, 1)}
    assert verdict({"a": (100, 10), "b": (50, 5), "c": (50, 5), "whether they want the rest": (20, 1)}, few).startswith("whoever answers")
    assert verdict({"a": (100, 2), "b": (50, 1), "c": (50, 1), "whether they want the rest": (20, 8)}, few).startswith("the question")
    assert verdict(few, few).startswith("neither")
    # A name with a comma in it (Rooms A on #13196, 30 Dec).
    row = "1798000000.000 lamp pai-mind[1]: pai-mind: an ask: whether they have finished, afresh, told 900 bytes, functions 0; headers at 90 ms, begun at 120 ms, whole at 130 ms"
    assert ASK.search(row)[2] == "whether they have finished, afresh" and ASK.search(row.replace("whether they have finished, afresh, ", ""))[2] is None
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
