#!/usr/bin/env python3
"""How soon the world says what came: from a line, the lamp's words, a verdict or an act's end on its own topic to the first `world/state` that has it.

    python3 -B how_soon.py RUN...       a RUN is a record: a folder with a file for each topic (`world_state.jsonl`, also .gz or .xz), or one file with all
    python3 -B how_soon.py --test

Whoever thinks by the world alone begins on what came only once it stands there: a word that comes late has a thought begun without it and thrown away. Both
times are the messages' own, on the lamp's clock. It prints counts and milliseconds, nothing of what anybody said."""
import base64
import gzip
import json
import lzma
import os
import sys
import tempfile

OPENS = {".gz": gzip.open, ".xz": lzma.open}
# The topic, what of its message names the thing, and the entry's kind in `happened`.
SOURCES = {"hearing/line": ("line", "heard"), "voice/line": ("ask", "said"), "act/progress": ("id", "outcome")}


def lines(run, topics):
    """Each message of `topics`, (topic, when it was said in us, its body), in no order between two files."""
    if os.path.isfile(run):
        paths = [run]
    else:
        paths = [os.path.join(run, t.replace("/", "_") + ".jsonl" + end) for t in topics for end in ("", ".gz", ".xz")]
    for path in paths:
        if not os.path.exists(path):
            continue
        with OPENS.get(os.path.splitext(path)[1], open)(path, "rt") as rows:
            try:
                for row in rows:
                    if not any(f'"{topic}"' in row[:600] for topic in topics) or '"payload_b64"' not in row:
                        continue
                    row = json.loads(row)
                    if row["header"]["topic"] in topics:
                        yield row["header"]["topic"], row["header"]["at_us"], json.loads(base64.b64decode(row["payload_b64"]))
            except EOFError:  # a record that is still being written, or was cut off
                pass


def waits(run):
    """By kind, how many ms each thing took to stand in the world, and how many never did."""
    came = {}
    for topic, at, body in lines(run, list(SOURCES)):
        name, kind = SOURCES[topic]
        over = {"heard": body.get("final"), "outcome": body.get("status") not in (None, "started")}.get(kind, True)
        if body.get(name) and over:
            came.setdefault((kind, body[name]), at)
    there, first, last = {}, None, None
    for _, at, body in lines(run, ["world/state"]):
        first, last = min(at, first or at), max(at, last or at)
        for entry in (body.get("happened") or {}).get("entries") or ():
            key = (entry.get("kind"), entry.get("ref"))
            if key in came and at >= came[key]:
                there[key] = min(at, there.get(key, at))
    got = {kind: ([], [0]) for _, kind in SOURCES.values()}
    for key, at in came.items():
        # What came before the world's first word here or in its last second says nothing.
        if first is None or at < first or at > last - 1_000_000:
            continue
        if key in there:
            got[key[0]][0].append((there[key] - at) / 1000)
        else:
            got[key[0]][1][0] += 1
    return got


def shown(run, got):
    print(os.path.basename(os.path.normpath(run)))
    for kind, (ms, (never,)) in got.items():
        ms.sort()
        if ms:
            at = lambda share: ms[min(len(ms) - 1, int(len(ms) * share))]
            print(f"  {kind:8} {len(ms):6,} · middle {at(.5):6.0f} ms · nine in ten {at(.9):6.0f} · 99 in 100 {at(.99):6.0f} · most {ms[-1]:6.0f} · over 100 ms {sum(one > 100 for one in ms)} · never there {never}")
        elif never:
            print(f"  {kind:8} never there {never}")


def test():
    def row(topic, at, body):
        return json.dumps({"n": 1, "recv_us": at, "header": {"topic": topic, "at_us": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})

    def world(at, *refs):
        return row("world/state", at, {"happened": {"entries": [{"kind": kind, "ref": ref} for kind, ref in refs]}})

    rows = [world(1_000_000), row("hearing/line", 1_100_000, {"line": "l-1", "final": False}), row("hearing/line", 1_200_000, {"line": "l-1", "final": True}),
            world(1_230_000, ("heard", "l-1")), row("hearing/line", 1_300_000, {"line": "l-2", "final": True}), row("act/progress", 1_300_000, {"id": "a-1", "status": "started"}),
            row("act/progress", 1_400_000, {"id": "a-1", "status": "done"}), world(1_900_000, ("heard", "l-1"), ("outcome", "a-1")),
            world(9_000_000, ("heard", "l-1")), row("hearing/line", 8_500_000, {"line": "l-9", "final": True})]
    with tempfile.TemporaryDirectory() as folder:
        whole = os.path.join(folder, "rec.jsonl")
        with open(whole, "w") as out:
            out.write("\n".join(rows))
        got = waits(whole)
        for topic in ("world/state", "hearing/line", "act/progress"):
            with gzip.open(os.path.join(folder, topic.replace("/", "_") + ".jsonl.gz"), "wt") as out:
                out.write("\n".join(one for one in rows if f'"{topic}"' in one))
        os.remove(whole)
        assert waits(folder) == got, "a file for each topic says the same"
    assert got["heard"] == ([30.0], [1]) and got["outcome"] == ([500.0], [0]), got
    print("how_soon: every test is as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        for one in sys.argv[1:]:
            shown(one, waits(one))
    else:
        sys.exit(__doc__)
