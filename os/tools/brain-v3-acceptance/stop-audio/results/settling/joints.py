"""Inspect each recorded joint at its native update rate. Input is the play artifact directory."""

import base64
import csv
import itertools
import json
import math
import sys
from pathlib import Path


def cases(folder):
    for path in folder.rglob("cases.json"):
        (case,) = json.loads(path.read_text())["cases"]
        if case["mode"] in ("dance", "story"):
            yield case, path.parent


def tracks(d):
    records = [
        json.loads(s)
        for s in (d / "audio.log").read_text().splitlines()
        if s.startswith("{") and s.endswith("}")
    ]
    (end,) = [r["us"] - 20_000 for r in records if r["t"] == "word/end"]

    def topic(name):
        return [r for r in records if r["t"] == name and r["us"] >= end]

    (act,) = [
        r
        for r in topic("robot/outcome")
        if r["p"]["what"].startswith("act.") and r["p"]["outcome"] == "cut"
    ]
    (move,) = [
        r
        for r in topic("robot/outcome")
        if r["p"]["what"].startswith("move.") and r["p"]["outcome"] == "cut"
    ]
    assert move["p"]["cause"] == act["p"]["ask"]
    t = lambda r: (r["us"] - end) / 1_000_000
    finish = max(t(move), t(act))
    held = [r for r in topic("gate/hold") if t(r) > 1]
    assert held and t(held[-1]) >= 10
    assert all(
        r["p"].get("why") == "stop" and r["p"]["scopes"] == ["all"] for r in held
    )
    assert not any(
        r["p"].get("ask") or r["p"].get("reflex") or r["p"].get("other")
        for r in topic("body/now")
        if t(r) > 1
    )
    assert not any(
        r["p"]["state"] == "speaking" for r in topic("voice/state") if t(r) > 1
    )
    # The simulator also republishes a slower copy on the scene clock.
    native = set()
    expression = []
    with (d / "rec.jsonl").open() as f:
        for line in f:
            if '"topic":"expression/body"' in line:
                item = json.loads(line)
                if "header" in item:
                    at = (item["header"]["at_us"] - end) / 1_000_000
                    if 0 <= at <= 3:
                        offsets = json.loads(base64.b64decode(item["payload_b64"]))[
                            "offsets"
                        ]
                        expression.append((at, counts(offsets["head_pitch"])))
            if '"topic":"body/joint_states"' not in line:
                continue
            h = json.loads(line).get("header", {})
            if h.get("source") == "body" and not h.get("clock"):
                native.add((h["seq"], h["at_us"]))
    frames = [
        (t(r), r["p"])
        for r in topic("body/joint_states")
        if (r["seq"], r["stamp"]) in native
    ]
    assert len(frames) >= 200 and frames[-1][0] >= 24
    assert all(a[0] < b[0] for a, b in itertools.pairwise(frames))
    posture = [(t(r), r["p"]["moving"]) for r in topic("body/posture")]
    return finish, frames, posture, expression


def counts(v):
    return round(v * 4096 / (2 * math.pi))


def turns(track):
    # Report every reversal down to one encoder count, ignoring unchanged readings.
    runs = []
    for (prev, a), (time, b) in itertools.pairwise(track):
        if b == a:
            continue
        if runs and (b - a) * runs[-1][1] > 0:
            runs[-1][1] += b - a
        else:
            runs.append([time, b - a])
    return runs


def describe(path, case):
    finish, frames, posture, expression = tracks(path)
    at3 = [m for t, m in posture if t <= 3][-1]
    after = next((t for t, m in posture if t > 3 and m), None)
    prev = [item for item in frames if item[0] <= finish][-1]
    results = []
    for j, name in enumerate(prev[1]["name"]):
        samples = [(t, counts(p["position"][j])) for t, p in frames]
        # Use only observations after the cut. Report sensitivity to including the straddling interval.
        segment = [(t, x) for t, x in samples if finish <= t <= 3]
        crossing = turns([(t, x) for t, x in samples if prev[0] <= t <= 3])
        targets = turns(
            [(t, counts(p["commanded"][j])) for t, p in frames if finish <= t <= 3]
        )
        expr = [
            x
            for t, x in expression
            if finish + 0.7 <= t < finish + 1.3 and name == "head_pitch"
        ]
        last_change = max(
            (t for (_, a), (t, b) in itertools.pairwise(segment) if a != b),
            default=None,
        )
        legs = turns(segment)
        pos = sum(v for t, v in legs if v > 0)
        neg = sum(-v for t, v in legs if v < 0)
        late = [(t, x) for t, x in samples if 3 < t < 8]
        later = [x for t, x in samples if t >= 8]
        changed = [t for t, x in late if x != segment[-1][1]]
        results.append(
            {
                "seed": case["seed"],
                "kind": case["mode"],
                "cut_ms": round(1000 * finish, 1),
                "joint": name,
                "plus": pos,
                "minus": neg,
                "reverse_counts": min(pos, neg),
                "reversals": max(0, len(legs) - 1),
                "first_reversal_ms": round(1000 * legs[1][0], 1)
                if len(legs) > 1
                else "",
                "reversals_including_boundary": max(0, len(crossing) - 1),
                "target_reversals": max(0, len(targets) - 1),
                "pitch_expression_min": min(expr, default=""),
                "pitch_expression_max": max(expr, default=""),
                "last_change_by_3_ms": round(last_change * 1000, 1)
                if last_change
                else "",
                "moving_at_3s": at3,
                "moving_again_ms": round(1000 * after, 1) if after else "",
                "next_change_ms": round(changed[0] * 1000, 1) if changed else "",
                "span_3_8": max(x for t, x in late) - min(x for t, x in late),
                "span_later": max(later) - min(later),
                "target_legs": " ".join(f"{t:.3f}/{v:+d}" for t, v in targets),
                "legs": " ".join(f"{t:.3f}/{v:+d}" for t, v in legs),
                "folder": f"{path.parent.name}/{path.name}",
            }
        )
    return results


if __name__ == "__main__":
    root = Path(sys.argv[1])
    out = None
    for case, folder in sorted(cases(root), key=lambda e: e[0]["seed"]):
        for row in describe(folder, case):
            if out is None:
                out = csv.DictWriter(sys.stdout, fieldnames=row, lineterminator="\n")
                out.writeheader()
            out.writerow(row)
