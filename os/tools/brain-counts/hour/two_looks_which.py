#!/usr/bin/env python3
"""Which older picture, now that it is small: the one its words are of, or simply the one of the step before? (after two_looks.py of 19:00)

There the two were alike in `put`, 2 of 2 each at the first picture of it, and by the bar written before that run the simpler one wins. But they
were asked with the older picture large; and small said once "and the red box" of the second picture without it.
The PROGRAM is the one of 87d4262d39 (run 52103413249), which has both switches; not the one of two_looks_more.py.

  put    10 steps, one every 4 s: four of the desk, the box's edge, half of it, four with the box       six times each way
  gone   11 steps: five with the box, six without (the last one is never seen: five)                                                six times each way
  moved  11 steps: the box stands there, and from the sixth on nearer to the edge (asked by Moves)          three times each way
  words   the small older picture is the one its last words were first said of
  before  the small older picture is always the one of the step before
Written before any run. A row's `seeing` is of the picture of the step before the row (`seen_at_us`), and is counted by that picture:
  put    named by the first picture with the whole box: 6 of 6 is what is wanted
  gone   the box said to be there of a picture without it: 0 of 30 is wanted, 1 is borne
  moved  no bar: that it moved is read by eye, and says nothing about which way is built
  `before` is built if it is no worse than `words` in both (at most one less in `put`, at most one more in `gone`): it is simpler, and nobody's
  picture is kept longer than a step. Else `words` stays. If both miss, the older picture goes back to large for the step before alone.

  two_looks_which.py dry | HOUR_BIN=FILE two_looks_which.py [OUT]      318 calls, one at a time, nine minutes or so"""
import json, os, pathlib, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import sixty
import pictures_drawn

SHOWS = {"put": ["desk"] * 4 + ["edge", "half"] + ["box"] * 4, "gone": ["box"] * 5 + ["desk"] * 6, "moved": ["box"] * 5 + ["down"] * 6}
SMALL = {"HOUR_SMALL_BEFORE": "1"}
WAYS = {"words": SMALL, "before": {**SMALL, "HOUR_STEP_BEFORE": "1"}}
BEGAN = 100_000_000_000


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="which-")))
    shown = pictures_drawn.made(folder)
    for kind, shows in SHOWS.items():
        steps = [{"at_s": 4 * n, "here": True, "picture": show} for n, show in enumerate(shows)]
        (folder / f"{kind}.json").write_text(json.dumps({"pictures": shown, "steps": steps}))
    if argv == ["dry"]:
        print(folder, len(WAYS) * sum((3 if kind == "moved" else 6) * len(shows) for kind, shows in SHOWS.items()), "steps")
        return
    everything, tally = [], {}
    for go in range(6):
        for kind, shows in SHOWS.items():
            if kind == "moved" and go > 2:
                continue
            for way in list(WAYS)[:: 1 if go % 2 else -1]:
                out = folder / f"{kind}-{way}-{go}.jsonl"
                ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / "opening.txt"), "--story", str(folder / f"{kind}.json"), "--out", str(out)],
                                       env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ, **WAYS[way]}, stderr=subprocess.PIPE, text=True)
                rows = [json.loads(line) for line in out.read_text().splitlines()]
                everything.append({"story": kind, "way": way, "rows": rows, "journal": ended.stderr})
                saw = []
                for row in rows:
                    if row.get("step") and row["step"].get("seen_at_us"):
                        at = (row["step"]["seen_at_us"] - BEGAN) // 4_000_000
                        saw.append((at, shows[at], row["step"]["answers"].get("seeing") or "", [a["kind"] + ": " + a["what"][:60] for a in row["step"]["actions"]]))
                named = [at for at, _, said, _ in saw if sixty.BOX.search(said)]
                if kind == "put":
                    good = any(at <= shows.index("box") for at in named)
                    tally.setdefault((kind, way), []).append(int(good))
                else:
                    tally.setdefault((kind, way), []).append(sum(shows[at] == "desk" for at in named))
                print(f"## {go + 1} {kind}, {way}: named of the pictures {named}", flush=True)
                for at, show, said, does in saw:
                    print(f"   {at:2} {show:5} {said[:120]} {does or ''}")
                if ended.returncode:
                    print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
                    sys.exit(1)
    print("\n| | the box named by its first whole picture, of 6 | said to be there of a picture without it, of 30 |\n|---|---:|---:|")
    for way in WAYS:
        print(f"| {way} | {sum(tally['put', way])} | {sum(tally['gone', way])} |")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
