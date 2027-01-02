#!/usr/bin/env python3
"""Piece 16 on a lamp: watch ears/classes, voice/state, world/events, world/state and thought/step for SECONDS
(default 30) while one laugh is played, then print counts, scores, kinds and times only. No words: no payload text
is printed, and the stream's answers are only tested for the word "laugh" (yes or no).

    sudo python3 -I laugh_watch.py [SECONDS] [--bus PAI_BUS]
"""
import json, subprocess, sys, threading
TOPICS = ("ears/classes", "voice/state", "world/events", "world/state", "thought/step")

def parse(line):
    """(header, payload) of one `pai-bus tap` line: the header's JSON, a space, the payload's JSON."""
    decoder = json.JSONDecoder()
    header, end = decoder.raw_decode(line)
    rest = line[end:].strip()
    try:
        payload = decoder.raw_decode(rest)[0] if rest and not rest.startswith("<") else None
    except ValueError:
        payload = None
    return header, payload

def tap(bus, topic, seconds, out):
    p = subprocess.run([bus, "tap", topic, "--name", "laugh_watch", "--seconds", str(seconds)],
                       capture_output=True, text=True)
    for line in p.stdout.splitlines():
        try:
            out.append((topic,) + parse(line))
        except ValueError:
            pass

def report(rows):
    at = lambda h: int(h.get("at_us") or 0)
    by = {t: [(at(h), p) for (tt, h, p) in rows if tt == t and isinstance(p, dict)] for t in TOPICS}
    ears = by["ears/classes"]
    scored = [(a, p) for a, p in ears if "scores" in p]
    over = [(a, p) for a, p in scored if (p["scores"].get("laughter") or 0) > 0.05]
    own = {}
    for _, p in scored:
        own[p.get("own_voice")] = own.get(p.get("own_voice"), 0) + 1
    print(f"ears/classes: {len(ears)} messages, {len(scored)} scored, laughter max "
          f"{max((p['scores'].get('laughter') or 0 for _, p in scored), default=0):.3f}, over 0.05 in {len(over)}, own_voice {own}")
    states = {}
    for _, p in by["voice/state"]:
        states[p.get("state")] = states.get(p.get("state"), 0) + 1
    print(f"voice/state: {len(by['voice/state'])} messages, {states}")
    t0 = over[0][0] if over else None
    kinds = {}
    for _, p in by["world/events"]:
        kinds[p.get("kind")] = kinds.get(p.get("kind"), 0) + 1
    laughed = [a for a, p in by["world/events"] if p.get("kind") == "laughed"]
    rel = lambda a: "-" if t0 is None else f"{(a - t0) / 1000:+.0f} ms"
    print(f"world/events: {kinds}; laughed at {[rel(a) for a in laughed]} from the first window over 0.05")
    # `heard` also says how long since anyone spoke: only `laughed_ms_ago` is a laugh.
    laughs = [(a, (p.get("heard") or {}).get("laughed_ms_ago")) for a, p in by["world/state"]]
    heard = [(a, ago) for a, ago in laughs if ago is not None]
    print(f"world/state: {len(by['world/state'])} messages, {len(heard)} with a laugh heard"
          + (f", first at {rel(heard[0][0])} (laughed_ms_ago {heard[0][1]})" if heard else ""))
    after = [(a, p) for a, p in by["thought/step"] if laughed and a >= laughed[0]]
    print(f"thought/step: {len(by['thought/step'])} steps, {len(after)} after the laugh")
    for a, p in after[:3]:
        said = any("laugh" in str(v).lower() for v in (p.get("answers") or {}).values())
        kinds_ = [x.get("kind") for x in p.get("actions") or []]
        print(f"  step {p.get('id')}: cause {p.get('cause')}, {(a - laughed[0]) / 1000:+.0f} ms after laughed, "
              f"actions {kinds_}, an answer names a laugh: {'yes' if said else 'no'}")

def main(argv):
    seconds, bus = 30, "pai-bus"
    args = list(argv)
    if "--bus" in args:
        i = args.index("--bus"); bus = args[i + 1]; del args[i:i + 2]
    if args:
        seconds = float(args[0])
    rows, threads = [], []
    for topic in TOPICS:
        t = threading.Thread(target=tap, args=(bus, topic, seconds, rows)); t.start(); threads.append(t)
    print(f"watching {len(TOPICS)} topics for {seconds:g} s: play the laugh now", flush=True)
    for t in threads:
        t.join()
    report(rows)

if __name__ == "__main__":
    main(sys.argv[1:])
