#!/usr/bin/env python3
"""How soon the world says what came: from a line, the lamp's words, a verdict or an act's end on its own topic to the first `world/state` that has it.

    python3 -B how_soon.py RUN...       a RUN is a record: a folder with a file for each topic (`world_state.jsonl`, also .gz or .xz), or one file with all
    python3 -B how_soon.py --test

Whoever thinks by the world alone begins on what came only once it stands there: a word that comes late has a thought begun without it and thrown away. Both
times are the messages' own, on the lamp's clock. It prints counts and milliseconds, nothing of what anybody said. Behind them stand the ends of acts that never came there, by their kind and why."""
import base64
import collections
import gzip
import json
import lzma
import os
import sys
import tempfile

OPENS = {".gz": gzip.open, ".xz": lzma.open}
# The topic, what of its message names the thing, and the entry's kind in `happened`.
# An act's end is told; that it waits or began is no end. The body's own small moves at rest, and the pieces of a larger act, which has an end of its own, the
# world leaves out on purpose (`Grown::outcome` in `pai-world`). Speech that was heard stands there with its words (`told_by_its_words`): that is the row "said".
ENDS = ("done", "failed", "stopped")
REST = {"move." + name for name in ("idle", "tilt_left", "tilt_right", "look_up", "dip", "settle")}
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
    whole = {body["id"] for _, _, body in lines(run, ["act/turns"]) if body.get("kind") == "act" and body.get("turn") in ("given", "follows")}

    def told(body):
        at_rest = not body.get("cause") and body.get("what") in REST and body.get("status") != "failed"
        by_its_words = body.get("kind") == "speech" and body.get("status") != "failed" and body.get("began", True)
        return body.get("status") in ENDS and body.get("cause") not in whole and not at_rest and not by_its_words

    came = {}
    for topic, at, body in lines(run, list(SOURCES)):
        name, kind = SOURCES[topic]
        over = {"heard": body.get("final"), "outcome": kind == "outcome" and told(body)}.get(kind, True)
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


def never_told(run):
    """The ends of acts that the world never told, by what they are and never by a word: the part, how it ended and why, the first word of its name, whether it came
    of something, and whether the world has it as another kind of entry."""
    turns = [body for _, _, body in lines(run, ["act/turns"])]
    asked = {body["id"]: body.get("kind") for body in turns}
    ends, refs, first, last = {}, collections.defaultdict(set), None, None
    for _, at, body in lines(run, ["act/progress"]):
        if body.get("status") in ENDS:
            ends.setdefault(body["id"], (at, body))
    for _, at, body in lines(run, ["world/state"]):
        first, last = min(at, first or at), max(at, last or at)
        for entry in (body.get("happened") or {}).get("entries") or ():
            refs[entry.get("ref")].add(entry.get("kind"))
    missing, when = collections.Counter(), collections.defaultdict(list)
    pieces = {one for one, kind in asked.items() if kind == "act"}
    for one, (at, body) in ends.items():
        cause, what = body.get("cause"), body.get("what") or ""
        at_rest = not cause and what in REST and body["status"] != "failed"
        by_its_words = body.get("kind") == "speech" and body["status"] != "failed" and body.get("began", True)
        if "outcome" in refs[one] or first is None or at < first or at > last - 1_000_000 or cause in pieces or at_rest or by_its_words:
            continue
        of = "of nothing" if not cause else f"of a {asked[cause]}" if cause in asked else "of something else"
        name = what.split(".")[0]
        name = name if name.replace("_", "").isalnum() and len(name) < 24 else "?"
        ended = body["status"] + ("" if body.get("began", True) else ", never began")
        key = (body.get("kind"), name, ended, body.get("why") or "-", of, "as " + "+".join(sorted(map(str, refs[one]))) if refs[one] else "nowhere")
        missing[key] += 1
        when[key].append((at - first) / 1e6)
    return len(turns), missing, when


def shown_missing(run):
    turns, missing, when = never_told(run)
    print(f"  ends the world never told: {sum(missing.values())} (`act/turns` in this record: {turns:,})")
    for key, n in missing.most_common(20):
        print(f"  {n:6,} · " + " · ".join(map(str, key)) + " · s from the world's first word: " + ", ".join(f"{one:.1f}" for one in when[key][:5]))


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
            row("act/progress", 1_250_000, {"id": "a-1", "status": "waits"}), row("act/turns", 1_300_000, {"id": "d-1", "kind": "act", "turn": "given"}),
            row("act/progress", 1_350_000, {"id": "p-1", "status": "done", "what": "move.nod", "kind": "move", "cause": "d-1"}),
            row("act/progress", 1_350_000, {"id": "r-1", "status": "done", "what": "move.idle"}),
            row("act/progress", 1_350_000, {"id": "s-1", "status": "done", "what": "say", "kind": "speech"}),
            row("act/progress", 1_400_000, {"id": "a-1", "status": "done"}), world(1_900_000, ("heard", "l-1"), ("outcome", "a-1")),
            world(9_000_000, ("heard", "l-1")), row("hearing/line", 8_500_000, {"line": "l-9", "final": True})]
    with tempfile.TemporaryDirectory() as folder:
        whole = os.path.join(folder, "rec.jsonl")
        with open(whole, "w") as out:
            out.write("\n".join(rows))
        got = waits(whole)
        for topic in ("world/state", "hearing/line", "act/progress", "act/turns"):
            with gzip.open(os.path.join(folder, topic.replace("/", "_") + ".jsonl.gz"), "wt") as out:
                out.write("\n".join(one for one in rows if f'"{topic}"' in one))
        os.remove(whole)
        assert waits(folder) == got, "a file for each topic says the same"
        turns, missing, _ = never_told(folder)
        assert (turns, sum(missing.values())) == (1, 0), missing
        with gzip.open(os.path.join(folder, "act_turns.jsonl.gz"), "wt") as out:
            out.write("")
        assert list(never_told(folder)[1]) == [("move", "move", "done", "-", "of something else", "nowhere")], never_told(folder)
        assert list(never_told(folder)[2].values()) == [[0.35]], never_told(folder)
    assert got["heard"] == ([30.0], [1]) and got["outcome"] == ([500.0], [0]), got
    print("how_soon: every test is as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        for one in sys.argv[1:]:
            shown(one, waits(one))
            shown_missing(one)
    else:
        sys.exit(__doc__)
