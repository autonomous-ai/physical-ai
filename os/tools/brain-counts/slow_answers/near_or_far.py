#!/usr/bin/env python3
"""`pai-hear` leaves the relay's nearer server for speech to text at one failure, until the relay has been asked again, up to ten minutes later (`pai_ipc::near`). What does the longer way cost a line that was for the lamp? (#13392, 8261623049)

    python3 -B near_or_far.py RUN...        RUN: a folder with bus.jsonl(.gz) and, in it or in a folder of it, the journal as a file with "journal" in its name; no model
    python3 -B near_or_far.py --test

Far: a line that began behind "the relay's nearer server failed", until `relay/near` says it was read anew; where the run has no `relay/near`, for 60 s, as nobody knows then.
Near: no such failure in the ten minutes before it. Everything between is left out, and so is the line in which it failed.
Of each: from its last sound to the pause's words (`the reader`, as line_end.py has it), and to its last words.
Bars, set on 1 January before any run: worth a mend if at least 5 of 100 lines went the longer way AND the reader took 0.1 s longer there in the middle. Fewer than 20 far ones: NOT COUNTED.
Numbers, clocks and why it failed: no word anybody said, no address."""
import collections, glob, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import line_end, slow

FAILED = re.compile(r"pai-hear: the relay's nearer server failed \((.*)\): its own address")
KNOWN_MS, TEN_MS = 60_000, 600_000


def failures(texts, near):
    for text in texts:
        if found := FAILED.search(text):
            if (at := slow.when(text, near)) is not None:
                yield at, re.sub(r"\S*(//|\d+\.\d+\.\d+)\S*", "…", found[1])


def parted(rows, failed):
    """Each line that was the lamp's, with near, far or neither."""
    read, back = None, []
    for at, topic, body in rows:
        if topic == "relay/near" and body.get("read_us") != read:
            read = body.get("read_us")
            back.append(at)
    for one in line_end.ends(rows):
        since = one["at"] - one["whole"]
        before = max((at for at, _ in failed if at <= since), default=None)
        if before is None or since - before > TEN_MS and not back:
            way = "near"
        elif back:
            way = "near" if any(before < at <= since for at in back) else "far"
        else:
            way = "far" if since - before <= KNOWN_MS else None
        if any(since < at <= one["at"] for at, _ in failed):
            way = None
        yield way, one


def report(some, failed, out=print):
    out(f"left the nearer server {len(failed)} times: " + (", ".join(f"{why} {n}" for why, n in collections.Counter(why for _, why in failed).most_common()) or "never"))
    middle, s = slow.middle, lambda ms: f"{ms / 1000:.2f}"
    ways = {way: [one for its, one in some if its == way] for way in ("near", "far")}
    out(f"lines of the lamp's: near {len(ways['near'])}, far {len(ways['far'])}, left out {sum(way is None for way, _ in some)}\n\n| | the reader, middle, s | nine in ten | to its last words, middle | nine in ten |\n|---|---:|---:|---:|---:|")
    for way, its in ways.items():
        if its:
            reader, whole = [one["parts"]["the reader"] for one in its], [one["whole"] for one in its]
            out(f"| {way} | {s(middle(reader))} | {s(middle(reader, .9))} | {s(middle(whole))} | {s(middle(whole, .9))} |")
    far = len(ways["far"])
    if far < 20 or not ways["near"]:
        return out(f"\n{far} lines the longer way: NOT COUNTED")
    longer = middle([one["parts"]["the reader"] for one in ways["far"]]) - middle([one["parts"]["the reader"] for one in ways["near"]])
    share = 100 * far / (far + len(ways["near"]))
    out(f"\n**{'HELD, worth a mend' if share >= 5 and longer >= 100 else 'MISSED'}:** {share:.0f} of 100 lines went the longer way (5 wanted), the reader {s(longer)} s longer there (0.10 wanted)")


def main(runs):
    slow.WANTED = (*line_end.slow.WANTED, "relay/near")
    some, failed = [], []
    for run in runs:
        try:
            rows = sorted(slow.rows(run), key=lambda row: row[0])
        except (SystemExit, StopIteration):
            rows = []
        paths = [path for path in glob.glob(os.path.join(run, "**", "*journal*"), recursive=True) if os.path.isfile(path)]
        if not rows or not paths or not any(topic == "call/pause" for _, topic, _ in rows):
            print(f"{os.path.basename(run.rstrip('/'))}: no journal or no pause in it, left out")
            continue
        its = []
        for path in paths:
            with slow.opened(path) as file:
                its += failures(file, rows[0][0])
        its = sorted(set(its))
        failed += its
        some += parted(rows, its)
    report(some, failed)


def test():
    off, rows, texts = 1_798_430_000_000, [], ["1798430030.000000 lamp pai-hear[7]: pai-hear: the relay's nearer server failed (no last words in time): its own address is asked", "1798430031.0 lamp pai-mind[8]: pai-mind: the relay's nearer server failed (x): its own address is asked"]
    def line(name, begins, reader):
        at = lambda ms: off + begins + ms
        rows.extend([(at(200), "hearing/turn", {"line": name, "state": "pausing", "since_us": begins * 1_000}),
                     (at(200 + reader), "hearing/line", {"line": name, "final": False, "until_us": begins * 1_000, "words": "x"}),
                     (at(210 + reader), "call/pause", {"line": name, "until_us": begins * 1_000, "finished": "asked", "at_us": (begins + 210 + reader) * 1_000}),
                     (at(500 + reader), "call/pause", {"line": name, "until_us": begins * 1_000, "finished": "yes", "at_us": (begins + 500 + reader) * 1_000}),
                     (at(510 + reader), "hearing/turn", {"line": name, "state": "ended", "since_us": begins * 1_000}), (at(520 + reader), "hearing/line", {"line": name, "final": True, "words": "x"}),
                     (at(530 + reader), "call/verdict", {"line": name, "settled": True, "called": {"open": True}})])
    for name, begins, reader in (("a", 10_000, 300), ("broke", 29_500, 900), ("b", 50_000, 600), ("c", 150_000, 600), ("d", 900_000, 300)):
        line(name, begins, reader)
    failed = list(failures(texts, off))
    assert failed == [(off + 30_000, "no last words in time")], failed
    ways = lambda: {one["line"]: way for way, one in parted(sorted(rows, key=lambda row: row[0]), failed)}
    assert ways() == {"a": "near", "broke": None, "b": "far", "c": None, "d": "near"}, ways()
    rows += [(off, "relay/near", {"read_us": 1}), (off + 40_000, "relay/near", {"read_us": 1}), (off + 200_000, "relay/near", {"read_us": 2})]
    assert ways() == {"a": "near", "broke": None, "b": "far", "c": "far", "d": "near"}, ways()
    one = lambda reader: {"parts": {"the reader": reader}, "whole": 900 + reader}
    for some, wanted in (([("near", one(300))] * 80 + [("far", one(500))] * 20, "**HELD"), ([("near", one(300))] * 80 + [("far", one(350))] * 20, "**MISSED"), ([("near", one(300))] * 500 + [("far", one(900))] * 20, "**MISSED"), ([("far", one(500))] * 19, "19 lines")):
        told = []
        report(some, failed, told.append)
        assert told[-1].strip().startswith(wanted), told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        main(sys.argv[1:])
    else:
        sys.exit(__doc__)
