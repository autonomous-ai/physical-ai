"""Twelve departures on one build, arranged separately from the ordinary day.

On a laptop with its clock set, run python3 -B exits.py --guide [--three].
Keep the second lamp off. Stay over a metre away, without touching the lamp.
Use the displayed start (ICT) and the same --three option to read the recording:
    python3 -B exits.py --start 2026-12-30T20:00:00 --three BUS...
Only humans/faces/tracked and world/state are needed. No names or images.

The P10 measure is world_true's, over the whole window, including extra exits.
For each of the twelve prompts show the first qualifying last-face exit after
the prompt and before the next arrival cue. Missing observations never become
a success. This schedule check is separate from P10. A recorded departure can
be a bystander. Keep the room clear. Discard an interrupted guide as incomplete.
"""
import argparse
import bisect
import collections
import datetime
import pathlib
import time

import world_true as world

EYES = "humans/faces/tracked"
LEFT = "who has left"
ZONE = world.page_lines.ZONE


def schedule(three):
    """Mirror PM's two sheets on #13196, 8207612907 and 8208508825."""
    yield 15, "Please all move out of sight.", False
    for n in range(1, 13):
        cue = f"{n}/12. A, come and sit down"
        cue += " from the other side." if n in (4, 8, 11) else "."
        yield 12 if three else 20, cue + " Look over now and then.", False
        if three:
            yield 13, "B and C, sit beside A.", False
            yield 9, "B and C, move out of sight. A, stay.", False
        yield 70, "A, leave too. Everyone stay out of sight. Keep the way clear.", True


def guide(three):
    start = datetime.datetime.now(ZONE)
    clock = time.monotonic()
    print("Start (ICT)", start.isoformat(timespec="milliseconds"))
    for seconds, cue, _ in schedule(three):
        clock += seconds
        print(cue, f"({seconds} s)", flush=True)
        delay = clock - time.monotonic()
        if delay <= 0:
            raise SystemExit("Interrupted guide. Discard this run.")
        time.sleep(delay)
    print("Done.")


def report(start, three, rows):
    looks, states = [], []
    for topic, at, body in rows:
        if topic == EYES and isinstance(body.get("faces"), list):
            looks.append((at, {"faces": body["faces"]}))
        elif topic == world.WORLD and type(body.get("people_in_view")) is int:
            states.append((at, {"people_in_view": body["people_in_view"]}))
    for seq in (looks, states):
        seq.sort(key=lambda pair: pair[0])
    groups = world.stretches([(at, world.faces(body)) for at, body in looks])[LEFT]
    todo = [(at, at, test) for kind, at, test in world.cases(collections.defaultdict(list, {EYES: looks}))
            if kind == LEFT]
    scored = world.held(todo, states)
    occasions = len({bisect.bisect_right(groups, at) for at in scored})
    right = sum(delay is not None and delay <= world.HALF for delays in scored.values() for delay in delays)
    total = sum(map(len, scored.values()))
    print(f"Arranged P10, last face gone. {right}/{total} in 500 ms, {occasions} occasions, "
          f"{len(todo) - total} exits unscored. Minimum 10 occasions and 90% of cases on time.")
    at = start
    results = []
    for seconds, _, departure in schedule(three):
        end = at + seconds * 1000
        if departure:
            first = next((t for t, _, _ in todo if at <= t < end), None)
            if first is None:
                result = "no qualifying exit"
            elif first not in scored:
                result = "unscored"
            else:
                delay = scored[first][0]
                result = "no match" if delay is None else f"{delay} ms"
            results.append(result)
        at = end
    print("Twelve cues in order (separate check) —", ", ".join(results))
    return right, total, occasions, results


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--guide", action="store_true")
    mode.add_argument("--start", type=datetime.datetime.fromisoformat)
    parser.add_argument("--three", action="store_true")
    parser.add_argument("bus", nargs="*", type=pathlib.Path)
    args = parser.parse_args()
    if args.guide:
        if args.bus:
            parser.error("Use --start with recordings.")
        return guide(args.three)
    if not args.bus:
        parser.error("Provide the recorded bus files.")
    when = args.start if args.start.tzinfo else args.start.replace(tzinfo=ZONE)
    start = round(when.timestamp() * 1000)
    end = start + sum(seconds for seconds, _, _ in schedule(args.three)) * 1000
    report(start, args.three, world.read(args.bus, start, end, (EYES, world.WORLD)))


if __name__ == "__main__":
    main()
