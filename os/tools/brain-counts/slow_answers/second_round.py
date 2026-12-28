#!/usr/bin/env python3
"""Asked again once it has acted: how much of that second ask does the model's service know from the first, and what does the rest cost?

    python3 -B -I second_round.py JOURNAL...      `journalctl`, any `-o short…`, plain or .gz, each file by itself
    python3 -B -I second_round.py --try           an invented journal, checked

An answer that acts before it has a word asks the model twice, and the second time costs 770 ms in the middle, 685 of them until the first piece comes (30 of 140
answers, 28 Dec, #13080). A service that has read a question before reads only what is new behind the first change. Of the second ask that is the call and what came
of it; what stands before stays as it was. If it is read anew all the same, that wait can be mended. If not, it is the service's.

The journal has a line for each answer, with when each of its rounds was asked and begun, and one for each ask, with its size, its tokens and how long it took to begin.
**An ask is found by that time**, among the talk's own within NEAR lines of its answer's, and not by its place: an ask is written down when it has ended, before its
answer's line or behind it. The first two runs (29 Dec, 1:05 and 1:11) went by place: they missed 13 of 45, and the second gave them the wrong asks.
It prints counts, tokens and times: no word anybody said, no line's id.

Written before the third run, for the second rounds that are found, 40 of 45 at least or it says nothing:
  - 5 or more have over 2,000 new tokens, and begin 100 ms or more later than the others: something moves before the call, and I look for what
  - else nothing in `pai-mind` makes that round longer, and this piece is closed"""
import argparse, gzip, re, sys

ASK = re.compile(r"pai-mind: an ask: (?:([^;]*?), )?told (\d+) bytes, functions (\d+), lines (\d+); (?:(\d+) tokens(?:, (\d+) known from before)?(?:, \d+ in the answer)?|tokens not told); "
                 r"headers at (\d+) ms, (?:begun at (\d+) ms|not begun)")
LINE = re.compile(r"pai-mind: line \S+: [a-z_ ]+; first words (?:\d+ ms|none), the end \d+ ms after it came; \d+ acts(.*)")
ROUND = re.compile(r"; model \d+: asked at (\d+) ms, (?:begun at (\d+) ms|not begun)")
NEAR, CLOSE_MS, MANY, FEW_ANSWERS = 400, 40, 2000, 5


def second_rounds(texts):
    """Every answer's second round: how long it took to begin, its ask if it is found, and whether one before it was told and offered the same with fewer lines. And all asks."""
    asks, answers = [], []
    for at, text in enumerate(texts):
        found = ASK.search(text)
        if found and (found[1] or "the talk").startswith("the talk"):
            number = lambda n: int(found[n]) if found[n] else None
            asks.append({"at": at, "same": (number(2), number(3)), "lines": number(4), "tokens": number(5), "known": number(6), "begun": number(8)})
        found = LINE.search(text)
        if found:
            rounds = ROUND.findall(found[1])
            if len(rounds) > 1 and rounds[1][1]:
                answers.append((at, int(rounds[1][1]) - int(rounds[1][0])))
    out, taken = [], set()
    for at, took in answers:
        near = [ask for ask in asks if abs(ask["at"] - at) <= NEAR and ask["begun"] is not None and abs(ask["begun"] - took) <= CLOSE_MS and ask["at"] not in taken]
        # Of several, one that goes on from an ask told and offered the same; then the one nearest in time.
        follows = lambda ask: any(one["same"] == ask["same"] and one["lines"] < ask["lines"] and 0 < ask["at"] - one["at"] <= NEAR for one in asks)
        ask = min(near, key=lambda ask: (not follows(ask), abs(ask["begun"] - took)), default=None)
        if ask:
            taken.add(ask["at"])
        out.append({"took": took, "ask": ask, "follows": bool(ask) and follows(ask)})
    return out, asks


def middle(values, of=0.5):
    values = sorted(value for value in values if value is not None)
    return values[min(len(values) - 1, int(len(values) * of))] if values else None


