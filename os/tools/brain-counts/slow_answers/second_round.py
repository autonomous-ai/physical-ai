#!/usr/bin/env python3
"""Asked again once it has acted: how much of that second ask does the model's service know from the first, and what does the rest cost?

    python3 -B -I second_round.py [--from HH:MM] [--to HH:MM] JOURNAL...      `journalctl`, any `-o short…`, plain or .gz
    python3 -B -I second_round.py --try                                       an invented journal, checked

An answer that acts before it has a word asks the model twice, and the second time costs 770 ms in the middle, 685 of them until the first piece comes (30 of 140
answers, 28 Dec, #13080). A service that has read a question before reads only what is new behind the first change. Of the second ask that is the call and what came
of it, some 200 tokens; the 25,000 before stand as they stood. If they are read anew all the same, that wait is ours or the service's to mend. If not, it is the model's.

`pai-mind` writes each ask's size, tokens and times. The talk's own asks are those with no name or by the name of "the talk" (since 28 Dec). The second round is the first one behind a first ask
that is told the same and offered the same, with more lines, before the journal has the line of its answer, where that line tells of two rounds or more. Behind one with
a single round it is the look back at what it did. It prints counts, tokens and times: no word anybody said, no line's id.

What follows, written before any run:
  - the second round has more than 2,000 new tokens in the middle: something before the call moves between the two, and I look for what
  - fewer, and begun no later than 100 ms after a first ask with as few new ones: nothing in `pai-mind` to gain there, and this piece is closed
  - fewer, and later than that: what stands between is the service's or the way to it, told as such

First run, 29 Dec, 1:05: 32 second asks, 234 new tokens in the middle. But 45 answers had two rounds, and an ask that is told or offered something else than the first
passed for a first one. So the last table says of every answer with two rounds what its second ask was beside its first, and what that cost."""
import argparse, datetime, gzip, re, sys

ASK = re.compile(r"pai-mind: an ask: (?:([^;]*?), )?told (\d+) bytes, functions (\d+), lines (\d+); (?:(\d+) tokens(?:, (\d+) known from before)?(?:, (\d+) in the answer)?|tokens not told); "
                 r"headers at (\d+) ms, (?:begun at (\d+) ms|not begun)")
LINE = re.compile(r"pai-mind: line \S+: [a-z_ ]+; first words (?:\d+ ms|none), the end \d+ ms after it came; \d+ acts(.*)")
STAMP = re.compile(r"^(?:(\d{9,10}\.\d+)|\S+ +\d+ (\d\d:\d\d)|\d{4}-\d\d-\d\dT(\d\d:\d\d))")
FEW = 2000


def clock(text):
    found = STAMP.match(text)
    if not found:
        return None
    return datetime.datetime.fromtimestamp(float(found[1])).strftime("%H:%M") if found[1] else found[2] or found[3]


def asks(texts, begin=None, end=None):
    """The talk's asks as (kind, ask): `first`, `second` (it has acted), `more` (a third and on) and `look back`; and how many answers had two rounds."""
    out, held, answers, beside = [], [], 0, []
    for text in texts:
        at = clock(text)
        if at and (begin and at < begin or end and at > end):
            continue
        found = ASK.search(text)
        if found and (found[1] or "the talk").startswith("the talk"):
            told, functions, lines = (int(found[n]) for n in (2, 3, 4))
            number = lambda n: int(found[n]) if found[n] else None
            held.append({"same": (told, functions), "lines": lines, "tokens": number(5), "known": number(6), "answer": number(7), "headers": number(8), "begun": number(9)})
        found = LINE.search(text)
        if found:
            rounds = len(re.findall(r"; model \d+: asked at", found[1]))
            answers += rounds > 1
            before = None
            again = 0
            for ask in held:
                if before and ask["same"] == before["same"] and ask["lines"] > before["lines"]:
                    again += 1
                    kind = "look back" if again >= max(rounds, 1) else "second" if again == 1 else "more"
                else:
                    kind, again = "first", 0
                before = ask
                out.append((kind, ask))
            if rounds > 1:
                beside.append(what_moved(held))
            held = []
    return out, answers, beside


def what_moved(held):
    """Of an answer with two rounds: what its second ask was beside its first, and that ask. The best pair of its asks, one behind the other, whose lines grew."""
    pairs = [(one, two) for one, two in zip(held, held[1:]) if two["lines"] > one["lines"]]
    if not pairs:
        return ("one ask in the journal" if len(held) == 1 else "none" if not held else "no ask with more lines"), None
    one, two = next((pair for pair in pairs if pair[0]["same"] == pair[1]["same"]), pairs[0])
    told_, functions = (two["same"][n] != one["same"][n] for n in (0, 1))
    return ("no functions" if not two["same"][1] else "told and offered otherwise" if told_ and functions else "told otherwise" if told_ else "offered otherwise" if functions else "the same"), two


def middle(values, of=0.5):
    values = sorted(value for value in values if value is not None)
    return values[min(len(values) - 1, int(len(values) * of))] if values else None


