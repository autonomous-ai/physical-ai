#!/usr/bin/env python3
"""kept_in_sight.py FILE... [--day 2026-12-31 --from 07:10 --to 08:10] : while the lamp attends to a thing, is where it is known fresh, does it stay where it is, and does the head keep still?

Since the third head of the thinking (#13196, 30 December) nobody is asked where a thing is while the picture shows the same there: its place is told anew once a second with the newest picture's time, as the body
turns back only by a place at most 8 s old (`placed.rs`, `KEPT`). A place that wanders by the camera's noise would have the head twitch each second. FILE is a bus record, plain or .gz, with mind/state and
body/joint_states. Of a build before it the same numbers are the "before".

FRESH   of the seconds in which it attends to a thing with a place, and the base points within 5 degrees of where it did as that picture was taken: how old the place is. Bar: at most 8 s in 9 of 10
STAYS   of one naming's places that follow each other, with every joint within half a degree as the two pictures were taken: how many are over 4 of 160 points apart. Bar: at most 1 in 100, of 100 and more
STILL   where it points swings 3 degrees and more sideways, or 2.5 up or down, and is back within 1 degree in 3 s: sideways (the base) and up and down (head, shoulder and elbow together, as `head_settle.rs` has it), each by itself, for ten
        minutes on a thing; beside it the same while it attends to none. Bar: at most 1 in ten minutes, both together. Up and down since Look-up (30 December, 15:08): a nod each second passed.
Under ten minutes on a thing with a place nothing is said. How old a place is grows while nothing is said: each stretch is split where it passes 8 s, so that it
doesn't hang on how often the mind speaks (Arena, 30 December, 15:04). Bars set before any run. No model; prints numbers alone."""
import argparse, base64, bisect, datetime, gzip, json, math, statistics, sys

MIND, POSE = "mind/state", "body/joint_states"
GOOD_FOR, LEAST_S, HOLDS_MS = 8_000_000, 600, 3_000
OFF = (3.0, 2.5)          # degrees sideways and up and down: just under what `pai-body` turns and nods for, 40 and 30 counts


def read(names, since=0, until=1 << 60):
    """What the mind said, (Unix ms, body), and how the lamp stood, (Unix ms, degrees by joint)."""
    minds, poses, seen = [], [], set()
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as file:
            for text in file:
                if MIND not in text and POSE not in text:
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic not in (MIND, POSE) or not since <= at <= until:
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
                if topic == MIND and (at, body.get("at_us")) not in seen:
                    seen.add((at, body.get("at_us")))
                    minds.append((at, body))
                elif topic == POSE:
                    poses.append((at, {joint: math.degrees(value) for joint, value in zip(body["name"], body["position"])}))
    return sorted(minds, key=lambda one: one[0]), sorted(poses, key=lambda one: one[0])


def points(pose):
    """Where it points, degrees sideways and up and down."""
    return pose["base_yaw"], pose.get("head_pitch", 0.0) + pose.get("shoulder", 0.0) - pose.get("elbow", 0.0)


def swings(track, off=OFF[0]):
    """How often it goes `off` degrees and more off and is back within 1 in 3 s: `track` is (ms, degrees)."""
    count, n = 0, 0
    while n < len(track):
        at, was = track[n]
        away = back = None
        for later in range(n + 1, len(track)):
            then, now = track[later]
            if then - at > 3_000:
                break
            if away is None and abs(now - was) >= off:
                away = later
            elif away is not None and abs(now - was) <= 1:
                back = later
                break
        count, n = (count + 1, back) if back else (count, n + 1)
    return count


