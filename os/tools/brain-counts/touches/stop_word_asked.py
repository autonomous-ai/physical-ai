"""The model is asked what a sound like "stop" was, and the arm stands still until it answers. How long does that take?

    python3 -B -I stop_word_asked.py JOURNAL... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--times]
    python3 -B -I stop_word_asked.py --test

JOURNAL: what `journalctl` wrote of `pai-mind`, also packed; with seconds since 1970, an ISO time or "Dec 30 07:12:01" in front. No model is asked,
nothing is started. It prints counts, seconds and our own codes: no word anybody said is in these lines.

- **The whole question:** `a stop word was ... (asked, N ms)`, by what came of it: a stop, a "wait", none, or no answer.
- **The two halves,** from `c20e4af7c0` on, over the lamp's own words only: `what a stop word was: after N ms` (what did they want?) and `whether a stop
  word was its own: after N ms`. A half that nobody waited for says nothing. So: which of the two came last, and how often one was enough.
  Two questions at one time can't be told apart in the journal: halves that don't fit one question are counted and left out.

**Bar, set before any run (30 Dec 2026):** 9 of 10 answered within 1 s. The better reading takes 1.3 s in the middle, so slower than that and 9 of 10 holds
can't be over in 2 s, whatever else is mended. Fewer than 20 questions say nothing."""
import argparse, collections, datetime, gzip, re, statistics, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WAS = re.compile(r"pai-call: a stop word was (.+) \(asked, (\d+) ms\)")
HALF = re.compile(r"pai-call: a stop word: (what a stop word was|whether a stop word was its own): after (\d+) ms(, no answer)?")
UNIX, CLOCK = re.compile(r"^\[?(\d{10})(?:\.(\d+))?"), re.compile(r"(\d\d):(\d\d):(\d\d)")
SOON_MS, ENOUGH = 1000, 20
CAME = {"Asks(Stop)": "a stop", "Asks(Pause)": 'a "wait"', "NobodyKnows": "no answer"}


def clock(text):
    """Seconds of the day at the lamp, or None."""
    if unix := UNIX.match(text):
        at = datetime.datetime.fromtimestamp(int(unix[1]), ZONE)
        return at.hour * 3600 + at.minute * 60 + at.second
    if found := CLOCK.search(text[:40]):
        return int(found[1]) * 3600 + int(found[2]) * 60 + int(found[3])
    return None


def lines(names):
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as text:
            yield from text


def within(at, first, last):
    if first is None and last is None:
        return True
    if at is None:
        return False
    first, last = first or 0, 86_400 if last is None else last
    return first <= at <= last if first <= last else at >= first or at <= last


def read(texts, first=None, last=None):
    """Each question: when, what came of it, ms, and its halves {which: ms}. And how many halves fitted none."""
    asked, halves, loose = [], {}, 0
    for text in texts:
        if "a stop word" not in text or not within(at := clock(text), first, last):
            continue
        if half := HALF.search(text):
            which = "want" if half[1].startswith("what") else "own"
            loose += which in halves
            halves[which] = int(half[2])
        elif was := WAS.search(text):
            ms = int(was[2])
            fit = {k: v for k, v in halves.items() if v <= ms + 5}
            if fit and max(fit.values()) < ms - 50:
                fit = {}
            loose += len(halves) - len(fit)
            asked.append((at, CAME.get(was[1], "none"), ms, fit))
            halves = {}
    return asked, loose + len(halves)


def row(name, some):
    by = sorted(some)
    return f"| {name} | {len(by)} | {statistics.median(by) / 1000:.2f} s | {by[int(0.9 * (len(by) - 1))] / 1000:.2f} s | {by[-1] / 1000:.1f} s | {sum(ms > SOON_MS for ms in by)} | {sum(ms > 2000 for ms in by)} |"


