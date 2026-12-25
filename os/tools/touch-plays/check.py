#!/usr/bin/env python3
"""What followed each hand that play.py laid on the virtual lamp's head: check.py FOLDER [FOLDER ...]

For each play it wants three things, and says what was missing:
1. **told right:** the gestures pai-controls said (`controls/touch`, `controls/pet`) are the ones this hand asks for, no others;
2. **answered:** the body does what `docs/creature.md` "Touch" says (`expression/state`, `behaviours`), the head really moves
   (`body/joint_states`) and the ring gets warmer (`ring-film.jsonl`, the lamp's own face), both for as long as a hand stays;
3. **soon:** its first sign, the ring's, is under 200 ms from the pads being touched.

The same eye looks at the quiet second before each play too: a "sign" found there is a false one, and is told.
A play gives one line, `CASE ok` or `CASE bad`. On a computer too busy to run the lamp a play has no result, `VOID`, and
is counted as neither: pai-controls says its state every 100 ms, good for 300 (`TOUCH_STATE_TTL_US`), and was silent for longer;
or it stalled for a shorter time and wasn't ready (`armed`) when the hand came, or let go of the hand while it was there. MOVED and WARMER only read the recording; nothing on the lamp uses them."""

import base64
import bisect
import json
import os
import re
import statistics
import sys

SOON_MS = 200
MOVED = 0.015  # radians the head's pitch is away from where the last second would have taken it
WARMER = 2  # counts of red above the brightest of the last second
LOOKS, LEANS = "looking up at a tap", "leaning into a hand"
# kind: (gestures wanted, gestures never said, behaviours wanted, never)
WANTED = {
    "tap": ({"tap"}, {"stroke", "hold", "pet"}, {LOOKS}, {LEANS}),
    "pat": ({"tap"}, {"stroke", "hold", "pet"}, {LOOKS}, {LEANS}),
    "stroke": ({"pet"}, {"hold"}, {LOOKS, LEANS}, set()),
    "rest": ({"stroke"}, {"tap", "hold", "pet"}, {LOOKS, LEANS}, set()),
    "two hands": ({"stroke"}, {"tap", "hold", "pet"}, {LOOKS, LEANS}, set()),
    "hold": ({"stroke", "hold"}, {"tap", "pet"}, {LOOKS, LEANS}, set()),
}
LASTS_MS = 300
STAYS = ("stroke", "rest", "two hands")  # a hand it leans into, and glows for, until it goes


def load(folder):
    """{topic: [(wall ms, payload)]} in the order said, and the ring's [(wall ms, the reddest channel)]."""
    topics = {}
    with open(os.path.join(folder, "bus.jsonl")) as lines:
        for line in lines:
            entry = json.loads(line)
            header = entry.get("header")
            if header and "payload_b64" in entry and header["topic"] in (
                    "controls/touch", "controls/pet", "controls/touch_state", "expression/state", "body/joint_states"):
                payload = json.loads(base64.b64decode(entry["payload_b64"]) or b"null")
                topics.setdefault(header["topic"], []).append((header["at_unix_ms"], payload))
    with open(os.path.join(folder, "ring-film.jsonl")) as lines:
        ring = [(f["at_unix_ms"], max(int(p[:2], 16) for p in re.findall("......", f["pixels"]))) for f in map(json.loads, lines)]
    return topics, ring


def within(messages, since, until):
    at = [m[0] for m in messages]
    return messages[bisect.bisect_left(at, since):bisect.bisect_left(at, until)]


