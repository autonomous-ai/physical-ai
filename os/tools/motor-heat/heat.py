#!/usr/bin/env python3
"""What standing, resting, sitting and playing cost the lamp's motors, from a recording. Reads files
only: it talks to no lamp, and nothing on the lamp reads it.

Record on the lamp (no words or pictures in these topics), copy DIR here, read it, delete DIR:

    sudo pai-bus record DIR diagnostics body/joint_states body/posture --seconds 3600
    python3 heat.py DIR

For each stretch in one posture (`body/posture`'s `stand`, and `asked` when a person holds it), and
for each joint: its temperature when the stretch began and ended, the most it read, how fast it
climbed in the stretch's last ten minutes, and its load (0 to 1 of all the servo can): the middle
one, and the one it passed for a twentieth of the time. Then every joint's temperature each five
minutes, to see whether it settles or goes on climbing.

Every time is one clock's: when the recorder read the line (`recv_us`, from `record-all`), or when
the bus sent it (the header's `at_unix_ms`, all that `record` keeps). Never the writer's `at_us`: the
body counts from its own start and `pai-posture` by the machine's clock.
"""

import base64
import bisect
import json
import statistics
import sys
from pathlib import Path

US = 1_000_000
SHORT = 60 * US  # a stretch shorter than this is told in one line: a servo reads whole degrees
LATE = 600 * US
EACH = 300 * US


def load_rows(directory):
    """{topic: [(at_us, payload)]}, in time order."""
    topics = {}
    for path in sorted(Path(directory).glob("*.jsonl")):
        with path.open() as lines:
            for line in lines:
                entry = json.loads(line)
                if "header" not in entry or not entry.get("payload_b64"):
                    continue  # the topic's declaration, or a kept value let go
                payload = json.loads(base64.b64decode(entry["payload_b64"]))
                header = entry["header"]
                at = entry["recv_us"] if "recv_us" in entry else header["at_unix_ms"] * 1000
                topics.setdefault(header["topic"], []).append((at, payload))
    for rows in topics.values():
        rows.sort(key=lambda row: row[0])
    return topics


def temperatures(topics):
    """{joint: [(at_us, degrees)]} from the body's own report."""
    found = {}
    for at, report in topics.get("diagnostics", []):
        if report.get("name") != "body":
            continue
        for fact in report.get("values", []):
            if fact["key"].startswith("temperature_"):
                joint = fact["key"].removeprefix("temperature_")
                found.setdefault(joint, []).append((at, int(fact["value"])))
    return found


def loads(topics):
    """{joint: [(at_us, load)]}; the load's side (which way it pushes) is left out."""
    found = {}
    for at, state in topics.get("body/joint_states", []):
        for joint, effort in zip(state["name"], state.get("effort") or []):
            found.setdefault(joint, []).append((at, abs(effort)))
    return found


def stretches(topics, end):
    """[(posture, from_us, to_us)]"""
    found = []
    for at, posture in topics.get("body/posture", []):
        asked = posture.get("asked")
        name = posture["stand"] + (f", held at {asked['share']}%" if asked else "")
        if not found or found[-1][0] != name:
            found.append([name, at, at])
    for this, after in zip(found, found[1:]):
        this[2] = after[1]
    if found:
        found[-1][2] = max(end, found[-1][1])
    return [tuple(stretch) for stretch in found]


def within(rows, start, end):
    ats = [at for at, _ in rows]
    return rows[bisect.bisect_left(ats, start) : bisect.bisect_right(ats, end)]


def cost(warm, load, start, end):
    """One joint over one stretch, or None where its temperature was never told."""
    read = within(warm, start, end)
    if not read:
        return None
    late = [row for row in read if row[0] >= end - LATE]
    minutes = (late[-1][0] - late[0][0]) / (60 * US)
    pushed = sorted(value for _, value in within(load, start, end))
    return {
        "began": read[0][1],
        "ended": read[-1][1],
        "most": max(value for _, value in read),
        "climb": (late[-1][1] - late[0][1]) / minutes if minutes >= 1 else None,
        "load": statistics.median(pushed) if pushed else None,
        "high": pushed[int(0.95 * (len(pushed) - 1))] if pushed else None,
    }


def say(value, form):
    return "-" if value is None else format(value, form)


def report(directory):
    topics = load_rows(directory)
    warm, load = temperatures(topics), loads(topics)
    if not warm:
        return ["no temperature from the body in this recording: was `diagnostics` recorded?"]
    ats = [at for rows in warm.values() for at, _ in rows]
    began, end = min(ats), max(ats)
    lines = [f"{(end - began) / US / 60:.0f} min of the body's report"]
    for name, start, stop in stretches(topics, end) or [("posture not recorded", began, end)]:
        came, lasted = (start - began) / US / 60, (stop - start) / US / 60
        lines.append(f"\n{name}: from {came:.1f} min, {lasted:.1f} min")
        if stop - start < SHORT:
            continue
        lines.append(
            "| Joint | Began | Ended | Most | Last 10 min, per min | Load, middle | Load, high |"
        )
        lines.append("|---|---|---|---|---|---|---|")
        for joint in warm:
            told = cost(warm[joint], load.get(joint, []), start, stop)
            if told:
                load_told = f"{say(told['load'], '.2f')} | {say(told['high'], '.2f')}"
                lines.append(
                    f"| {joint} | {told['began']} | {told['ended']} | {told['most']} | "
                    f"{say(told['climb'], '+.2f')} | {load_told} |"
                )
    lines += ["\n| Minute | " + " | ".join(warm) + " |", "|---" * (len(warm) + 1) + "|"]
    for at in range(began, end + 1, EACH):
        near = [within(rows, at, at + EACH) for rows in warm.values()]
        read = [str(rows[0][1]) if rows else "-" for rows in near]
        lines.append(f"| {(at - began) // (60 * US)} | " + " | ".join(read) + " |")
    return lines


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    print("\n".join(report(sys.argv[1])))
