#!/usr/bin/env python3
"""You touch it: how soon is there something that a person sees or hears? From recordings of `tools/touch-plays` (a play's folder: `cases.json`, `bus.jsonl`).

    python3 -B -I reacts.py PLAY...

Three things count, the first of them that comes: the head moves (`body/joint_states`: its pitch goes more than 1 degree in 0.3 s; the breath
alone goes 0.2), the light as drawn is another (`light/drawn`), a sound of its own is started (`act/progress`; the speaker comes a little later).
"moves with nobody there" says how often the first of them would be seen with no hand at all. No model, no word.

**Bar, set before any run (29 Dec 2026):** within 0.5 s, 19 of 20 of each kind."""
import base64, collections, concurrent.futures, json, math, os, sys  # noqa: E401

KINDS = ("a tap", "ten taps in five seconds", "a pat", "a hand rests", "two hands", "the button")
TOPICS = ("body/joint_states", "light/drawn", "act/progress", "act/request")
FAST, STEP_MS, SOON_MS, LOOKS_MS = 1.0, 300, 500, 3000


def play(folder):
    rows = []
    for line in open(os.path.join(folder, "bus.jsonl")):
        row = json.loads(line)
        head = row.get("header")
        if head and head["topic"] in TOPICS and row.get("payload_b64"):
            rows.append((head["at_unix_ms"], head["topic"], json.loads(base64.b64decode(row["payload_b64"]))))
    pitch = [(t, math.degrees(dict(zip(b["name"], b["position"]))["head_pitch"])) for t, topic, b in rows if topic == TOPICS[0]]
    fast, first = [], 0
    for t, now in pitch:
        while pitch[first][0] < t - STEP_MS:
            first += 1
        if abs(now - pitch[first][1]) > FAST:
            fast.append(t)
    told, still = [], [0, 0]
    for case in json.load(open(os.path.join(folder, "cases.json")))["cases"]:
        at, name = case["at"], case["name"]
        if name == "nobody touches it":
            halves = range(int(at) + 1000, int(case["end"]), 500)
            still = [sum(any(h <= t < h + 500 for t in fast) for h in halves), len(halves)]
        if name not in KINDS:
            continue
        soon = [(t - at, topic, b) for t, topic, b in rows if at < t < at + LOOKS_MS]
        lit = [b for t, topic, b in rows if topic == "light/drawn" and t <= at][-1:]
        seen = {"head": [t - at for t in fast if at < t < at + LOOKS_MS][:1],
                "light": [t for t, topic, b in soon if topic == "light/drawn" and lit and b != lit[0]][:1],
                "sound": [t for t, topic, b in soon if topic == "act/progress" and b.get("kind") == "speech" and b.get("status") == "started"][:1]}
        asks = [((b.get("from"), b["action"]["kind"]), t, b) for t, topic, b in soon if topic == "act/request" and b.get("from") in ("gate", "expression")]
        stop, glow = (next(((t, b) for who, t, b in asks if who == want), None) for want in (("gate", "stop"), ("expression", "light")))
        put_out = any(topic == "act/progress" and b.get("kind") == "light" and b.get("status") == "stopped" for t, topic, b in soon)
        told.append((name, seen, stop, glow, put_out))
    return told, still


def says(times):
    came = sorted(t for t in times if t is not None)
    return f"{sum(t <= SOON_MS for t in came)} of {len(times)}" + (f", middle {came[len(came) // 2]:.0f} ms, last {came[-1]:.0f}" if came else "")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        plays = list(pool.map(play, sys.argv[1:]))
    print(f"{len(plays)} plays; half seconds in which the head moves with nobody there: {sum(s[0] for _, s in plays)} of {sum(s[1] for _, s in plays)}")
    for kind in KINDS:
        of = [seen for told, _ in plays for name, seen, *_ in told if name == kind]
        first = [min(sum(seen.values(), []), default=None) for seen in of]
        print(f"{kind}: something within 0.5 s {says(first)} | " + " | ".join(f"{what} {says([(s[what] or [None])[0] for s in of])}" for what in ("head", "light", "sound")))
    order = collections.Counter()
    for told, _ in plays:
        for name, seen, stop, glow, put_out in told:
            if name == "the button" and stop and glow:
                when = (seen["light"] or [None])[0]
                order["the glow asked first" if glow[0] < stop[0] else "the stop asked first", "stopped a light" if put_out else "stopped none",
                      "late" if when is None or when > SOON_MS else "in time",
                      "one cause" if glow[1].get("cause") and glow[1].get("cause") == stop[1].get("cause") else "two causes"] += 1
    for how, n in sorted(order.items()):
        print(f"the button, {n} times: {', '.join(how)}")


if __name__ == "__main__":
    main()
