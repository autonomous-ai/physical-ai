#!/usr/bin/env python3
"""What lies before an answer's first letter: the way there, or the service? And do the thoughts and the talk's questions wait for each other? By the journals alone.

    the_way_or_the_service.py [--from HH:MM] [--to HH:MM] [--day YYYY-MM-DD] JOURNAL...      `journalctl -o short-unix` of pai-thought and of pai-mind, also .gz
    the_way_or_the_service.py --test

It prints counts and times: no word anybody said. Each ask leaves a line as its answer ends: how long it was, the tokens read and written, when the answer's head came and when its first letter did.
- *to the head*: the way there and back, everything sent, and whatever waiting comes before the service says that it answers
- *from the head to the first letter*: the service reads, looks, thinks
A service may send its head only with the first word; then the two can't be parted, and this says so.
**Read, set before the run,** from thirty asks on:
- *the way*: to the head, in the middle, 0.6 s and more for a thought, and at least half of all until its first letter
- *the service*: from the head to the first letter 0.6 s and more, and at least half
- *not to be parted*: from the head to the first letter under 0.05 s in the middle
- *it thinks first*: a question to be answered by one word that wrote 30 tokens and more in the middle. What comes before its first letter is its own thinking then, and no queue
- *they wait for each other*: a thought with one of the talk's questions on the same service (`SHARED`, by the code) between its asking and its first letter, beside one without within five minutes and with as many tokens to read within a tenth, each used once: 0.3 s later in the middle of thirty pairs. A question's beginning is reckoned from its end, less its first letter and 10 ms for each token behind it"""
import argparse, collections, datetime, gzip, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ASK = re.compile(r"an ask: (?:(?P<what>.+?), )?told (?P<told>\d+) bytes, functions \d+, lines (?P<lines>\d+); (?:(?P<read>\d+) tokens(?:, (?P<known>\d+) known from before)?(?:, (?P<wrote>\d+) in the answer)?|tokens not told); headers at (?P<head>\d+) ms, (?:begun at (?P<first>\d+) ms|not begun)")
STEP = "a step"
SHARED = ("whether they want the rest", "whether they want not to be heard", "whose words they are", "whether it is still to sleep", "whether they asked for what it keeps", "whether what stands is about the same", "whether they still want what a stop came before", "a look it promised")
NEAR, PAIRS, MS_A_TOKEN = 300_000, 30, 10


def rows(names):
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                found = ASK.search(text)
                if not found:
                    continue
                head = text.split(" ", 1)[0]
                try:
                    at = (float(head) if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp()) * 1000
                except ValueError:
                    continue
                one = {key: int(value) if value and value.isdigit() else value for key, value in found.groupdict().items()}
                yield {**one, "at": at, "what": one["what"] or "no name"}


def begun(one):
    return one["at"] - one["first"] - MS_A_TOKEN * (one["wrote"] or 0)


def middle(some, part=0.5):
    some = sorted(some)
    return some[min(int(len(some) * part), len(some) - 1)] if some else None


def waits(steps, others):
    """How much later a thought's first letter was with a question beside it, pair by pair; how many had one beside them."""
    spans = sorted((begun(one), one["at"]) for one in others)
    beside, free = [], []
    for one in sorted(steps, key=lambda one: one["at"]):
        since = begun(one)
        (beside if any(a < since + one["first"] and b > since for a, b in spans) else free).append(one)
    out = []
    for one in beside:
        near = [other for other in free if abs(other["at"] - one["at"]) <= NEAR and abs(other["read"] - one["read"]) * 10 <= one["read"]]
        if near:
            other = min(near, key=lambda other: abs(other["at"] - one["at"]))
            free.remove(other)
            out.append(one["first"] - other["first"])
    return out, len(beside)