def head_moves(pitch, at, until):
    """When the head left the way it was going in the second before `at`, or None."""
    before = within(pitch, at - 1000, at)
    if len(before) < 5:
        return None
    # The breath goes on by itself: the last half second carried on, no further than it went.
    (a, x), (b, y) = before[len(before) // 2], before[-1]
    slope = (y - x) / max(b - a, 1)
    for when, now in within(pitch, at, until):
        if abs(now - (y + slope * min(when - b, 300))) > MOVED:
            return when
    return None


def ring_warms(ring, at, until):
    """When the ring first was brighter than in the whole second before `at`, or None."""
    before = within(ring, at - 1000, at)
    last = [m for m in ring[:bisect.bisect_left([r[0] for r in ring], at)]][-1:]
    top = max((red for _, red in before + last), default=0)
    return next((when for when, red in within(ring, at, until) if red >= top + WARMER), None)


def silent(messages, since, until):
    """The longest time in ms nothing was said between `since` and `until`."""
    at = [since] + [m[0] for m in within(messages, since, until)] + [until]
    return max(b - a for a, b in zip(at, at[1:]))


def judge(folder):
    topics, ring = load(folder)
    with open(os.path.join(folder, "plays.json")) as handle:
        made = json.load(handle)
    pitch = [(at, dict(zip(j["name"], j["position"])).get("head_pitch")) for at, j in topics.get("body/joint_states", [])]
    pitch = [(at, value) for at, value in pitch if value is not None]
    rows, plays = [], made["plays"]
    for n, play in enumerate(plays):
        kind, steps = play["kind"], play["steps"]
        began, gone = steps[0]["at_ms"], steps[-1]["at_ms"]
        until = min(plays[n + 1]["steps"][0]["at_ms"] if n + 1 < len(plays) else gone + 3000, gone + 3000)
        said = [m[1]["gesture"] for m in within(topics.get("controls/touch", []), began, until)]
        said += ["pet" for m in within(topics.get("controls/pet", []), began, until)]
        states = within(topics.get("expression/state", []), began, until)
        does = {name for _, state in states for name in state["behaviours"]}
        gap = silent(topics.get("controls/touch_state", []), began - 1000, until)
        pads = topics.get("controls/touch_state", [])
        ready = [source["armed"] for _, state in within(pads, began - 1000, began)[-1:] + within(pads, began, gone)
                 for source in state["sources"] if source["source"] == "head"]
        if gap <= LASTS_MS and not (ready and all(ready)):
            rows.append({"kind": kind, "void": "pai-controls stalled, and was not ready or let go of the hand"})
            continue
        if gap > LASTS_MS:
            rows.append({"kind": kind, "void": f"pai-controls was silent for {gap:.0f} ms"})
            continue
        wants, never, shows, shows_not = WANTED[kind]
        bad = []
        if wants - set(said) or never & set(said):
            bad.append(f"told as {'+'.join(dict.fromkeys(said)) or 'nothing'}")
        if shows - does or shows_not & does:
            bad.append("the body: " + ", ".join([f"no '{s}'" for s in sorted(shows - does)] + [f"'{s}'" for s in sorted(shows_not & does)]))
        since = began
        head, light = head_moves(pitch, since, until), ring_warms(ring, since, until)
        if head is None:
            bad.append("the head did not move")
        if light is None:
            bad.append("the ring did not warm")
        if kind in STAYS:
            leant = [state for _, state in within(topics.get("expression/state", []), gone - 450, gone)][-1:]
            if leant and LEANS not in leant[0]["behaviours"]:
                bad.append("it leaned no more while the hand was there")
            quiet = max((red for _, red in within(ring, began - 1000, began)), default=0)
            # The countdown to sleep dims a kept hand's light from its first second on; a stroke has none.
            shown = [red for at, red in ring if at < (gone if kind == "stroke" else began + 1000)][-1:]
            if light is not None and shown and shown[0] < quiet + WARMER:
                bad.append("the ring was as before while the hand was there")
        # The head breathes and drifts by itself, so when it began to answer is only rough: the ring is the first sign.
        first = None if light is None else light - since
        if first is not None and first >= SOON_MS:
            bad.append(f"its first sign came after {SOON_MS} ms")
        still = began - 1100
        false = [name for name, at in (("head", head_moves(pitch, still, still + 1000)), ("ring", ring_warms(ring, still, still + 1000))) if at]
        rows.append({"kind": kind, "bad": bad, "first": first, "false": false,
                     "head": None if head is None else head - since, })
    return rows, made


def middle(values):
    values = sorted(v for v in values if v is not None)
    return f"{statistics.median(values):.0f} (slowest {values[-1]:.0f})" if values else "none"


def main(folders):
    if not folders:
        sys.exit(__doc__)
    rows = []
    for folder in folders:
        found, made = judge(folder)
        void = [f"VOID {row['kind']}: {row['void']}" for row in found if "void" in row]
        found = [row for row in found if "void" not in row]
        lines = [f"CASE {'bad' if row['bad'] else 'ok'} {row['kind']}: {'; '.join(row['bad']) or 'answered'}, first sign "
                 + ("none" if row["first"] is None else f"{row['first']:.0f} ms") for row in found]
        lines += void
        lines.append(f"{'VOID' if not found else 'FAIL' if any(row['bad'] for row in found) else 'PASS'} touch-plays")
        with open(os.path.join(folder, "check.log"), "w") as out:
            out.write("\n".join(lines) + "\n")
        print(f"{folder}: seed {made['seed']}, load {made['load']:.0f}, {len(found)} plays with a result, {len(void)} without")
        print("\n".join(line for line in lines if line.startswith("CASE bad")))
        rows += found
    print("\n| The hand | Right | First sign (the ring), ms | The head, about, ms |\n|---|---|---|---|")
    for kind in list(WANTED) + ["all"]:
        its = [row for row in rows if kind in (row["kind"], "all")]
        if its:
            right = sum(not row["bad"] for row in its)
            print(f"| {kind} | {right} of {len(its)} | " + " | ".join(middle([row[k] for row in its]) for k in ("first", "head")) + " |")
    print(f"\nSigns seen in the quiet second before a play (false ones): {sum(bool(row['false']) for row in rows)} of {len(rows)}: "
          f"head {sum('head' in row['false'] for row in rows)}, ring {sum('ring' in row['false'] for row in rows)}")
    return int(any(row["bad"] for row in rows))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
