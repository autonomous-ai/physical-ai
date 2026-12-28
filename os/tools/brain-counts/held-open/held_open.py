#!/usr/bin/env python3
"""held_open.py BUS HH:MM:SS... : why did the line at that moment stay open so long after their last word?

BUS is a list's bus.jsonl[.gz] ({"t": topic, "at": unix ms, "b": body} a line) or a folder of a recording (hearing_turn.jsonl and so on).
For each moment it takes the line that was open then or began last before it, and prints what was said of it, in ms from its last speech as
the ear had it at the end: its pauses and when they went on (`hearing/turn`), what the mind said of each pause (`call/pause`), what was
decided (`call/verdict`), and what else began or sounded meanwhile. The last column says what held it. No words."""
import base64, datetime, gzip, json, os, sys

TOPICS = ("hearing/turn", "call/pause", "call/verdict", "hearing/line", "voice/state")


def read(path):
    if os.path.isdir(path):
        plain = next((f"{path}/bus.jsonl{end}" for end in ("", ".gz") if os.path.exists(f"{path}/bus.jsonl{end}")), None)
        files = [(None, plain)] if plain else [(topic, f"{path}/{topic.replace('/', '_')}.jsonl") for topic in TOPICS]
    else:
        files = [(None, path)]
    for topic, file in files:
        file = next((one for one in (file, file + ".gz") if os.path.exists(one)), None)
        if not file:
            continue
        with (gzip.open if file.endswith(".gz") else open)(file, "rt") as lines:
            for line in lines:
                one = json.loads(line)
                if one.get("t") in TOPICS and isinstance(one.get("b"), dict):
                    # Its own stamps are the bus's; what is told in Unix time is when it was written down.
                    yield one["t"], one["at"], None, one["b"]
                elif "header" in one and (one["header"].get("topic") in TOPICS):
                    head = one["header"]
                    yield head["topic"], head["at_unix_ms"], head["at_us"], json.loads(base64.b64decode(one["payload_b64"]))


def main(path, *moments):
    said = sorted(read(path), key=lambda one: one[1])
    if not said:
        return print("none of the topics is in there")
    # The bus's clock against Unix time, by what is told at once: the smallest lag of `since_us` behind when it was written down.
    lags = [at - (us or body["since_us"]) / 1000 for topic, at, us, body in said if us or topic == "hearing/turn" and body.get("since_us")]
    lag = min(lags)
    day = datetime.datetime.fromtimestamp(said[0][1] / 1000).date()
    lines = {}
    for topic, at, _, body in said:
        if topic == "hearing/turn":
            states = lines.setdefault(body["line"], [])
            if not states or (states[-1][1], states[-1][2]) != (body["state"], body["since_us"]):
                states.append((at, body["state"], body["since_us"]))
    for moment in moments:
        t = datetime.datetime.combine(day, datetime.time.fromisoformat(moment if len(moment) > 7 else "0" + moment)).timestamp() * 1000
        line = max((name for name, states in lines.items() if states[0][0] <= t + 1000), key=lambda name: lines[name][0][0], default=None)
        if line is None:
            print(f"\n{moment}: no line")
            continue
        states = lines[line]
        pauses = [since for _, state, since in states if state == "pausing"]
        ended = next((at for at, state, _ in states if state == "ended"), None)
        if not pauses or ended is None:
            print(f"\n{moment}: line {line[-9:]} has no pause or no end in the record")
            continue
        last = max(pauses) / 1000 + lag
        print(f"\n{moment}: line {line[-9:]}, begun {(states[0][2] / 1000 + lag - last) / 1000:+.2f} s, over {(ended - last) / 1000:+.2f} s from its last speech; {len(pauses)} pauses")
        for topic, at, _, body in said:
            here = at - last
            if not states[0][0] - 500 <= at <= ended + 1500:
                continue
            if topic == "hearing/turn" and body["line"] == line and (at, body["state"], body["since_us"]) in states:
                print(f"  {here:+7.0f}  ear    {body['state']}, since {body['since_us'] / 1000 + lag - last:+.0f}")
            elif topic == "hearing/turn" and (at, body["state"], body["since_us"]) in lines.get(body["line"], []):
                print(f"  {here:+7.0f}  ear    another line, {body['line'][-9:]}: {body['state']}")
            elif topic == "call/pause" and body.get("line") == line:
                told = {k: v for k, v in body.items() if k not in ("line", "until_us", "words", "why")}
                print(f"  {here:+7.0f}  mind   of the pause at {body.get('until_us', 0) / 1000 + lag - last:+.0f}: {json.dumps(told)}")
            elif topic == "call/verdict" and body.get("line") == line:
                print(f"  {here:+7.0f}  mind   for the lamp: {body.get('called', {}).get('open')}, settled {body.get('settled')}")
            elif topic == "hearing/line" and body.get("line") == line:
                print(f"  {here:+7.0f}  words  {'the last' if body.get('final') else 'so far'}, {len((body.get('words') or '').split())} of them")
            elif topic == "voice/state" and topic:
                state = body.get("state")
                if state != getattr(main, "voice", None):
                    print(f"  {here:+7.0f}  voice  {state}")
                main.voice = state


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
