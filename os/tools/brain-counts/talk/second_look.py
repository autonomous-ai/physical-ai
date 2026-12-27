"""Offline cross-check for judges58.py, on 7-t through 7-u7. No model or network.

python3 -B second_look.py --journal LOG... --runs RUN...
One journalctl -o json file per pai-mind process. One bus.jsonl[.gz] directory
per recording. Output is journal number, clear pair number, old/new label,
candidate system question and user-message byte delta, then changes seen
on the bus. No words, identities or filenames. 34 extra bytes fit the
one-digit wait alone but cannot prove equality. A '?' means at least one
possible early reading or neighbouring snapshot disagrees. These observations
cannot establish what the judge actually read. voice/saying and name detector
timing are not reconstructed. The last verdict only says what was known by then.
"""

import argparse
import json
import re
from collections import defaultdict
from pathlib import Path

from judges58 import END, LABEL, OTHERS, rows

# Serialized system message lengths in mind/model.rs::sized, 7-t through 7-u7.
# QUESTION and YOURS_FIRST respectively, each with and without OR_NOBODY.
QUESTIONS = {910: "stream", 996: "stream+noise", 1187: "talk", 1273: "talk+noise"}
SIZE = re.compile(r"pai-mind: an ask: told (\d+) bytes, functions 0, lines (\d+);")
COST = re.compile(r", (\d+) ms\)")


def messages(lines):
    for raw in lines:
        if raw.lstrip().startswith("{"):
            try:
                item = json.loads(raw)
                stamp = int(item.get("__MONOTONIC_TIMESTAMP") or 0)
                raw = item.get("MESSAGE")
            except (TypeError, ValueError, AttributeError):
                continue
        else:
            stamp = 0
        if isinstance(raw, str):
            yield stamp, raw


def pairs(lines):
    first, settled = defaultdict(list), set()
    found, asks, labels = [], {}, {}
    for n, (stamp, msg) in enumerate(messages(lines)):
        if m := SIZE.search(msg):
            size, body = map(int, m.groups())
            if size in QUESTIONS:
                asks[n] = (stamp, QUESTIONS[size], body)
        elif m := END.search(msg):
            settled.add(m[1])
        elif m := LABEL.search(msg):
            line, to, kind = m.groups()
            duration = COST.search(msg[m.end() - 1 :])
            labels[n] = stamp, int(duration[1]) if duration else 0
            if kind == "asked":
                first[line].append((n, to))
            elif (
                line not in settled
                and len(first[line]) == 1
                and first[line][0][1] in OTHERS
            ):
                k, old = first[line][0]
                found.append((line, k, old, n, to))

    # No ID on an ask size. These are *candidates*, never an exact join.
    # Keep both directions unique, even among the verdicts excluded above.
    near, owners = defaultdict(list), defaultdict(list)
    for i, (stamp, elapsed) in labels.items():
        for k, (at, _, _) in asks.items():
            if at and stamp:
                nearby = stamp - elapsed * 1000 - 10000 <= at <= stamp + 10000
            else:
                nearby = abs(i - k) <= 2
            if nearby:
                near[i].append(k)
                owners[k].append(i)

    def candidate(i):
        if len(near[i]) == 1 and len(owners[near[i][0]]) == 1:
            return asks[near[i][0]][1:]

    for line, i, old, j, new in found:
        yield line, old, new, candidate(i), candidate(j), labels[i], labels[j]


def compare(a, b):
    if not a or not b:
        return "unmatched"
    # The serialized newline is two bytes. A two-digit wait adds one more.
    diff = b[1] - a[1]
    return f"{a[0]}->{b[0]} delta={diff}"


def track(w, entries, face, voice):
    if face is None and voice is not None:
        face = next(
            (
                h["face"]
                for e in reversed(entries)
                if (h := e.get("heard"))
                and h.get("face")
                and (h.get("sound") or {}).get("voice") == voice
            ),
            None,
        )
    if face is None:
        return ("voice", voice) if voice is not None else None
    return next(
        (
            p["track"]
            for p in w.get("people", [])
            if face == p["track"] or face in p.get("ids", [])
        ),
        face,
    )


