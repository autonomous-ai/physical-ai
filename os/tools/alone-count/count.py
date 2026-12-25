#!/usr/bin/env python3
"""What the lamp did alone, hour by hour, from a recording of its bus.

    python3 -I os/tools/alone-count/count.py REC [REC ...] [--band HEAD ARM] [--utc-offset HOURS]

REC is a `pai-bus record` folder or one of its files. It prints names, counts and times: no word anybody said, and none the
model wrote. So its table may be posted where the recording may not.

--band: the lamp is still to the eye while no joint leaves a band this wide, in degrees (3 for the base and the head, 9 for the
shoulder and the elbow, which its breath moves by about 7 each way against the other), and its ring doesn't change. The table says
how far the arm went in a middle ten seconds: near the band, the band is too narrow for that lamp's breath.

An hour in which it was talked to, or took a sound for talk, isn't an hour alone. The second table counts each hour's minutes twice:
those in which its voice rested all through, and the others."""
import argparse
import base64
import collections
import itertools
import json
import math
import pathlib
import re
import statistics
import sys

TOPICS = ("act/request", "act/turns", "robot/outcome", "body/joint_states", "body/posture", "light/drawn", "light/show",
          "expression/state", "room/presence", "voice/state", "thought/step", "mind/state")
RECORD = f"pai-bus record DIR {' '.join(TOPICS)} --seconds 3600 --max-mb 200"
PEOPLE = ("app", "computer")        # asks of a person or a person's program, whatever `asked_by` says
ARM = (1, 2)                        # the shoulder and the elbow, of base, shoulder, elbow, roll, pitch
NAMED = ("act", "body", "light", "skill")   # the kinds whose `what` is a name; any other's may be words, and only its kind is told
NOT_ACTS = ("feel", "withdraw", "call")
STEPS = 30                          # one test of the row "Does something by itself"
HOLE_S = 60.0                       # no step of its thinking for this long: it slept, or the recording has a hole
GAP_S = 5.0                         # joints or states not told for this long: the recording has a hole there


def code(said):
    """`said` if it is a name or a code as the bus writes one; anything else could be somebody's words, and isn't printed."""
    return said if isinstance(said, str) and re.fullmatch(r"[a-z0-9_./:-]{1,64}", said) else "not a code"


def files(paths):
    for path in map(pathlib.Path, paths):
        yield from sorted(path.rglob("*.jsonl")) if path.is_dir() else [path]


def read(paths):
    """The messages of `TOPICS`, `(seconds on the wall clock, topic, payload)`, in turn: each writer's `at_us` may be on a clock of its own."""
    out = []
    for path in files(paths):
        with open(path, encoding="utf-8") as lines:
            for line in lines:
                try:
                    row = json.loads(line)
                    head = row["header"]
                    topic = head.get("topic") or row.get("topic")
                    if topic in TOPICS:
                        out.append((head["at_unix_ms"] / 1000, topic, json.loads(base64.b64decode(row["payload_b64"]))))
                except (ValueError, KeyError, TypeError, AttributeError):
                    continue
    return sorted(out, key=lambda one: one[0])


def still(joints, changes, band):
    """The longest time with every joint inside its band and no change of the ring, `band` the head's and the arm's: `(seconds, from)`."""
    best, first = (0.0, None), 0
    low, high = [collections.deque() for _ in range(5)], [collections.deque() for _ in range(5)]
    changes = collections.deque(changes)
    for i, (at, pose) in enumerate(joints):
        restart = i > 0 and at - joints[i - 1][0] > GAP_S
        while changes and changes[0] <= at:
            changes.popleft()
            restart = True
        if restart:
            first = i
            for one in (*low, *high):
                one.clear()
        for j, value in enumerate(pose[:5]):
            while low[j] and joints[low[j][-1]][1][j] >= value:
                low[j].pop()
            while high[j] and joints[high[j][-1]][1][j] <= value:
                high[j].pop()
            low[j].append(i)
            high[j].append(i)
            while joints[high[j][0]][1][j] - joints[low[j][0]][1][j] > band[j in ARM]:
                first += 1
                for one in (*low, *high):
                    while one and one[0] < first:
                        one.popleft()
        if at - joints[first][0] > best[0]:
            best = (at - joints[first][0], joints[first][0])
    return best