def tell(asks):
    kinds = collections.defaultdict(list)
    for one in asks:
        kinds[one["what"]].append(one)
    if not kinds:
        print("**Not one ask in this window: nothing can be said.**")
        raise SystemExit(1)
    print("| what was asked | asks | never begun | tokens read | known from before | written | to the head, ms | nine in ten | from there to the first letter, ms | nine in ten |\n|---|" + "---:|" * 9)
    said = {}
    for what, its in sorted(kinds.items(), key=lambda one: -len(one[1])):
        came = [one for one in its if one["first"] is not None]
        if not came:
            print(f"| {what} | {len(its)} | {len(its)} |" + " – |" * 7)
            continue
        of = lambda key: middle([one[key] for one in came if one[key] is not None])  # noqa: E731, B023
        show = lambda value: "–" if value is None else value  # noqa: E731
        head, rest = [one["head"] for one in came], [one["first"] - one["head"] for one in came]
        print(f"| {what} | {len(its)} | {len(its) - len(came)} | {show(of('read'))} | {show(of('known'))} | {show(of('wrote'))} | {middle(head)} | {middle(head, 0.9)} | {middle(rest)} | {middle(rest, 0.9)} |")
        if len(came) < PAIRS:
            continue
        way, service = middle(head), middle(rest)
        said[what] = ("not to be parted" if service < 50 else "the way" if way >= 600 and way >= service else "the service" if service >= 600 else "neither is 0.6 s")
        if what.startswith("whether") and (of("wrote") or 0) >= 30:
            said[what] += ", and it thinks first"
    print("\n" + "\n".join(f"- {what}: **{so}**" for what, so in said.items() if what == STEP or what in SHARED))
    steps = [one for one in kinds[STEP] if one["first"] is not None and one["read"]]
    others = [one for what in SHARED for one in kinds.get(what, []) if one["first"] is not None]
    pairs, beside = waits(steps, others)
    late = middle(pairs)
    said["wait"] = None if len(pairs) < PAIRS else late >= 300
    print(f"\n{len(steps)} thoughts, {beside} with one of the talk's {len(others)} questions beside them on the same service; {len(pairs)} pairs, the first letter later by {'–' if late is None else late} ms · **they wait for each other: {'too few' if said['wait'] is None else 'yes' if said['wait'] else 'no'}**")
    return said


def test():
    def line(at, what, read, wrote, head, first, known=None):
        tokens = f"{read} tokens" + (f", {known} known from before" if known is not None else "") + f", {wrote} in the answer"
        return f"{at / 1000:.6f} lamp pai[1]: pai-mind: an ask: {what}, told 21034 bytes, functions 0, lines 4100; {tokens}; headers at {head} ms, " + (f"begun at {first} ms" if first is not None else "not begun") + "\n"

    import os, tempfile  # noqa: E401
    base = 1_798_000_000_000

    def read(lines):
        with tempfile.TemporaryDirectory() as folder:
            name = os.path.join(folder, "j.txt")
            with open(name, "w") as file:
                file.writelines(lines + ["1798000000.0 lamp pai[1]: something else, headers at 5 ms\n"])
            return list(rows([name]))
    one = read([line(base, "a step", 9000, 120, 700, 1800, 0)])[0]
    assert (one["what"], one["read"], one["known"], one["wrote"], one["head"], one["first"]) == ("a step", 9000, 0, 120, 700, 1800), one
    assert read([line(base, "a step", 9000, 120, 700, None)])[0]["first"] is None
    nameless = read(["1798000000.5 lamp pai[1]: pai-mind: an ask: told 1 bytes, functions 0, lines 2; tokens not told; headers at 7 ms, begun at 9 ms\n"])[0]
    assert (nameless["what"], nameless["read"], nameless["first"]) == ("no name", None, 9)

    assert read([line(base, "whether they have finished, afresh", 9, 1, 7, 9)])[0]["what"] == "whether they have finished, afresh"

    def day(head, rest, asked=0, thinks=0, n=200):
        """A thought each ten seconds; beside every second one a question, which costs it `asked` ms."""
        out = []
        for k in range(n):
            late = asked if k % 2 else 0
            out.append(line(base + k * 10_000, "a step", 9000 + k % 7, 100, head + k % 5, head + rest + late + k % 5))
            if k % 2:
                out.append(line(base + k * 10_000 - 1_500, SHARED[0], 900, 1 + thinks, 200, 260 + 10 * thinks))
        return tell(read(out))
    assert day(1500, 300) == {"a step": "the way", SHARED[0]: "neither is 0.6 s", "wait": False}
    said = day(300, 1500, asked=500, thinks=80)
    assert said == {"a step": "the service", SHARED[0]: "the service, and it thinks first", "wait": True}, said
    assert day(1800, 10)["a step"] == "not to be parted"
    assert day(300, 1500, asked=500, n=40)["wait"] is None
    try:
        tell([])
    except SystemExit:
        print("\ntest: green")
    else:
        raise AssertionError("it went on over nothing")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", default="23:59")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    since, until = (datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 for at in (args.since, args.to))
    until += 86_400_000 * (until < since)     # past midnight
    tell([one for one in rows(args.files) if since <= one["at"] <= until])


if __name__ == "__main__":
    main()
