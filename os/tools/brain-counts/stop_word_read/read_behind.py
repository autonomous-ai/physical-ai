#!/usr/bin/env python3
"""Is a stop word written more often when the lamp's voice is taken out of its sound afterwards? `RELAY_ENV=FILE read_behind.py PIECES [--live]` · `read_behind.py --test`

PIECES has plan.json, a row for each piece, `file` and `kind` (`real`: a stop was played over its voice and pai-stop had it; `own`: its voice alone, with no stop word of its own in it), and for
each two sounds of the same 2.05 s, FILE.today.pcm as the readers get it now (`mic2/over_voice`) and FILE.behind.pcm, cleaned once the piece was over (`behind.py`). Each goes to both readers as
the lamp asks them (read.py); --live asks the better one by the stream. Counts alone are printed; what was written stays in PIECES/behind.jsonl.

A stop is known if either reader wrote it. Three ways: today's sound · the new one · both sounds sent, and either counts.
Bars, written before the first call: at least 12 of 100 more real ones than from today's sound, and at most one more of its own voice. If the new sound alone holds, that is the way, as it costs no
second request; else both, if they hold; else it is out."""
import collections, concurrent.futures as cf, json, pathlib, random, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import read

SOUNDS = ("today", "behind")
WAYS = {"today": ("today",), "behind": ("behind",), "both": SOUNDS}


def table(rows):
    of = collections.defaultdict(dict)
    for row in rows:
        if "error" not in row:
            of[row["file"], row["kind"]][row["reader"], row["way"]] = bool(read.WORD.search(row["words"]))
    planned = collections.Counter(kind for _, kind in {(row["file"], row["kind"]) for row in rows})
    out = {}
    print(f"| | pieces | reader | {' | '.join(WAYS)} |\n|---|---:|---|---:|---:|---:|")
    for kind in ("real", "own"):
        for reader in (*read.PATHS, "either"):
            by = tuple(read.PATHS) if reader == "either" else (reader,)
            hads = [had for (_, one), had in of.items() if one == kind and all((r, s) in had for r in by for s in SOUNDS)]
            out[kind, reader] = [len(hads), *(sum(any(had[r, s] for r in by for s in sounds) for had in hads) for sounds in WAYS.values())]
            print(f"| {kind} | {len(hads)} | {reader} | {' | '.join(map(str, out[kind, reader][1:]))} |")
    (real, *had), (own, *false) = out["real", "either"], out["own", "either"]
    # What wasn't read could be any: more than one in twenty of it, and nothing is decided.
    if real * 20 < planned["real"] * 19 or own * 20 < planned["own"] * 19 or not real or not own:
        print("NOT ALL READ")
        return None
    for name, more, its in (("behind", had[1] - had[0], false[1] - false[0]), ("both", had[2] - had[0], false[2] - false[0])):
        held = more * 100 >= 12 * real and its <= 1
        print(f"{name}: {more:+} of {real} real ones, bar {12 * real / 100:.1f}; {its:+} of {own} of its own, bar +1: {'HELD' if held else 'MISSED'}")
        if held:
            return name
    return ""


def main(folder, stream):
    folder = pathlib.Path(folder)
    if stream:
        read.whole = read.live
    plan = json.loads((folder / "plan.json").read_text())
    jobs = [(dict(file=one["file"], kind=one["kind"], reader=reader, way=way), (folder / f"{one['file']}.{way}.pcm").read_bytes())
            for one in plan for reader in read.PATHS for way in SOUNDS]
    random.Random(1).shuffle(jobs)
    with cf.ThreadPoolExecutor(2) as two:
        rows = list(two.map(read.read, jobs))
    (folder / "behind.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
    print(f"{len(rows)} readings, {sum('error' in row for row in rows)} without an answer: {dict(collections.Counter(row['error'] for row in rows if 'error' in row))}")
    table(rows)


def test():
    def rows(real, own, lost=0):
        """`real`, `own`: how many of 20 each of today, behind have; behind's are the last ones, so that both have more."""
        out = []
        for kind, (today, behind) in (("real", real), ("own", own)):
            for n in range(20):
                for reader in read.PATHS:
                    for way, has in (("today", n < today), ("behind", n >= 20 - behind)):
                        row = dict(file=f"{kind}{n}", kind=kind, reader=reader, way=way)
                        out.append(dict(row, error="late") if kind == "real" and n < lost else dict(row, words="Stop." if has and reader == "quick" else "Okay. So"))
        return out
    assert table(rows((10, 13), (0, 1))) == "behind"
    assert table(rows((10, 12), (0, 0))) == "both", "2 of 20 is under the bar, 10 more with both isn't"
    assert table(rows((10, 10), (0, 2))) == "", "two more of its own"
    assert table(rows((10, 13), (0, 1), lost=2)) is None
    print("OK")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1], "--live" in sys.argv) if len(sys.argv) > 1 else sys.exit(__doc__)