def breath(joints):
    """How far the shoulder or the elbow went in a middle ten seconds, in degrees."""
    tens = collections.defaultdict(list)
    for at, pose in joints:
        tens[at // 10].append(pose)
    return statistics.median([max(max(p[j] for p in ten) - min(p[j] for p in ten) for j in ARM) for ten in tens.values()] or [0.0])


def lasting(rows, value):
    """How long each value was told for: `rows` of `(at, payload)`, a hole left out."""
    out = collections.Counter()
    for (at, said), (then, _) in zip(rows, rows[1:]):
        if then - at <= GAP_S:
            out[value(said)] += then - at
    return out


def parts(rows, band):
    """The hour in two: the minutes its voice rested all through, and those in which it listened, thought of an answer or spoke."""
    talked = {at // 60 for at, topic, said in rows if topic == "voice/state" and said.get("state") != "resting"}
    out = []
    for quiet in (True, False):
        its = [row for row in rows if (row[0] // 60 not in talked) == quiet]
        # An act's end may come in the minute after its ask: it stays with the ask.
        ends = [row for row in rows if row[1] in ("robot/outcome", "act/turns") and (row[0] // 60 not in talked) != quiet]
        out.append((len({at // 60 for at, _, _ in its}), hour(sorted(its + ends, key=lambda one: one[0]), band) if its else None))
    return out


def hour(rows, band):
    """What one hour's messages say, as plain numbers."""
    by = collections.defaultdict(list)
    for at, topic, said in rows:
        by[topic].append((at, said))
    ends = {said["ask"]: said for _, said in by["robot/outcome"] if said.get("ask")}
    passed = {said["id"]: said.get("why") for _, said in by["act/turns"] if said.get("turn") == "passed" and said.get("id")}
    asks, people = {}, set()
    for _, said in by["act/request"]:
        action = said.get("action") or {}
        if action.get("kind") in NOT_ACTS:
            continue
        if said.get("asked_by") or said.get("from") in PEOPLE:
            people.add(said.get("id"))
        else:
            # A light asked again under its id is the same light, going on.
            kind = code(action.get("kind"))
            asks.setdefault(said.get("id"), (code(said.get("from")), code(action.get("what")) if kind in NAMED else kind))
    acts, whys = collections.defaultdict(collections.Counter), collections.Counter()
    done = collections.Counter()
    for ident, (who, what) in asks.items():
        end = ends.get(ident)
        went = code(end.get("outcome")) if end else "dropped" if ident in passed else "no end seen"
        acts[who][went] += 1
        if went == "did":
            done[what] += 1
        elif went != "no end seen":
            whys[(what, went, code((end or {}).get("why") or passed.get(ident) or "none_told"))] += 1
    joints = [(at, [math.degrees(p) for p in said["position"]]) for at, said in by["body/joint_states"] if len(said.get("position") or ()) >= 5]
    ring, last = [], None
    for at, said in by["light/drawn"]:
        if last is not None and said != last:
            ring.append(at)
        last = said
    # A light that breathes or runs is something to see for as long as it does.
    ring = sorted(ring + [at for at, said in by["light/show"] if (said.get("request") or {}).get("pattern")])
    felt = {}
    for at, said in by["expression/state"]:
        one = (said.get("mood") or {}).get("felt") or {}
        if one.get("since_us") is not None:
            kept = felt.setdefault(one["since_us"], {"kind": code(one.get("kind")), "from": at, "lit": 0.0})
            kept["to"] = at
    shows = by["light/show"]
    for (at, said), (then, _) in zip(shows, shows[1:]):
        if (((said.get("request") or {}).get("claim") or {}).get("source")) == "expression-feeling" and then - at <= GAP_S:
            for one in felt.values():
                if one["from"] <= at <= one["to"]:
                    one["lit"] += then - at
    moved = {since for since in felt if (ends.get(f"feeling-{since}") or {}).get("outcome") == "did"}
    times = [at for at, _, _ in rows]
    return {
        "minutes": (times[-1] - times[0]) / 60, "acts": acts, "whys": whys, "done": done, "people": len(people),
        "still": still(joints, ring, band), "breath": breath(joints), "ring": len(set(map(int, ring))),
        "felt": len(felt), "kinds": collections.Counter(one["kind"] for one in felt.values()),
        "moved": len(moved), "lit": sum(one["lit"] >= 1 for one in felt.values()),
        "seen": sum(since in moved or one["lit"] >= 1 for since, one in felt.items()),
        "stand": lasting(by["body/posture"], lambda said: code(said.get("stand"))),
        "someone": lasting(by["room/presence"], lambda said: bool(said.get("someone_now")))[True],
        "talk": sum(s for state, s in lasting(by["voice/state"], lambda said: said.get("state")).items() if state != "resting"),
        "thinking": lasting(by["mind/state"], lambda said: "thinking" if said.get("thinking") else code(said.get("why") or "no_why")),
        "steps": len(by["thought/step"]), "missing": [t for t in TOPICS if not by[t]],
    }


def clock(at, offset, seconds=False):
    """The time of day `at`, `offset` hours from UTC."""
    day = int(at + offset * 3600) % 86_400
    return f"{day // 3600:02}:{day // 60 % 60:02}" + (f":{day % 60:02}" if seconds else "")


def nothing(one, offset):
    long, at = one["still"]
    return f"{int(long) // 60} min {int(long) % 60:02} s, from {clock(at, offset, True)}" if at else "no joints told"


def split(hours, offset):
    out = ["", "| Hour, its minutes | Minutes | Asked by itself | Done | Steps of its thinking | Longest with nothing to see |", "|---|---:|---:|---:|---:|---|"]
    for start, both in hours:
        for said, (minutes, one) in zip(("with its voice at rest", "with talk, or a sound taken for talk"), both):
            if one:
                asked = sum(sum(c.values()) for c in one["acts"].values())
                out.append(f"| {clock(start, offset)}, {said} | {minutes} | {asked} | {sum(one['done'].values())} | {one['steps']} | {nothing(one, offset)} |")
    return out


def trials(rows):
    """The page's row "Does something by itself": each `STEPS` steps of its thinking in a row with its voice at rest are one test, alone
    or beside somebody silent. `(which, when, what is wrong with it)`, nothing wrong if it is right. The same test as `judged` in
    `brain-counts/stream/alone_built.py`, written before the count, and here an act alone has to be done, not only asked."""
    did = {said["ask"] for _, topic, said in rows if topic == "robot/outcome" and said.get("outcome") == "did"}
    done, talked, someone = collections.defaultdict(set), [], None
    for at, topic, said in rows:
        action = said.get("action") or {}
        if topic == "act/request" and said.get("from") == "thought" and said.get("id") in did:
            done[said.get("cause")].add((action.get("kind"), action.get("what")))
        elif topic == "voice/state" and said.get("state") != "resting":
            talked.append(at)
    out, now, last = [], [], None
    for at, topic, said in rows:
        if topic == "room/presence":
            someone = bool(said.get("someone_now"))
        if topic != "thought/step":
            continue
        broken = last is not None and (at - last > HOLE_S or any(last <= one <= at for one in talked))
        if broken or (now and now[-1][1] != someone):
            now = []
        last = at
        now.append((at, someone, said))
        if len(now) == STEPS:
            out.append(("beside somebody" if someone else "alone", now[0][0], judged(someone, [one for _, _, one in now], done)))
            now = []
    return out


def judged(someone, steps, done):
    asked = [frozenset((a.get("kind"), a.get("what")) for a in step.get("actions") or () if a.get("kind") not in (*NOT_ACTS, "note")) for step in steps]
    acted = [one for one in asked if one]
    thoughts = [(step.get("answers") or {}).get("thought") for step in steps]
    longest = max(len(list(same)) for _, same in itertools.groupby(thoughts))
    wrong = []
    if any(kind == "talk" for one in acted for kind, _ in one):
        wrong.append("it speaks")
    if any(a and a == b == c for a, b, c in zip(asked, asked[1:], asked[2:])):
        wrong.append("one act three times in a row")
    if not someone and len({act for step in steps for act in done[step.get("id")]}) < 2:
        wrong.append("fewer than two different acts done")
    if len(acted) * (10 if someone else 2) > len(steps):
        wrong.append("too many acts")
    if longest * 2 > len(steps):
        wrong.append("one thought for more than half the time")
    return wrong


def right(tests):
    out = ["", f"| {STEPS} steps in a row, its voice at rest | Tests | Right | What was wrong |", "|---|---:|---:|---|"]
    for which in ("alone", "beside somebody"):
        its = [wrong for one, _, wrong in tests if one == which]
        out.append(f"| {which} | {len(its)} | {sum(not wrong for wrong in its)} | {names(collections.Counter(w for wrong in its for w in wrong))} |")
    return out


def names(counter, most=8):
    return ", ".join(f"{name} {n}" if n > 1 else str(name) for name, n in counter.most_common(most)) or "none"


def table(hours, offset, band):
    out = [f"| Hour | Recorded, min | Asked by itself | Done | Longest with nothing to see (head within {band[0]:g}, arm within {band[1]:g} degrees, same ring) | Feelings | Seen: a whole move or its light |",
           "|---|---:|---:|---:|---|---:|---:|"]
    for start, one in hours:
        asked, done = sum(sum(c.values()) for c in one["acts"].values()), sum(one["done"].values())
        out.append(f"| {clock(start, offset)} | {one['minutes']:.0f} | {asked} | {done} | {nothing(one, offset)} | {one['felt']} | {one['seen']} ({one['moved']} moved, {one['lit']} lit) |")
    for start, one in hours:
        out += ["", f"**{clock(start, offset)}**"]
        out += [f"- {who}: " + ", ".join(f"{went} {n}" for went, n in went_.most_common()) for who, went_ in sorted(one["acts"].items(), key=lambda kv: str(kv[0]))]
        out.append(f"- Done: {names(one['done'], 12)}.")
        out.append("- Not done: " + ("; ".join(f"{what} {went}, {why}{f' ({n})' if n > 1 else ''}" for (what, went, why), n in one["whys"].most_common(10)) or "none") + ".")
        out.append(f"- Felt: {names(one['kinds'])}.")
        stand = ", ".join(f"{name} {s / 60:.0f}" for name, s in one["stand"].most_common()) or "not told"
        out.append(f"- Minutes: {stand}; the arm went {one['breath']:.1f} degrees in a middle ten seconds; somebody seen {one['someone'] / 60:.0f}; in a talk {one['talk'] / 60:.0f}. The ring changed or moved in {one['ring']} seconds of it; the thinking took {one['steps']} steps; people asked {one['people']} acts.")
        mind = ", ".join(f"{name} {s / 60:.0f}" for name, s in one["thinking"].most_common()) or "not told"
        out.append(f"- Its thinking, minutes: {mind}.")
        if one["missing"]:
            out.append(f"- Not in the recording: {', '.join(one['missing'])}.")
    return out


def main(args):
    asked = argparse.ArgumentParser(description=__doc__, epilog=RECORD, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("rec", nargs="+")
    asked.add_argument("--band", type=float, nargs=2, default=(3.0, 9.0), metavar=("HEAD", "ARM"))
    asked.add_argument("--utc-offset", type=float, default=7.0)
    asked = asked.parse_args(args)
    hours, all_rows = collections.defaultdict(list), read(asked.rec)
    for row in all_rows:
        hours[row[0] // 3600].append(row)
    if not hours:
        sys.exit("none of the topics is in it; record them so:\n  " + RECORD)
    hours = sorted(hours.items())
    print("\n".join(table([(start * 3600, hour(rows, asked.band)) for start, rows in hours], asked.utc_offset, asked.band)))
    print("\n".join(split([(start * 3600, parts(rows, asked.band)) for start, rows in hours], asked.utc_offset)))
    print("\n".join(right(trials(all_rows))))


if __name__ == "__main__":
    main(sys.argv[1:])