def told(found, answers, beside):
    new = lambda ask: None if ask["tokens"] is None or ask["known"] is None else ask["tokens"] - ask["known"]
    kinds = {kind: [ask for one, ask in found if one == kind] for kind in ("first", "second", "more", "look back")}
    show = lambda value: "–" if value is None else f"{value:,}"
    print(f"{len(found)} asks of the talk, {answers} answers with two rounds or more\n")
    print("| the talk's ask | asks | without a count | tokens | new to the service, middle | nine in ten | headers, ms | begun, middle ms | nine in ten |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for kind, some in kinds.items():
        news = [new(ask) for ask in some]
        print("| " + " | ".join([kind, str(len(some)), str(news.count(None)), show(middle([ask["tokens"] for ask in some])), show(middle(news)), show(middle(news, .9)),
                                show(middle([ask["headers"] for ask in some])), show(middle([ask["begun"] for ask in some])), show(middle([ask["begun"] for ask in some], .9))]) + " |")
    print("\n| new to the service | first asks | begun, middle ms | second asks | begun, middle ms |\n|---|---:|---:|---:|---:|")
    edges = [0, 500, FEW, 8000, 16000, 10 ** 9]
    for low, high in zip(edges, edges[1:]):
        row = [[ask["begun"] for ask in kinds[kind] if new(ask) is not None and low <= new(ask) < high] for kind in ("first", "second")]
        print(f"| {low:,} to {high:,} | " .replace("1,000,000,000", "all") + " | ".join(f"{len(one)} | {show(middle(one))}" for one in row) + " |")
    second = middle([new(ask) for ask in kinds["second"]])
    few = middle([ask["begun"] for ask in kinds["first"] if new(ask) is not None and new(ask) < FEW])
    begun = middle([ask["begun"] for ask in kinds["second"]])
    verdict = "no second round, or no count of its tokens" if second is None else "what stands before the call is read anew" if second > FEW else \
        "few new ones, and no first ask with as few to hold it against" if few is None else "nothing to gain in pai-mind" if begun <= few + 100 else "few new ones, and later all the same"
    print(f"\n**{verdict}**")
    print("\n| answers with two rounds: the second ask beside the first | answers | new to the service, middle | begun, middle ms |\n|---|---:|---:|---:|")
    for how in sorted({one for one, _ in beside}, key=lambda how: how != "the same"):
        some = [ask for one, ask in beside if one == how]
        print(f"| {how} | {len(some)} | {show(middle([new(ask) for ask in some if ask]))} | {show(middle([ask['begun'] for ask in some if ask]))} |")
    return kinds, verdict


def lines_of(name):
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        yield from file


def try_it():
    ask = lambda lines, tokens, known, begun, told=20000, what="", functions=60000: (
        f"Dec 28 21:0{lines % 9}:00 lamp pai-mind[7]: pai-mind: an ask: {what}told {told} bytes, functions {functions}, lines {lines}; {tokens} tokens, {known} known from before, 40 in the answer; headers at 300 ms, begun at {begun} ms")
    line = lambda rounds: "Dec 28 21:05:00 lamp pai-mind[7]: pai-mind: line l-1: said; first words 900 ms, the end 2000 ms after it came; 1 acts" + "".join(
        f"; model {n + 1}: asked at 10 ms, begun at 500 ms, done at 700 ms" for n in range(rounds))
    for known, wanted in ((24900, "nothing to gain in pai-mind"), (100, "what stands before the call is read anew")):
        journal = [ask(100, 25000, 24000, 600), ask(30, 90, 0, 200, what="who a line is for, ", functions=2), ask(400, 25200, known, 650), ask(600, 25400, 25000, 640), line(2),
                   ask(120, 25000, 24500, 580, told=21000), ask(300, 25100, 24990, 600, told=21000), line(1), ask(90, 25000, 24500, 610, told=22000), line(1)]
        kinds, verdict = told(*asks(journal))
        assert [len(kinds[kind]) for kind in ("first", "second", "more", "look back")] == [3, 1, 0, 2], {kind: len(some) for kind, some in kinds.items()}
        assert verdict == wanted, verdict
    named = lambda text: text.replace("an ask: told", "an ask: the talk, told")
    for second, how in ((ask(400, 25200, 24900, 650), "the same"), (ask(400, 25200, 3000, 650, told=20400), "told otherwise"), (ask(400, 9000, 3000, 650, functions=0), "no functions"),
                        (ask(400, 25200, 3000, 650, functions=61000), "offered otherwise"), (ask(60, 25200, 3000, 650), "no ask with more lines")):
        beside = asks([named(ask(100, 25000, 24000, 600)), named(second), line(2)])[2]
        assert [one for one, _ in beside] == [how], (how, beside)
    assert not asks(journal, "22:00")[0] and clock("1766930700.123 lamp x") and clock("2026-12-28T21:05:00+0700 x") == "21:05"
    print("the reader is right about an invented journal")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--try", action="store_true", dest="trying")
    parser.add_argument("--from", dest="begin")
    parser.add_argument("--to", dest="end")
    parser.add_argument("journal", nargs="*")
    args = parser.parse_args()
    if args.trying:
        try_it()
    elif not args.journal:
        sys.exit("which journal?")
    else:
        told(*asks((text for name in args.journal for text in lines_of(name)), args.begin, args.end))