def show(asked, loose, times=False):
    if not asked:
        print("no question about a stop word in it")
        return None
    print("| what came of it | asked | in the middle | nine in ten | the longest | over 1 s | over 2 s |\n|---|---:|---:|---:|---:|---:|---:|")
    print(row("all", [ms for _, _, ms, _ in asked]))
    for came, _ in collections.Counter(came for _, came, _, _ in asked).most_common():
        print(row(came, [ms for _, is_, ms, _ in asked if is_ == came]))
    both, one = [h for *_, h in asked if len(h) == 2], [h for *_, h in asked if len(h) == 1]
    if both or one:
        print(f"\nthe halves: both waited for {len(both)}, one was enough {len(one)}, not told {len(asked) - len(both) - len(one)}, halves that fit no question {loose}")
        print("\n| half | answers | in the middle | nine in ten | the longest | over 1 s | over 2 s |\n|---|---:|---:|---:|---:|---:|---:|")
        for which, name in (("want", "what did they want?"), ("own", "is it all my own voice?")):
            if some := [h[which] for *_, h in asked if which in h]:
                print(row(name, some))
        if both:
            print(f"\nof {len(both)} with both, the last one was: what they wanted {sum(h['want'] >= h['own'] for h in both)}, its own voice {sum(h['want'] < h['own'] for h in both)}")
    if times:
        print("\n| slowest | s | what came of it |\n|---|---:|---|")
        for at, came, ms, _ in sorted(asked, key=lambda one: -one[2])[:20]:
            print(f"| {'?' if at is None else f'{at // 3600:02}:{at // 60 % 60:02}:{at % 60:02}'} | {ms / 1000:.1f} | {came} |")
    soon = sum(ms <= SOON_MS for _, _, ms, _ in asked)
    if len(asked) < ENOUGH:
        print(f"\n{len(asked)} asked: too few for a verdict")
        return None
    held = soon >= 0.9 * len(asked)
    print(f"\nbar, 9 of 10 answered within 1 s: {'held' if held else 'MISSED'}, {soon} of {len(asked)}")
    return held


def test():
    half = lambda which, ms, no="": f"pai-call: a stop word: {'what a stop word was' if which == 'want' else 'whether a stop word was its own'}: after {ms} ms{no}"  # noqa: E731
    was = lambda what, ms: f"pai-call: a stop word was {what} (asked, {ms} ms)"  # noqa: E731
    front = "Dec 30 07:12:{:02} lamp pai-mind[7]: "
    texts = [front.format(1) + was("NotForIt", 700), front.format(2) + "pai-call: line l-1 settled: called by Name", front.format(3) + half("want", 400), front.format(4) + was("NotForIt", 401),
             front.format(5) + half("own", 300), front.format(6) + half("want", 2500), front.format(7) + was("Asks(Stop)", 2501), front.format(8) + half("own", 9000), front.format(9) + was("NobodyKnows", 1200),
             front.format(10) + was("Asks(Pause)", 12_800)]
    asked, loose = read(texts)
    assert [(came, ms, sorted(h)) for _, came, ms, h in asked] == [("none", 700, []), ("none", 401, ["want"]), ("a stop", 2501, ["own", "want"]), ("no answer", 1200, []), ('a "wait"', 12_800, [])], asked
    assert loose == 1 and show(asked, loose, True) is None
    assert show([(0, "none", 900, {})] * 18 + [(0, "none", 5000, {})] * 2, 0) is True and show([(0, "none", 900, {})] * 17 + [(0, "none", 5000, {})] * 3, 0) is False
    assert show([], 0) is None
    assert clock("1798589521.250 lamp pai-mind") == clock("2026-12-30T07:12:01+0700 lamp") == clock(front.format(1)) == 7 * 3600 + 12 * 60 + 1
    assert len(read(texts, 7 * 3600 + 12 * 60 + 5, 7 * 3600 + 12 * 60 + 8)[0]) == 1
    assert len(read(texts, 23 * 3600, 8 * 3600)[0]) == 5, "over midnight"
    print("ok")


def seconds(text):
    part = [int(p) for p in text.split(":")] + [0, 0]
    return part[0] * 3600 + part[1] * 60 + part[2]


if __name__ == "__main__":
    ask = argparse.ArgumentParser()
    ask.add_argument("files", nargs="*")
    ask.add_argument("--from", dest="first", type=seconds)
    ask.add_argument("--to", dest="last", type=seconds)
    ask.add_argument("--times", action="store_true")
    ask.add_argument("--test", action="store_true")
    said = ask.parse_args()
    if said.test:
        sys.exit(test())
    show(*read(lines(said.files), said.first, said.last), said.times)
