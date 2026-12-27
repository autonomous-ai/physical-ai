#!/usr/bin/env python3
"""Each time a face came to point at the lamp, in a recording: did they mean it? What was known of the look, and what each of it would tell.

A look begins as `pai-world` tells it (`facing`): the largest face is turned to the lamp for half a second, after half a second in which it
was not. Turned is by the eyes where they were read (`looking`, 16 degrees over the last second), else by the head (`facing`, 60 degrees).
  turn      what they did shows it: they called the lamp, said something to it or touched it, from 2 s before to 6 s after the look began
  passing   nothing of the kind within 20 s. It may still have been a friendly look, so this side is an upper bound of what was not for it
  (the rest is left out)

  looks.py RECORDING [RECORDING ...]    a `rec.jsonl`, or a folder of `pai-bus record`. It only reads, and prints times and counts:
                                        no word, no name, no picture. About a minute for an hour of recording.
  looks.py test                         ten made looks, to try the script
"""
import base64
import bisect
import collections
import json
import pathlib
import statistics
import sys

S = 1_000_000
FACES, HANDS = "humans/faces/tracked", "humans/bodies/tracked"
SIGNS = ("name/heard", "call/verdict", "controls/touch")
HELD = 0.5 * S
LEFT_WRIST, RIGHT_WRIST, SHOULDERS = 9, 10, (5, 6)


def messages(path):
    path = pathlib.Path(path)
    for file in sorted(path.rglob("*.jsonl")) if path.is_dir() else [path]:
        with file.open() as lines:
            for line in lines:
                # Most of a recording is sound and joints: not decoded.
                if not any(topic in line for topic in (FACES, HANDS, *SIGNS)):
                    continue
                try:
                    row = json.loads(line)
                    head = row["header"]
                    if head["topic"] in (FACES, HANDS, *SIGNS):
                        yield head["topic"], head["at_us"], json.loads(base64.b64decode(row["payload_b64"]))
                except (ValueError, KeyError, TypeError):
                    continue


def read(path):
    faces, hands, signs = [], [], []
    for topic, at, said in messages(path):
        if topic == FACES:
            # The largest: the one at the lamp.
            one = max((f for f in said.get("faces") or []), key=lambda f: f["ymax"] - f["ymin"], default=None)
            faces.append((at, one and {k: one.get(k) for k in ("looking", "facing", "yaw")} | {"height": one["ymax"] - one["ymin"]}))
        elif topic == HANDS:
            body = max(said.get("bodies") or [], key=lambda b: b["score"], default=None)
            if body and len(body["keypoints"]) == 17:
                hands.append((at, body["keypoints"]))
        elif topic == "name/heard" and not said.get("rising") and said.get("score", 0) >= 0.9 or \
                topic == "call/verdict" and (said.get("called") or {}).get("open") or topic == "controls/touch":
            signs.append(at)
    for rows in (faces, hands):
        rows.sort(key=lambda row: row[0])
    return faces, hands, sorted(signs)


def turned(face):
    if face is None:
        return False
    return face["facing"] is True if face["looking"] is None else face["looking"]


def looks(faces):
    """Where each look began and ended, as the world has it: a reading is taken once it has held."""
    told, since, new, out = False, None, None, []
    last = None
    for at, face in faces:
        if last is not None and at - last > 2 * S:
            # The eyes said nothing for a while: what follows is no change.
            told, new = turned(face), None
            since = at
        last, now = at, turned(face)
        if now == told:
            new = None
            continue
        new = at if new is None else new
        if at - new < HELD:
            continue
        if now:
            out.append({"at": new, "away_s": (new - since) / S if since is not None else None, "until": None})
        elif out and out[-1]["until"] is None:
            out[-1]["until"] = new
        told, since, new = now, new, None
    return out


def middle(values):
    values = [v for v in values if v is not None]
    return statistics.median(values) if values else None


def hands_move(hands, times, began, ended):
    """How far the surest wrist goes in a second, in shoulder widths; None where it isn't seen."""
    span = hands[bisect.bisect_left(times, began):bisect.bisect_left(times, ended)]
    best = []
    for wrist in (LEFT_WRIST, RIGHT_WRIST):
        seen = [(at, k[wrist]["x"], k[wrist]["y"], abs(k[SHOULDERS[0]]["x"] - k[SHOULDERS[1]]["x"])) for at, k in span if k[wrist]["score"] >= 0.3]
        if len(seen) >= 2:
            way = sum(((b[1] - a[1]) ** 2 + (b[2] - a[2]) ** 2) ** 0.5 for a, b in zip(seen, seen[1:]))
            wide = statistics.median(one[3] for one in seen)
            if wide > 0.05 and seen[-1][0] > seen[0][0]:
                best.append(way / wide / ((seen[-1][0] - seen[0][0]) / S))
    return max(best) if best else None


