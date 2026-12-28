#!/usr/bin/env python3
"""Two ears of pai-stop on the same recordings: what is left of their hits once the readers have read them? `RELAY_ENV=FILE after_reading.py HITS.json RECORDINGS`

A hit ends nobody's talk: it holds the lamp's gestures, and the sound around it is read. Only a "stop" or "wait" that a reader writes ends the talk at once. So an ear that hits its
own voice more often costs held gestures, and a story broken off only where the word is read too.

HITS.json: {"played": stops played, "minutes": of its own voice alone, "hits": [{"ear": "today" | "taught", "kind": "real" | "own", "run": folder in RECORDINGS, "at_us": the
stamp of the block of mic2/over_voice in which it was heard}]}. Each hit's sound is cut as `pai-hear` cuts it, 2.03 s before it to 0.02 s behind it, and goes to both readers (read.py).
Own ones only where nobody was in the room (pieces.py, `nobody`); what is left out is said. LIVE=1 asks the better reader by the stream, where the whole request isn't let through.
No word is printed or kept.

Bars, written before the first call: after reading, the taught ear has at least 10 stops more of those played than today's, and at most 1 more of its own voice."""
import collections, concurrent.futures as cf, json, os, pathlib, random, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import read

BEFORE_US, BEHIND_US, BLOCK = 2_030_000, 20_000, 640
EARS = ("today", "taught")


def cut(folder, times):
    """The sound around each of `times`, and when that was by the clock; none where the recording hasn't all of it."""
    import base64, re
    import pieces
    stamp, got, at = re.compile(r'"at_us":\s*(\d+)'), [{} for _ in times], {}
    for line in pieces.op(f"{folder}/mic2_over_voice.jsonl"):
        there = stamp.search(line, 0, 900)
        if not there:
            continue
        us = int(there[1])
        for n, hit in enumerate(times):
            if hit - BEFORE_US < us <= hit + BEHIND_US:
                one = json.loads(line)
                raw = base64.b64decode(one["payload_b64"])
                got[n][us] = raw[raw.index(b"}\n") + 2:]
                if us <= hit:
                    at[n] = one["header"]["at_unix_ms"]
    least = BLOCK * (BEFORE_US + BEHIND_US) // 20_000 * 97 // 100
    sounds = [b"".join(one[us] for us in sorted(one)) for one in got]
    return [(at[n], sound) if len(sound) >= least else None for n, sound in enumerate(sounds)]


def table(told, hits):
    """`hits`: each with `ear`, `kind` and `words` of each reader, or an `error`."""
    out, minutes = {}, told["minutes"]
    print("| ear | stops played | hit | and read | its own voice, min | hit | and read | an hour |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for ear in EARS:
        of = {kind: [one for one in hits if one["ear"] == ear and one["kind"] == kind] for kind in ("real", "own")}
        read_too = {kind: sum(any(read.WORD.search(words) for words in one["words"]) for one in had if "error" not in one) for kind, had in of.items()}
        out[ear] = read_too
        print(f"| {ear} | {told['played']} | {len(of['real'])} | {read_too['real']} | {minutes} | {len(of['own'])} | {read_too['own']} | {read_too['own'] / minutes * 60:.1f} |")
    missing = [one for one in hits if "error" in one]
    more = {kind: out["taught"][kind] - out["today"][kind] for kind in ("real", "own")}
    # A hit that wasn't read could be any: it decides nothing by being left out.
    held = more["real"] >= 10 and more["own"] <= 1 and not missing
    print(f"\nnot read or left out: {dict(collections.Counter((one['ear'], one['kind'], one['error']) for one in missing))}")
    print(f"The taught ear, after reading: {more['real']:+} stops, bar +10; {more['own']:+} of its own voice, bar +1. It came to: "
          + ("HELD" if held else "NOT ALL READ" if missing else "MISSED"))
    return held


def main(path, recordings):
    import pieces
    told = json.loads(pathlib.Path(path).read_text())
    if os.environ.get("LIVE"):
        read.PATHS["better"] = "/api/v1/ai/v1/ws/audio/transcriptions"
        read.whole = read.live
    hits, jobs = [dict(one) for one in told["hits"]], []
    for run in sorted({one["run"] for one in hits}):
        these = [n for n, one in enumerate(hits) if one["run"] == run]
        alone = pieces.nobody(os.path.join(recordings, run))
        for n, got in zip(these, cut(os.path.join(recordings, run), [hits[n]["at_us"] for n in these])):
            if got is None:
                hits[n]["error"] = "no sound"
            elif hits[n]["kind"] == "own" and not alone(got[0]):
                hits[n]["error"] = "somebody may have been there"
            else:
                hits[n]["words"] = []
                jobs += [(dict(hit=n, reader=reader), got[1]) for reader in read.PATHS]
    random.Random(29).shuffle(jobs)
    with cf.ThreadPoolExecutor(2) as pool:
        for row in pool.map(read.read, jobs):
            one = hits[row["hit"]]
            if "error" in row:
                one["error"] = row["error"]
            else:
                one["words"].append(row["words"])
    table(told, hits)


if __name__ == "__main__":
    main(*sys.argv[1:])