def measure(minds, poses):
    times = [at for at, _ in poses]

    def stood(at):
        n = bisect.bisect_right(times, at) - 1
        return poses[n][1] if n >= 0 and at - times[n] <= 1_000 else None

    ages, turned_away, steps, jumps, moved, on, off = [], 0.0, 0, 0, 0, [], []
    last = None
    for (at, mind), later in zip(minds, [one[0] for one in minds[1:]] + [None]):
        lasts = min((later or at) - at, HOLDS_MS) / 1_000
        attends = mind.get("attends") or {}
        thing = attends.get("to") == "thing" and attends.get("at") is not None
        (on if thing else off).append((at, at + lasts * 1_000))
        if not thing:
            last = None
            continue
        age = (mind["at_us"] - attends["seen_at_us"]) / 1e6
        taken = at - age * 1_000
        now, then = stood(at), stood(taken)
        if now and then and abs(now["base_yaw"] - then["base_yaw"]) > 5:
            turned_away += lasts
        else:
            # In whole microseconds: a tenth of the time to the letter still holds (Arena).
            ages.append((mind["at_us"] - attends["seen_at_us"], round(lasts * 1_000_000)))
        place = (attends["step"], attends["seen_at_us"], attends["at"], then)
        if last and last[0] == place[0] and last[1] != place[1]:
            if last[3] and then and all(abs(then[joint] - last[3].get(joint, 1e9)) <= 0.5 for joint in then):
                steps += 1
                jumps += max(abs(place[2]["x"] - last[2]["x"]) * 160, abs(place[2]["y"] - last[2]["y"]) * 120) > 4
            else:
                moved += 1
        last = place

    def swung(spans):
        """Over spans that touch each other as one."""
        whole = []
        for since, until in spans:
            if whole and since - whole[-1][1] <= 50:
                whole[-1][1] = until
            else:
                whole.append([since, until])
        tracks = [[(at, points(pose)) for at, pose in poses[bisect.bisect_left(times, since):bisect.bisect_right(times, until)] if "base_yaw" in pose] for since, until in whole]
        return [sum(swings([(at, where[way]) for at, where in track], OFF[way]) for track in tracks) for way in (0, 1)], sum(until - since for since, until in whole) / 1_000
    return {"ages": ages, "turned_away": turned_away, "steps": steps, "jumps": jumps, "moved": moved, "on": swung(on), "off": swung(off), "poses": len(poses)}


def older(ages, than_us):
    """For how long the place was older than that, all in whole microseconds: `ages` are (its age as a stretch began, how long the stretch lasts)."""
    return sum(min(lasts, max(0, age + lasts - than_us)) for age, lasts in ages)


def at_share(ages, tenths):
    """The age, in seconds, that it isn't over for so many tenths of the time."""
    whole, least, most = sum(lasts for _, lasts in ages), 0, max((age + lasts for age, lasts in ages), default=0)
    while least < most:
        half = (least + most) // 2
        least, most = (half + 1, most) if 10 * older(ages, half) > (10 - tenths) * whole else (least, half)
    return most / 1_000_000


def show(got):
    faces = sum(lasts for _, lasts in got["ages"])
    seconds = faces / 1_000_000 + got["turned_away"]
    print(f"on a thing with a place: {seconds / 60:.1f} min; of these turned away from where its picture was taken: {got['turned_away'] / 60:.1f}")
    if not got["poses"]:
        print("no body/joint_states in it: whether the head kept still can't be told")
    if seconds < LEAST_S:
        print("TOO FEW")
        return "TOO FEW"
    late = older(got["ages"], GOOD_FOR)
    print(f"how old the place is: the middle {at_share(got['ages'], 5):.1f} s, nine in ten {at_share(got['ages'], 9):.1f}, the oldest {max((age + lasts for age, lasts in got['ages']), default=0) / 1_000_000:.0f}; over 8 s in {late / max(faces, 1) * 100:.0f} of 100 of the time")
    print(f"places that follow each other with the lamp standing still: {got['steps']}, over 4 points apart {got['jumps']}; left out, as it moved between the two pictures: {got['moved']}")
    rate = {}
    for name, ((sideways, up_and_down), seconds) in (("on a thing", got["on"]), ("on none", got["off"])):
        rate[name] = (sideways + up_and_down) / max(seconds, 1e-9) * 600
        print(f"swings and is back, {name}, {seconds / 60:.1f} min: sideways {sideways}, up and down {up_and_down}; {rate[name]:.1f} in ten minutes")
    says = [f"FRESH {'holds' if faces and 10 * late <= faces else 'MISSED'}", f"STAYS {'too few' if got['steps'] < 100 else 'holds' if got['jumps'] * 100 <= got['steps'] else 'MISSED'}",
            f"STILL {'not known' if not got['poses'] else 'holds' if rate['on a thing'] <= 1 else 'MISSED'}"]
    print(" · ".join(says))
    return " · ".join(says)


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--day")
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="23:59")
    asks.add_argument("files", nargs="+")
    args = asks.parse_args()
    zone = datetime.timezone(datetime.timedelta(hours=7))
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day}T{clock}:00").replace(tzinfo=zone).timestamp() * 1_000)
    show(measure(*read(args.files, *((ms(args.begins), ms(args.ends)) if args.day else ()))))


if __name__ == "__main__":
    main()