def count(path):
    faces, hands, signs = read(path)
    times, hand_times, rows = [at for at, _ in faces], [at for at, _ in hands], []
    for look in looks(faces):
        at = look["at"]
        near = lambda before, after: bisect.bisect_left(signs, at - before * S) < bisect.bisect_right(signs, at + after * S)
        kind = "turn" if near(2, 6) else None if near(20, 20) else "passing"
        if kind is None:
            continue
        before = [f for _, f in faces[bisect.bisect_left(times, at - 3 * S):bisect.bisect_left(times, at)] if f]
        after = [f for _, f in faces[bisect.bisect_left(times, at):bisect.bisect_right(times, at + 1.5 * S)] if f]
        yaw, was = middle(f["yaw"] for f in after), middle(f["yaw"] for f in before)
        eyes = [f["looking"] for f in after if f["looking"] is not None]
        rows.append({"kind": kind, "away_s": look["away_s"], "lasted_s": (look["until"] - at) / S if look["until"] else None,
                     "by": "the eyes" if after and after[0]["looking"] is not None else "the head alone",
                     "eyes_after": sum(eyes) / len(eyes) if eyes else None,
                     "face_was_there": bool(before), "head_came_round_deg": (abs(was) - abs(yaw)) * 57.3 if None not in (yaw, was) else None,
                     "hands_before": hands_move(hands, hand_times, at - 3 * S, at), "hands_after": hands_move(hands, hand_times, at, at + 2 * S)})
    return rows, len(signs), (times[-1] - times[0]) / S if times else 0


# What could be told of a look, each a fact of its own. What today's `facing` tells is all of them.
FACTS = {
    "today: a face points at it": lambda r: True,
    "their eyes were read, and look at it": lambda r: r["eyes_after"] is not None and r["eyes_after"] > 0.5,
    "... and still do 1.5 s later": lambda r: r["eyes_after"] is not None and r["eyes_after"] > 0.5 and (r["lasted_s"] is None or r["lasted_s"] >= 1.5),
    "the head came round to it (15 degrees)": lambda r: r["head_came_round_deg"] is not None and r["head_came_round_deg"] >= 15,
    "eyes on it and the head came round": lambda r: (r["eyes_after"] or 0) > 0.5 and (r["head_came_round_deg"] or 0) >= 15,
    "the hands were busy, and stopped": lambda r: None not in (r["hands_before"], r["hands_after"]) and r["hands_after"] < r["hands_before"] / 2,
}


def told(rows):
    sides = {kind: [r for r in rows if r["kind"] == kind] for kind in ("turn", "passing")}
    print(f"\n| what would be told | a turn, of {len(sides['turn'])} | a passing look, of {len(sides['passing'])} |\n|---|---:|---:|")
    for name, fact in FACTS.items():
        print(f"| {name} | " + " | ".join(str(sum(map(fact, side))) for side in sides.values()) + " |")
    print("\n| | a turn: middle, a tenth, nine tenths | a passing look | not known |\n|---|---|---|---:|")
    for name in ("away_s", "lasted_s", "eyes_after", "head_came_round_deg", "hands_before", "hands_after"):
        cells = []
        for side in sides.values():
            values = sorted(r[name] for r in side if r[name] is not None)
            cells.append(" · ".join(f"{values[min(len(values) - 1, int(len(values) * q))]:.1f}" for q in (0.5, 0.1, 0.9)) if values else "none")
        print(f"| {name} | {cells[0]} | {cells[1]} | {sum(r[name] is None for r in rows)} |")
    print("\nread by:", {kind: dict(collections.Counter(r["by"] for r in side)) for kind, side in sides.items()})


def test():
    """Ten made looks: five called ones with the eyes and a head that comes round, five of a head that only points past it."""
    import tempfile
    lines, at = [], S
    def say(topic, when, said):
        lines.append(json.dumps({"header": {"topic": topic, "at_us": int(when)}, "payload_b64": base64.b64encode(json.dumps(said).encode()).decode()}))
    for n in range(10):
        real = n % 2 == 0
        for tick in range(240):
            to_it = 120 <= tick < (160 if real else 126)
            say(FACES, at + tick * 0.25 * S, {"faces": [{"ymin": 0.2, "ymax": 0.6, "looking": (to_it if real or to_it else False) if real else None if to_it else False,
                                                          "facing": to_it, "yaw": 0.05 if real and to_it else 0.9}]})
        if real:
            say("name/heard", at + 31 * S, {"score": 0.95})
        at += 60 * S
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write("\n".join(lines) + "\n")
        file.flush()
        rows, signs, _ = count(file.name)
    assert signs == 5 and collections.Counter(r["kind"] for r in rows) == {"turn": 5, "passing": 5}, rows
    assert all((r["by"] == "the eyes") == (r["kind"] == "turn") for r in rows), rows
    assert [sum(map(FACTS["eyes on it and the head came round"], [r for r in rows if r["kind"] == k])) for k in ("turn", "passing")] == [5, 0]
    assert all(abs(r["lasted_s"] - (10 if r["kind"] == "turn" else 1.5)) < 0.3 for r in rows), rows
    print("the ten made looks: right")


if __name__ == "__main__":
    if sys.argv[1:] == ["test"]:
        test()
    elif len(sys.argv) < 2:
        raise SystemExit(__doc__)
    else:
        every = []
        for path in sys.argv[1:]:
            rows, signs, long_s = count(path)
            every += rows
            print(f"recording: {long_s / 60:.0f} min with the eyes, {signs} times called, spoken to or touched, {len(rows)} looks", flush=True)
        told(every)