def signature(w, line, end):
    signals = w.get("signals") or {}
    entries = (w.get("happened") or {}).get("entries", [])
    included = [e for e in entries if e["at_us"] <= end]
    key = line["line"]
    seen = next(
        (
            e["heard"]
            for e in reversed(entries)
            if e.get("ref") == key and e.get("heard") is not None
        ),
        None,
    )
    if seen is None:
        seen = signals.get("line") or {}
        if seen.get("line") != key:
            seen = {}
    face = line.get("face") or seen.get("face")
    who = track(w, entries, face, (line.get("sound") or {}).get("voice"))
    turned = None
    if face:
        for e in reversed(included):
            if e.get("ref") == who and e.get("kind") in ("facing", "facing_away"):
                recent = e["since_us"] >= line["start_us"] - 1000000
                if e["kind"] == "facing":
                    turned = "began" if recent else "already"
                elif not recent:
                    turned = "away"
                break
        else:
            turned = next(
                (
                    "already" if p.get("facing") else "away"
                    for p in w.get("people", [])
                    if p["track"] == who
                ),
                None,
            )
    view = None
    if w.get("signals") is not None and not signals.get("camera"):
        view = "shut"
    elif signals.get("faces") is not None:
        view = len(signals["faces"]["faces"])
    voices = {}

    def voice(v):
        if v is None:
            return "somebody"
        return voices.setdefault(v, len(voices))

    before = []
    for e in included:
        h = e.get("heard")
        said = e.get("said")
        if h and e.get("ref") != key and h.get("words") is not None:
            v = track(w, entries, h.get("face"), (h.get("sound") or {}).get("voice"))
            before.append((e["n"], h["words"], voice(v), (end - e["at_us"]) // 1000000))
        elif said:
            before.append(
                (e["n"], said.get("text"), "lamp", (end - e["at_us"]) // 1000000)
            )
    return {"view": view, "turned": turned, "who": voice(who), "before": before}


def changes(a, b):
    changes = [name for name in ("view", "turned", "who") if a[name] != b[name]]
    left, right = (
        {n: (text, who, age) for n, text, who, age in x["before"]} for x in (a, b)
    )
    if left.keys() - right.keys():
        changes.append("history-lost")
    for person in ("lamp", "other"):
        if any(
            (right[n][1] == "lamp") == (person == "lamp")
            for n in right.keys() - left.keys()
        ):
            changes.append("history-new-" + person)
    for i, key in enumerate(("history-revised", "history-speaker", "age")):
        if any(left[n][i] != right[n][i] for n in left.keys() & right.keys()):
            changes.append(key)
    return changes


def evidence(lines, worlds, final_end, first_at, second_at):
    # The journal has completion and elapsed time, not when the snapshot was read.
    # Compare the sampled neighbours too. Never label an unstable field as known.
    def snapshots(at):
        prev = [w for w in worlds if w["at_ms"] * 1000 <= at]
        after = [w for w in worlds if w["at_ms"] * 1000 > at]
        if not prev or not after:
            return []
        if (
            at - prev[-1]["at_ms"] * 1000 > 500000
            or after[0]["at_ms"] * 1000 - at > 500000
        ):
            return []
        return [prev[-1], after[0]]

    earlier, later = snapshots(first_at), snapshots(second_at)
    if not earlier or not later:
        return "missing-world-bracket"
    if not all(w.get("signals") and w.get("happened") for w in earlier + later):
        return "world-fields-absent"
    final = lines[-1]
    possibilities = []

    def noise(x):
        score = x.get("person_sure")
        return score if score is not None and score < 50 else None

    for src in lines:
        for a in earlier:
            one = signature(a, src, first_at)
            for b in later:
                two = signature(b, final, final_end)
                changes_here = set(changes(one, two))
                if src["words"] != final["words"]:
                    changes_here.add("wording")

                if noise(src) != noise(final):
                    changes_here.add("noise")
                possibilities.append(changes_here)
    certain = set.intersection(*possibilities)
    maybe = set.union(*possibilities) - certain
    return (
        ",".join(sorted(certain) + [x + "?" for x in sorted(maybe)])
        or "no-sampled-change"
    )


def samples(path, wanted):
    """Per recording. Keep room snapshots only around the two estimated asks."""
    if path.is_dir():
        path = path / "bus.jsonl"
        if not path.exists():
            path = path.with_suffix(".jsonl.gz")
    lines = defaultdict(list)
    world = []
    verdicts = {}
    windows = sorted(
        t for first, second in wanted.values() for t in (first, second) if t
    )
    tags = ('"hearing/line"', '"world/state"', '"call/verdict"')
    for raw in rows(path):
        if not any(t in raw for t in tags):
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            continue
        if not isinstance(row, dict):
            continue
        b = row.get("b")
        if not isinstance(b, dict):
            continue
        if row.get("t") == "world/state" and isinstance(b.get("at_ms"), int):
            at = b["at_ms"] * 1000
            if any(abs(at - t) <= 500000 for t in windows):
                world.append(b)
        elif (
            row.get("t") in ("hearing/line", "call/verdict") and b.get("line") in wanted
        ):
            key = b["line"]
            if (
                row.get("t") == "hearing/line"
                and b.get("words")
                and not b.get("since_name")
            ):
                if not lines[key] or not lines[key][-1].get("final"):
                    lines[key].append(b)
            elif row.get("t") == "call/verdict" and b.get("settled"):
                verdicts[key] = b
    world.sort(key=lambda w: w["at_ms"])
    for key, group in lines.items():
        one, two = wanted[key]
        final = group[-1]
        dur = (final.get("sound") or {}).get("for_ms")
        if not final.get("final") or dur is None or not final.get("start_us"):
            yield key, "missing-end"
            continue
        end = final["start_us"] + 1000 * dur
        v = verdicts.get(key, {})
        flags = []
        if not v:
            flags.append("no-settlement")
        if v.get("score") is not None:
            flags.append("name-by-end")
        if v.get("stop_sound"):
            flags.append("stop-by-end")
        if not one or not two:
            delta = "no-journal-clock"
        elif (
            one < final["start_us"]
            or two < end + 3300000
            or two <= one
            or (v and abs(v["at_us"] - two) > 60_000_000)
        ):
            delta = "clock-mismatch"
        else:
            try:
                delta = evidence(group, world, end, one, two)
            except (KeyError, TypeError, ValueError, AttributeError):
                delta = "world-shape"
        yield key, ",".join([delta] + flags)


def start(pair):
    stamp, ms = pair
    return stamp - ms * 1000 if stamp and ms else None


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--journal", nargs="+", type=Path, required=True)
    p.add_argument("--runs", nargs="*", type=Path, default=[])
    args = p.parse_args()
    cases = []
    for k, path in enumerate(args.journal, 1):
        for i, (key, old, new, a, b, x, y) in enumerate(pairs(rows(path)), 1):
            if old != new:
                cases.append((key, k, i, old, new, compare(a, b), start(x), start(y)))
    wanted = {r[0]: r[-2:] for r in cases}
    found = defaultdict(list)
    for run in args.runs:
        for key, out in samples(run, wanted):
            found[key].append(out)
    print("Changed", len(cases), "runs", len(args.runs))
    for key, k, i, old, new, sizes, _, _ in cases:
        results = found[key]
        status = (
            results[0]
            if len(results) == 1
            else ("multiple-runs" if results else "missing-bus")
        )
        if sum(r[0] == key for r in cases) > 1:
            status = "multiple-journals"
        print(k, i, old, new if new in OTHERS | {"Lamp"} else "other", sizes, status)


if __name__ == "__main__":
    main()
