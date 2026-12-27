"""Compare line-linked evidence when saved pai-mind journals have no clock.

python3 -B bus_only.py --journal LOG... --runs RUN...
Only the changed pairs selected by second_look. No content or IDs reported.
Use the last world at arrival of the first words, and every snapshot through
settlement. 'span' is variation anywhere in those samples, not proof that a
different fact reached the model. 'near' uses both surrounding snapshots at
call/pause.to_others and call/verdict.settled minus logged model durations.
"""

import argparse
import json
from collections import defaultdict
from pathlib import Path

from judges58 import rows
from second_look import changes, evidence, pairs, signature


def compare(group, worlds, pause, v, times, played):
    final = group[-1]
    duration = (final.get("sound") or {}).get("for_ms")
    if not final.get("final") or duration is None or not final.get("start_us"):
        return "no-speech-end"
    if not v:
        return "no-settlement"
    start = final["start_us"]
    end = start + duration * 1000
    out = []
    if any(lo < end and hi > start for lo, hi in played):
        out.append("play-overlap")
    if v.get("score") is not None:
        score = round(100 * v["score"])

        def present(w):
            n = (w.get("signals") or {}).get("name") or {}
            return (
                start - 1500000 <= n.get("began_us", -2000000) <= end
                and n.get("sure_percent") == score
            )

        early = worlds and present(worlds[0])
        out.append(
            "name-by-first"
            if early
            else "name-later-sample"
            if any(map(present, worlds))
            else "name-only-at-verdict"
        )
    if len(worlds) < 2 or any(
        not w.get("signals") or not w.get("happened") for w in worlds
    ):
        return " ".join(out + ["no-world-span"])
    fields = set()
    if any(g["words"] != final["words"] for g in group):
        fields.add("wording")
    if (
        len(
            {
                s if s is not None and s < 50 else None
                for s in (g.get("person_sure") for g in group)
            }
        )
        > 1
    ):
        fields.add("noise-note")
    # First question timestamps history by the clock when asked, second by
    # speech end. Also compare all world updates at a fixed speech cutoff.
    target = signature(worlds[-1], final, end)
    for w in worlds:
        for line in group:
            fields.update(changes(signature(w, line, end), target))
    out.append("span=" + (",".join(sorted(fields)) or "stable"))
    a, b = times
    two = v["at_us"] - 1000 * b
    if b and two >= end + 3300000:
        out.append("wait~" + str((two - end) // 1000) + "ms")
    if pause and a and b:
        one = pause - 1000 * a
        if start <= one < two and two >= end + 3300000:
            out.append("near=" + evidence(group, worlds, end, one, two))
    return " ".join(out)


def sample(path, wanted):
    if path.is_dir():
        path = path / "bus.jsonl"
        if not path.exists():
            path = path.with_suffix(".jsonl.gz")
    lines = defaultdict(list)
    worlds = defaultdict(list)
    pauses, verdicts = {}, {}
    played = []
    current = None
    active = set()
    tags = (
        '"world/state"',
        '"hearing/line"',
        '"call/verdict"',
        '"call/pause"',
        '"speaker/played"',
    )
    for raw in rows(path):
        if not any(t in raw for t in tags):
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            continue
        if not isinstance(row, dict) or not isinstance(row.get("b"), dict):
            continue
        topic, body = row.get("t"), row["b"]
        if topic == "world/state" and body.get("at_ms"):
            current = body
            for key in active:
                worlds[key].append(body)
        elif topic == "speaker/played":
            if (
                body.get("start_us")
                and body.get("end_us")
                and body.get("to", 0) > body.get("from", 0)
            ):
                played.append((body["start_us"], body["end_us"]))
        elif topic in ("call/verdict", "call/pause", "hearing/line"):
            key = body.get("line")
            if key not in wanted or key in verdicts:
                continue
            if (
                topic == "hearing/line"
                and body.get("words")
                and not body.get("since_name")
            ):
                if key not in active:
                    active.add(key)
                    if current:
                        worlds[key].append(current)
                if not lines[key] or not lines[key][-1].get("final"):
                    lines[key].append(body)
            elif topic == "call/pause" and body.get("to_others") is True:
                pauses.setdefault(key, body.get("at_us"))
            elif topic == "call/verdict" and body.get("settled"):
                verdicts[key] = body
                active.discard(key)
    for key, group in lines.items():
        try:
            result = compare(
                group,
                worlds[key],
                pauses.get(key),
                verdicts.get(key),
                wanted[key],
                played,
            )
        except (ValueError, TypeError, KeyError, AttributeError):
            result = "incomplete-fields"
        yield key, result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--journal", nargs="+", type=Path, required=True)
    p.add_argument("--runs", nargs="+", type=Path, required=True)
    args = p.parse_args()
    cases = []
    for k, path in enumerate(args.journal, 1):
        for i, (key, old, new, _, _, (_, a), (_, b)) in enumerate(pairs(rows(path)), 1):
            if old != new:
                cases.append((k, i, key, (a, b)))
    wanted = {key: t for k, i, key, t in cases}
    found = defaultdict(list)
    for run in args.runs:
        for key, result in sample(run, wanted):
            found[key].append(result)
    for k, i, key, _ in cases:
        hits = found[key]
        print(
            k,
            i,
            hits[0]
            if len(hits) == 1 and sum(x[2] == key for x in cases) == 1
            else "missing-or-ambiguous",
        )


if __name__ == "__main__":
    main()
