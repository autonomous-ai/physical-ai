#!/usr/bin/env python3
"""how_it_stood.py FILE... [--day 2026-12-30 --from 06:05 --to 07:05] : one known voice had two numbers of its own (print 4005, A and B). Did the lamp stand otherwise as it gave the one and the other?

Its microphones are in its head. Turned away or low, it hears the same voice otherwise, and what makes a voice's print may take that for somebody new. FILE as `its_numbers.py` reads it, with hearing/line and
body/joint_states. For each line of the other lamp with number A or B the pose nearest to its middle, at most 2 s away: each joint in degrees, the middle for A and for B.

Is that more than chance? Lines behind each other share both the pose and the number, so names can't simply be shuffled: they are pushed along the row of lines as they came, by one, by two and so on round, which
keeps every run as long as it was. The measure is the joint whose middles lie furthest apart, against how much that joint moves at all. Bar, set before any run:
  GOES WITH HOW IT STOOD   at most 1 in 20 of the pushes gives as much
  NOT SHOWN                more. That it isn't so can't be said by this
  TOO FEW                  under eight lines of either with a pose
No model; prints degrees and counts, no word, no time."""
import argparse, base64, bisect, collections, datetime, gzip, json, math, statistics, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import the_other_lamp as echo

POSE, NEAR_MS, LEAST = "body/joint_states", 2_000, 8


def read(names, since=0, until=1 << 60):
    """The other lamp's numbered lines as they came: (Unix ms of the middle, number); and the poses."""
    lines, right, poses, joints = {}, {}, [], None
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as file:
            for text in file:
                if echo.LINE not in text and POSE not in text:
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic not in (echo.LINE, POSE) or not since <= at <= until:
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
                if topic == POSE:
                    joints = body["name"]
                    poses.append((at, [math.degrees(value) for value in body["position"]]))
                    continue
                right.update({other["of"]: other.get("voice") for other in body.get("voices") or []})
                sound = body.get("sound") or {}
                if body.get("final") and body.get("words") and sound.get("for_ms"):
                    line = lines.setdefault(body["line"], {"voice": None, "at": at - sound["for_ms"] / 2})
                    line.update(ms=sound["for_ms"], whose=echo.whose(body["words"]))
                    if sound.get("voice") is not None:
                        line["voice"] = sound["voice"]
    for name, voice in right.items():
        if name in lines:
            lines[name]["voice"] = voice
    its = [(line["at"], line["voice"]) for line in lines.values() if line["whose"] == "its" and line["ms"] >= echo.LONG_MS and line["voice"] is not None]
    return sorted(its), sorted(poses, key=lambda pose: pose[0]), joints


def furthest(row, moves):
    """Over the joints the distance of the two middles, against how much the joint moves."""
    a, b = ([pose for name, pose in row if name == which] for which in "AB")
    return max(abs(statistics.median(pose[n] for pose in a) - statistics.median(pose[n] for pose in b)) / moves[n] for n in range(len(moves)))


def show(its, poses, joints):
    common = [voice for voice, _ in collections.Counter(voice for _, voice in its).most_common(2)]
    times, row = [at for at, _ in poses], []
    for at, voice in its:
        here = min(poses[max(0, (n := bisect.bisect_left(times, at)) - 1):n + 1], key=lambda pose: abs(pose[0] - at), default=None)
        if voice in common and here and abs(here[0] - at) <= NEAR_MS:
            row.append(("AB"[common.index(voice)], here[1]))
    many = collections.Counter(name for name, _ in row)
    print(f"lines of the other lamp with a pose: A {many['A']}, B {many['B']}")
    if min(many["A"], many["B"]) < LEAST:
        print("TOO FEW")
        return "TOO FEW"
    print("\n| joint, degrees | A, middle | B, middle | from, to of all |\n|---|---:|---:|---:|")
    of = lambda which, n: [pose[n] for name, pose in row if name == which]
    for n, joint in enumerate(joints):
        print(f"| {joint} | {statistics.median(of('A', n)):.0f} | {statistics.median(of('B', n)):.0f} | {min(pose[n] for _, pose in row):.0f} to {max(pose[n] for _, pose in row):.0f} |")
    # A joint that hardly moves says nothing by a tenth of a degree.
    moves = [max(1.0, statistics.pstdev(pose[n] for _, pose in row)) for n in range(len(joints))]
    seen, names = furthest(row, moves), [name for name, _ in row]
    pushed = [furthest([(name, pose) for name, (_, pose) in zip(names[by:] + names[:by], row)], moves) for by in range(len(row))]
    as_much = sum(one >= seen - 1e-9 for one in pushed)
    says = "GOES WITH HOW IT STOOD" if as_much * 20 <= len(pushed) else "NOT SHOWN"
    print(f"\nas much by pushing the names along: {as_much} of {len(pushed)}, the row as it is among them: {says}")
    return says


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("files", nargs="+")
    asks.add_argument("--day"), asks.add_argument("--from", dest="since", default="00:00"), asks.add_argument("--to", dest="until", default="23:59")
    args = asks.parse_args()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day} {clock}").replace(tzinfo=echo.ZONE).timestamp() * 1_000)
    its, poses, joints = read(args.files, ms(args.since), ms(args.until)) if args.day else read(args.files)
    if not poses:
        raise SystemExit("no body/joint_states in it, so it can't be told how it stood")
    show(its, poses, joints)


if __name__ == "__main__":
    main()
