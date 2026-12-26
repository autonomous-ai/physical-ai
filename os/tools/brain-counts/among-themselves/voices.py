"""python3 voices.py RUNDIR [RUNDIR ...] on the recorder. No model or network.

At the first spoken pause and first final, show what the last recorded
world/state could have told the judge. A snapshot is not the actual prompt.
Positions are per recording. No words, line IDs, face IDs or voice IDs leave it.
A/B/... are local to one snapshot, ? unknown, + the lamp, / the current line.
The verdicts beside the earlier voices are available to the program but not
in the question. N = name, T = touch, G = judged for the lamp, - = left alone,
? = missing, X = another explicit opening. A reply alone proves no call.
"""
import json
import sys
from pathlib import Path


def rows(path):
    path = Path(path)
    with (path / "bus.jsonl" if path.is_dir() else path).open(encoding="utf8") as stream:
        for raw in stream:
            try:
                row = json.loads(raw)
            except ValueError:
                continue
            if not isinstance(row, dict):
                continue
            head = row.get("header") or {}
            topic = row.get("t") or head.get("topic")
            body = row.get("b") if "t" in row else row.get("payload")
            if topic in {"world/state", "hearing/line", "call/verdict"} and isinstance(body, dict):
                yield topic, body


def verdict(called):
    if not called or "open" not in called:
        return "?"
    if not called["open"]:
        return "-"
    return {"name": "N", "touch": "T", "for_me": "G"}.get(called.get("why"), "X")


def snapshot(world, line):
    if not world or not world.get("happened"):
        return "no-history"
    entries = world["happened"].get("entries", [])
    judged = {e.get("ref"): e["judged"] for e in entries if e.get("judged")}
    faces = {}
    for e in entries:
        heard = e.get("heard") or {}
        voice = (heard.get("sound") or {}).get("voice")
        if voice is not None and heard.get("face"):
            faces[voice] = heard["face"]
    aliases = {}
    for face in world.get("people", []):
        for old in face.get("ids", []):
            aliases[old] = face["track"]
    labels = {}

    def label(heard):
        voice = (heard.get("sound") or {}).get("voice")
        face = heard.get("face") or faces.get(voice)
        if not face and voice is None:
            return "?"
        key = ("face", aliases.get(face, face)) if face else ("voice", voice)
        n = labels.setdefault(key, len(labels))
        return chr(65 + n) if n < 26 else "*"

    # HearingLine::as_seen_in takes a face from this line alone.
    seen = next((e["heard"] for e in reversed(entries)
                 if e.get("ref") == line["line"] and e.get("heard") is not None), None)
    if seen is None:
        active = (world.get("signals") or {}).get("line") or {}
        seen = active if active.get("line") == line["line"] else {}
    if not line.get("face") and seen.get("face"):
        line = dict(line, face=seen["face"])
    history = []
    for event in sorted(entries, key=lambda e: e.get("at_us", 0)):
        heard = event.get("heard") or {}
        ref = event.get("ref")
        if heard.get("words") and ref != line["line"]:
            history.append(label(heard) + verdict(judged.get(ref, heard.get("called"))))
        elif event.get("said") is not None:
            history.append("+")
    return " ".join(history + ["/" + label(line)])


def trace(events):
    world = None
    order, pauses, finals, outcomes = {}, {}, {}, {}
    for topic, body in events:
        if topic == "world/state":
            world = body
            continue
        key = body.get("line")
        if not key:
            continue
        if topic == "call/verdict":
            if body.get("settled"):
                outcomes[key] = verdict(body.get("called"))
            continue
        if body.get("since_name") or not body.get("words"):
            continue
        if body.get("final"):
            if key not in finals:
                order.setdefault(key, len(order) + 1)
                finals[key] = snapshot(world, body)
        elif body.get("until_us") and key not in pauses and key not in finals:
            order.setdefault(key, len(order) + 1)
            pauses[key] = snapshot(world, body)
    for key, n in order.items():
        yield n, pauses.get(key, "."), finals.get(key, "."), outcomes.get(key, "?")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    print("run | line | first pause | first final | settled")
    for run, folder in enumerate(sys.argv[1:], 1):
        for row in trace(rows(folder)):
            print(run, *row, sep=" | ")