def new(ask):
    return None if not ask or ask["tokens"] is None or ask["known"] is None else ask["tokens"] - ask["known"]


def told(rounds, asks):
    show = lambda value: "–" if value is None else f"{value:,}"
    counted = [one for one in rounds if new(one["ask"]) is not None]
    moved = [one for one in counted if new(one["ask"]) > MANY]
    still = [one for one in counted if new(one["ask"]) <= MANY]
    print(f"{len(asks)} asks of the talk, {len(rounds)} answers with a second round\n\n| the second round | answers | behind one told and offered the same | new to the service, middle | begun, middle ms | nine in ten |\n|---|---:|---:|---:|---:|---:|")
    for name, some in (("all", rounds), ("found, with a count", counted), (f"at most {MANY:,} new tokens", still), ("more than that", moved), ("not found, or no count", [one for one in rounds if one not in counted])):
        took = [one["took"] for one in some]
        print(f"| {name} | {len(some)} | {sum(one['follows'] for one in some)} | {show(middle([new(one['ask']) for one in some]))} | {show(middle(took))} | {show(middle(took, .9))} |")
    begun = [ask["begun"] for ask in asks if ask["begun"] is not None]
    print(f"\nall asks of the talk: begun within 500 ms {sum(ms <= 500 for ms in begun)} of {len(begun)}, the middle {show(middle(begun))} ms")
    verdict = "too few found" if len(counted) * 45 < len(rounds) * 40 else "something moves before the call" if len(moved) >= FEW_ANSWERS and middle([one["took"] for one in moved]) >= (middle([one["took"] for one in still]) or 0) + 100 else "closed"
    print(f"\n**{verdict}**")
    return verdict


def lines_of(name):
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        return list(file)


def try_it():
    ask = lambda lines, known, begun, told=20000, what="", functions=60000: (
        f"pai-mind: an ask: {what}told {told} bytes, functions {functions}, lines {lines}; 25000 tokens, {known} known from before, 40 in the answer; headers at 300 ms, begun at {begun} ms")
    line = lambda *took: "pai-mind: line l-1: said; first words 900 ms, the end 2000 ms after it came; 1 acts" + "".join(f"; model {n + 1}: asked at 10 ms, begun at {10 + ms} ms, done at 3000 ms" for n, ms in enumerate(took))
    # The second ask before its answer's line, behind it, and with another line's begun talk between the two.
    before = [ask(100, 9000, 600), ask(400, 24800, 702), line(600, 700)]
    behind = [ask(100, 9000, 610, 21000), line(610, 800), ask(400, 24800, 801, 21000, "the talk, ")]
    between = [ask(100, 9000, 620, 22000), ask(90, 9000, 930, 23000), ask(30, 0, 750, 90, "who a line is for, ", 2), ask(400, 24800, 749, 22000), line(620, 750)]
    rounds, asks = second_rounds(before + behind + between + [line(600)])
    assert len(rounds) == 3 and all(one["follows"] and new(one["ask"]) == 200 for one in rounds), rounds
    assert told(rounds, asks) == "closed"
    anew = [text for n in range(6) for text in (ask(100, 9000, 600 + n, 30000 + n), ask(400, 3000, 900 + n, 40000 + n), line(600 + n, 900 + n))]
    rounds, asks = second_rounds((before + behind + between) * 1 + anew)
    assert told(rounds, asks) == "something moves before the call" and sum(one["follows"] for one in rounds) == 3
    assert told(*second_rounds([line(600, 700)])) == "too few found"
    print("the reader is right about an invented journal")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--try", action="store_true", dest="trying")
    parser.add_argument("journal", nargs="*")
    args = parser.parse_args()
    if args.trying:
        try_it()
    elif not args.journal:
        sys.exit("which journal?")
    else:
        rounds, asks = [], []
        for name in args.journal:
            its_rounds, its_asks = second_rounds(lines_of(name))
            rounds, asks = rounds + its_rounds, asks + its_asks
        told(rounds, asks)
