#!/usr/bin/env python3
"""How far and how fast does the lamp move for somebody at the next desk, and who asked for it? `restless.py` counts how often. No model is asked, nothing is written.

    python3 -B -I how_big.py --from 10:00 --to 10:30 [--day YYYY-MM-DD] [--times] FILE_OR_FOLDER...
    python3 -B -I how_big.py --test

FILE: as for `restless.py`, with `body/joint_states` in it. It prints centimetres, counts and times of day, and the names of the lamp's own acts: no word, no id.

- **What is measured** is one point: the front of the head, 8 cm ahead of its last joint (my choice, about its rim; the CAD has the head's middle at 4). So a head that only turns
  counts too. Its place comes from the five joints and the arm's lengths the body itself goes by (`lean-first-software.json`). *From the drawings, not measured on a lamp.*
- **A move** is what `living-score/idle.py` takes for one: more than the breath. *Size:* the farthest from where it began. *Way:* all it went, there and back.
  *Speed:* the fastest over 0.3 s. Seen from 1.5 m, 5 cm are 2 degrees, a thumb's width at arm's length.
- **Who asked,** as `restless.py` has it, for each tenth of a second: the last begun of what was going on, or had ended less than a second before. A move is his who has most of its
  way. *Nobody told:* nothing on the bus says why. A hand that moves the lamp is among those, and so is its slow drift.
- **What the body said meanwhile** (`body/now`), for each of nobody's moves of 5 cm or more: it stood up or folded; another's move played, the voice's or an app's; the head followed a thing
  or a face (`body/gaze_command`, `pai-attention`'s); it was on its way into its
  seat, as it is after whatever took it out of it; or it sat in its seat, and then nothing on the bus says why. *That it was on its way is what the body says, not a proof that this was the move.*
- **The nod can be missing** (Peter-actor, 28 December): the head's own goal stands still by the count, whatever plays, and the act is told as whole. So it says for how long its goal stood still for 10 s or
  more, and which moves played wholly in that time: those that moved the lamp went without a nod, and in the time of others nothing moved. Where something else moved the lamp farther just then, whether the act could be seen isn't known. At rest alone a still goal is no fault: a head held where it stopped doesn't breathe (`body.md`).
- **Still minutes,** by the joints: no unasked move of 5 cm or more went on in it. By where people were for most of that minute, as `restless.py` has it from `world/state`; a minute with joints for less
  than half of it is left out. What a person asked for leaves a minute still.

**Bars, written before any run.** My first guess at a calm colleague, for an hour, of what nobody asked for; somebody who sat beside it has the last word.
- 5 cm or more: at most 12 times · 15 cm or more: at most 2 times · faster than 30 cm a second: at most 4 times · all together at most 3 m
- **Thoughts a minute** (`thought/step`), beside the joints' time: a lamp that thinks less often moves less, and that's no calm (the PM, 30 December).
- **A second lamp in the room** (30 December): its trouble sentences are told by hear-m2's measure of the words, for sorting a count alone and never for the lamp. The unasked moves within 15 s of one of them,
  before it or behind, are taken out with their time, and what's left is told beside the whole.
- **Up and down:** the moves of 5 cm or more during most of which the lamp rose or folded, by `world/state`, and who had asked. They are the largest an empty room sees.
- **How it stood,** by `restless.py`: a lamp that lies folded is calm for another reason, so the hours standing are the ones to hold against each other. Since 29 December, 17:00, a look up
  at a call that was for the lamp is asked for here too, as in `restless.py`.
- *Since 28 December, 20:50 (the PM's row 3, for 30 December):* the 12 an hour are to be reached, and of the minutes with nobody there a larger share is still than of those with people"""
import argparse, collections, datetime, importlib.util, json, math, os, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]


def load(path):
    found = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(found)
    found.loader.exec_module(module)
    return module


restless, idle = load(HERE / "restless.py"), load(OS / "tools/living-score/idle.py")
JOINTS = "body/joint_states"
FRONT_M, SPEED_S, AFTER_S, HELD_S = 0.08, 0.3, 1.0, 10
SEEN_CM, BIG_CM, QUICK = 5, 15, 30
BARS = {"seen": 12, "big": 2, "quick": 4, "metres": 3}
UNTOLD = "nobody told"
LINKS = json.loads((OS / "deploy/lamp-4ace/lean-first-software.json").read_text(encoding="utf-8"))["links"]


def product(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def on(turn, point):
    return [sum(turn[i][k] * point[k] for k in range(3)) for i in range(3)]


def about(axis, angle):
    (x, y, z), c, s = axis, math.cos(angle), math.sin(angle)
    d = 1 - c
    return [[c + x * x * d, x * y * d - z * s, x * z * d + y * s], [y * x * d + z * s, c + y * y * d, y * z * d - x * s], [z * x * d - y * s, z * y * d + x * s, c + z * z * d]]


def set_in(link):
    roll, pitch, yaw = link["rpy_rad"]
    return product(product(about((0, 0, 1), yaw), about((0, 1, 0), pitch)), about((1, 0, 0), roll))


SET_IN = [set_in(link) for link in LINKS]
AT = [idle.JOINTS.index(link["joint"]) for link in LINKS]


def front(counts):
    """Where the front of the head is, in cm, and which way it looks. `counts` as `idle.py` has them: from each servo's middle, in its order of joints."""
    turn, place = [[1, 0, 0], [0, 1, 0], [0, 0, 1]], [0, 0, 0]
    for link, own, at in zip(LINKS, SET_IN, AT):
        place = [a + b for a, b in zip(place, on(turn, link["origin_m"]))]
        turn = product(product(turn, own), about(link["axis"], counts[at] / idle.COUNTS_A_RADIAN - link["angle_zero_rad"]))
    ahead = [row[0] for row in turn]
    return [100 * (a + FRONT_M * b) for a, b in zip(place, ahead)], ahead


def joints(found):
    """What `body/joint_states` said, as `idle.read` gives it."""
    out = []
    for at, topic, body in found:
        if topic == JOINTS:
            where = dict(zip(body.get("name") or [], body.get("position") or []))
            if all(isinstance(where.get(name), (int, float)) for name in idle.JOINTS):
                out.append((at / 1000, [where[name] * idle.COUNTS_A_RADIAN for name in idle.JOINTS]))
    return out


def held(found):
    """Each time the goal of the head's nod stood still for `HELD_S` or more: [(ms, ms, how far off its goal the head stood, in counts, the middle)]. None where the goals aren't told."""
    out, goal, since, last, off = [], None, None, None, []
    for at, topic, body in found:
        if topic != JOINTS:
            continue
        names = body.get("name") or []
        now, is_at = (dict(zip(names, body.get(key) or [])).get("head_pitch") for key in ("commanded", "position"))
        if now is None:
            continue
        if goal is None or round((now - goal) * idle.COUNTS_A_RADIAN) or at - last > 1000 * idle.GAP_S:
            if goal is not None:
                out.append((since, last, share(off, .5)))
            goal, since, off = now, at, []
        last = at
        if is_at is not None:
            off.append(abs(is_at - now) * idle.COUNTS_A_RADIAN)
    if goal is None:
        return None
    return [one for one in [*out, (since, last, share(off, .5))] if one[1] - one[0] >= 1000 * HELD_S]


BODY, GAZE = "body/now", "body/gaze_command"
ASKED = (restless.PERSON, restless.ANSWER, restless.CALL)
SAID = ("stood up", "folded", "played another's move", "an ask or a reflex played", "followed a thing", "followed a face", "on its way into its seat", "sat in its seat", "not known")


def meanwhile(found, moves):
    """For each move of `SEEN_CM` or more that nobody told: (s, what `body/now` said for the longest part of it, of `SAID`, or what `pai-attention` had the head follow in it; the joint that turned farthest)."""
    follows = [(at / 1000, SAID[4] if body.get("thing") else SAID[5]) for at, topic, body in found if topic == GAZE and (body.get("thing") or body.get("face") and not body.get("let_go"))]
    said, turned, out = [(at / 1000, body) for at, topic, body in found if topic == BODY], joints(found), []
    for at, by, _, size, _, _, took in moves:
        if by != UNTOLD or size < SEEN_CM:
            continue
        # It is said on a change and once a second, and is good for three: the last before the move, and all in it. What held longest stands.
        its, held_s = [one for one in said if at - 3 <= one[0] <= at][-1:] + [one for one in said if at < one[0] <= at + took], collections.Counter()
        for (since, body), (until, _) in zip(its, [*its[1:], (at + took, None)]):
            what = ({"rising": SAID[0], "folding": SAID[1]}.get(body.get("stand_motion")) or (SAID[2] if body.get("other") else SAID[3] if body.get("ask") or body.get("reflex")
                    else SAID[7] if body.get("sits_since_us") else SAID[6]))
            held_s[what] += min(until, since + 3) - max(since, at)
        # The body names no ask for that. Rising, folding and what was asked of it come before it.
        follow = collections.Counter(what for when, what in follows if at - 1 <= when <= at + took).most_common(1)
        if follow and (held_s.most_common(1) or [(SAID[-1], 0)])[0][0] in SAID[6:]:
            held_s = collections.Counter({follow[0][0]: 1})
        where = [counts for when, counts in turned if at <= when <= at + took]
        far = [max(one) - min(one) for one in zip(*where)]
        out.append((at, held_s.most_common(1)[0][0] if held_s else SAID[-1], idle.JOINTS[far.index(max(far))] if far else "no joint"))
    return out


TROUBLE = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())


def second_lamps(words):
    """Whether a line is one of the other lamp's trouble sentences, by its words (hear-m2's `their_lines.py`, as Quiet 2's `calm.py` has it)."""
    said = re.findall(r"[a-z']+", (words or "").lower())
    return bool(said) and sum(word in TROUBLE for word in said) / len(said) >= 0.75 and bool({"sorry", "again", "slow", "answer", "thoughts", "ask"} & set(said))


def without_second(found, moves, seconds):
    """(how many lines were the second lamp's, the hours of joints more than 15 s from any of them, the unasked moves of `SEEN_CM` or more that began in these)"""
    its = sorted({at // 1000 for at, topic, body in found if topic == "hearing/line" and body.get("final") and second_lamps(body.get("words"))})
    near = {s for at in its for s in range(at - 15, at + 16)}
    joined = {at // 1000 for at, topic, _ in found if topic == JOINTS}
    left = [one for one in moves if one[1] not in ASKED and one[3] >= SEEN_CM and int(one[0]) not in near]
    return len(its), (seconds - len(joined & near)) / 3600, len(left)


def names():
    """`restless.py`'s, and every name that stands in the programs that move the lamp: no other is printed."""
    found = restless.ours()
    for part in ("body", "act", "attention", "msgs"):
        for path in (restless.REPO / "os/crates" / part / "src").rglob("*.rs"):
            found |= set(re.findall(r'"([a-z][a-z0-9_]{2,40})"', path.read_text(encoding="utf-8")))
    return found


def up_and_down(found, moves):
    """[(s, "stood up" or "folded", who asked)] of the moves of `SEEN_CM` or more in half of whose time or more the world said that it rose or folded."""
    told, out = [(at / 1000, body) for at, topic, body in found if topic == "stand"], []
    for start, by, _, size, _, _, took in moves:
        if size < SEEN_CM:
            continue
        its = collections.Counter(stand for at, stand in told if start <= at <= start + took + 1)
        for stand, what in (("rising", SAID[0]), ("folding", SAID[1])):
            if its[stand] * 2 >= sum(its.values()) > 0:
                out.append((start, what, by))
                break
    return out


def nodless(found, still, moves):
    """The names of the moves that played, from begin to end, while the nod's goal stood still, and what the joints show of each: "itself", "something else", which moved the lamp farther just then, or "nothing"."""
    acts = [one for one in restless.count(found)[0] if one[2] == "moves"]

    def seen(began, ended, by, name):
        then = [(one[1], one[2]) for one in moves if one[0] <= ended / 1000 + AFTER_S and one[0] + one[6] >= began / 1000]
        return "itself" if (by, name) in then else "something else" if then else "nothing"

    return [(name, seen(began, ended, by, name)) for began, ended, _, by, name in acts if any(since <= began and ended <= until for since, until, _ in still or [])]


def times(found, moves, still, known):
    """When the nod's goal stood still and what played then, and when the moves began that nobody told."""
    acts, clock = [one for one in restless.count(found)[0] if one[2] == "moves"], lambda ms: f"{datetime.datetime.fromtimestamp(ms / 1000, restless.ZONE):%H:%M:%S}"
    print("\n| the nod's goal stood still from | for | the head off its goal | what played in it |\n|---|---:|---:|---|")
    for since, until, off in still or []:
        its = collections.Counter(called(name, known) for began, ended, _, _, name in acts if began < until and ended > since)
        print(f"| {clock(since)} | {(until - since) / 1000:.0f} s | {off:.0f} counts | {' · '.join(f'{name} {n}' for name, n in its.most_common()) or 'nothing'} |")
    said = {at: (what, joint) for at, what, joint in meanwhile(found, moves)}
    print("\n| nobody told, began | size | fastest | the body said | turned farthest | since the last act ended | that act |\n|---|---:|---:|---|---|---:|---|")
    for at, by, _, size, _, fast, _ in moves:
        if by == UNTOLD and size >= SEEN_CM:
            last = max((one for one in acts if one[1] <= at * 1000), key=lambda one: one[1], default=None)
            print(f"| {clock(at * 1000)} | {size:.0f} cm | {fast:.0f} cm/s | {' | '.join(said[at])} | " + (f"{at - last[1] / 1000:.1f} s | {called(last[4], known)} by {last[3]} |" if last else "none | |"))


def askers(shown, start, length):
    """Who had it move at each tenth of a second, and by what name."""
    who = [(UNTOLD, "")] * length
    for since, until, kind, by, name in shown:      # by when they began: the later stands over the earlier
        if kind == "moves":
            first, last = (round((at / 1000 - start) * idle.HZ) for at in (since, until + 1000 * AFTER_S))
            for n in range(max(first, 0), min(last + 1, length)):
                who[n] = (by, name)
    return who


def measure(found):
    """Each move [(s, who, name, size cm, way cm, fastest cm/s, s it took)], the seconds there are, and the breath's reach within 6 s between the moves, in cm."""
    shown, *_ = restless.count(found)
    out, seconds, breath = [], 0, []
    for start, path in idle.even(joints(found)):
        places, who = [front(row)[0] for row in path], askers(shown, start, len(path))
        seconds += (len(path) - 1) / idle.HZ
        steps, over, last = [math.dist(a, b) for a, b in zip(places, places[1:])], round(SPEED_S * idle.HZ), 0
        for a, b in [*idle.moves(path), (len(path), len(path))]:
            for n in range(last, a - 6 * idle.HZ, 6 * idle.HZ):
                still = places[n:n + 6 * idle.HZ]
                breath.append(max(math.dist(still[0], one) for one in still))
            last = b
            if a == len(path) or a == b:
                continue
            way = collections.Counter()
            for n in range(a, b):
                way[who[n]] += steps[n]
            (by, name), _ = way.most_common(1)[0]
            fastest = max((math.dist(places[n], places[n + over]) / SPEED_S for n in range(a, max(a + 1, b - over + 1)) if n + over < len(places)), default=0)
            out.append((start + a / idle.HZ, by, name, max(math.dist(places[a], one) for one in places[a:b + 1]), sum(way.values()), fastest, (b - a) / idle.HZ))
    return out, seconds, breath


def after(moves, ended):
    """For each move of `SEEN_CM` or more that nobody told: the seconds since the last act ended, None where none had."""
    out = []
    for at, by, _, size, *_ in moves:
        if by == UNTOLD and size >= SEEN_CM:
            before = [one for one in ended if one <= at]
            out.append(at - max(before) if before else None)
    return out


def still_minutes(found, moves):
    """{place: [minutes, still ones, unasked moves of `SEEN_CM` or more that began in them]}"""
    places, told, busy, began = collections.defaultdict(collections.Counter), collections.defaultdict(set), set(), collections.Counter()
    for at, topic, body in found:
        if topic == "world/state":
            places[at // restless.MINUTE][body] += 1
        elif topic == JOINTS:
            told[at // restless.MINUTE].add(at // 1000)
    for at, by, _, size, _, _, took in moves:
        if by not in ASKED and size >= SEEN_CM:
            busy.update(range(int(at // 60), int((at + took) // 60) + 1))
            began[int(at // 60)] += 1
    out = collections.defaultdict(lambda: [0, 0, 0])
    for minute, its in places.items():
        if len(told[minute]) >= 30:
            one = out[its.most_common(1)[0][0]]
            one[0], one[1], one[2] = one[0] + 1, one[1] + (minute not in busy), one[2] + began[minute]
    return out


def stood(found, moves):
    """[(how it stood, minutes, unasked moves of `SEEN_CM` or more that began in it)], and how many began while nobody said how."""
    its, untold = restless.stands(found, [(one[0] * 1000, 0, "moves", one[1], one[2]) for one in moves if one[3] >= SEEN_CM])
    return [(stand, 60 * hours, many) for stand, (hours, many) in its.items() if hours], untold


def share(values, of):
    values = sorted(values)
    return values[min(int(len(values) * of), len(values) - 1)] if values else 0


def called(name, known):
    if not name:
        return "no name"
    return name if name.rsplit(".", 1)[-1] in known else name.split(".")[0] + ", one of somebody's own"


def show(moves, seconds, breath, still, minutes, stance, updown, second, thoughts, since, known, said, without):
    hours = seconds / 3600
    print(f"joints for {seconds / 60:.1f} min, {60 * thoughts / seconds:.1f} thoughts a minute\n\n| who asked | moves an hour | of 5 cm or more | size, the middle | 9 of 10 under | fastest, the middle | 9 of 10 under | metres an hour | s an hour |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    whose = collections.defaultdict(list)
    for one in moves:
        whose[one[1]].append(one)
    for by, its in sorted(whose.items(), key=lambda one: -sum(move[4] for move in one[1])):
        size, fast = [one[3] for one in its], [one[5] for one in its]
        print(f"| {by} | {len(its) / hours:.0f} | {sum(one >= SEEN_CM for one in size) / hours:.0f} | {share(size, .5):.1f} cm | {share(size, .9):.1f} | {share(fast, .5):.0f} cm/s | {share(fast, .9):.0f} | "
              f"{sum(one[4] for one in its) / 100 / hours:.1f} | {sum(one[6] for one in its) / hours:.0f} |")
    if minutes:
        print("\n| where people were | minutes | still ones | unasked of 5 cm or more, an hour |\n|---|---:|---:|---:|")
        for place in ("with it", "in the room", "nobody"):
            if place in minutes:
                its, calm, many = minutes[place]
                print(f"| {place} | {its} | {calm} ({100 * calm / its:.0f} of 100) | {60 * many / its:.0f} |")
    else:
        print("\n*No `world/state` beside the joints in that time: where people were isn't known, and no still minutes are told.*")
    if stance[0]:
        print("\n| how it stood | minutes | unasked of 5 cm or more, an hour |\n|---|---:|---:|")
        for stand, its, many in stance[0]:
            print(f"| {stand} | {its:.0f} | {60 * many / its:.0f} |")
        print(f"\n*Began while nobody said how it stood: {stance[1]}.*")
    unasked = [one for one in moves if one[1] not in ASKED]
    print("\n- **Up and down,** 5 cm or more: " + (" · ".join(f"{what}, by {by} {n}" for (what, by), n in collections.Counter(one[1:] for one in updown).most_common()) or "none")
          + (", at " + " · ".join(f"{datetime.datetime.fromtimestamp(one[0], restless.ZONE):%H:%M:%S} {one[1]}" for one in updown[:30]) if updown else ""))
    has = {"seen": sum(one[3] >= SEEN_CM for one in unasked), "big": sum(one[3] >= BIG_CM for one in unasked), "quick": sum(one[5] > QUICK for one in unasked),
           "metres": sum(one[4] for one in unasked) / 100}
    says = {"seen": f"{SEEN_CM} cm or more", "big": f"{BIG_CM} cm or more", "quick": f"faster than {QUICK} cm/s", "metres": "metres"}
    print("\n- **Unasked, an hour:** " + " · ".join(f"{says[kind]} {n / hours:.0f} (bar {BARS[kind]}{'' if n / hours <= BARS[kind] else ', missed'})" for kind, n in has.items()))
    if second[0]:
        print(f"- **A second lamp was in the room, {second[0]} lines of its:** without the 15 s around each, 5 cm or more {second[2] / max(second[1], 1e-9):.0f} an hour, in {60 * second[1]:.0f} min. *Neither held nor missed on such a day.*")
    print(f"- **The breath between them:** {share(breath, .5):.1f} cm within 6 s in the middle, 9 of 10 under {share(breath, .9):.1f}. *No move is counted for it.*")
    print("- **The nod:** " + ("the joints' goals aren't in this record" if still is None else f"its goal stood still for {sum(b - a for a, b, _ in still) / 60_000:.1f} of {seconds / 60:.1f} min, the longest {max((b - a for a, b, _ in still), default=0) / 1000:.0f} s"))
    if still:
        for moved, says in (("itself", "Moved the lamp in that time, begin to end, but without a nod"), ("something else", "Told as played in that time while something else moved the lamp farther"), ("nothing", "Told as played in that time, and nothing moved")):
            its = collections.Counter(called(name, known) for name, did in without if did == moved)
            print(f"  - *{says}:* {its.total()}" + (": " + " · ".join(f"{name} {n}" for name, n in its.most_common()) if its else ""))
    print(f"- **Nobody told, {SEEN_CM} cm or more:** {len(since)}, and how long after the last act had ended: "
          + (", ".join("no act before" if one is None else f"{one:.0f} s" for one in sorted(since, key=lambda one: (one is None, one))[:30]) or "none"))
    print("- **What the body said meanwhile, and the joint that turned farthest:** " + (" · ".join(f"{what}, {joint} {n}" for (what, joint), n in
          collections.Counter(one[1:] for one in said).most_common()) or "none"))
    names = collections.defaultdict(list)
    for one in unasked:
        names[called(one[2], known), one[1]].append(one)
    print("- **Which, the longest way first:** " + (" · ".join(f"{name} by {by}: {len(its)}, {share([one[3] for one in its], .5):.0f} cm, {share([one[5] for one in its], .5):.0f} cm/s"
                                                             for (name, by), its in sorted(names.items(), key=lambda one: -sum(move[4] for move in one[1]))[:12]) or "none"))
    print("- **The ten largest:** " + (" · ".join(f"{datetime.datetime.fromtimestamp(at, restless.ZONE):%H:%M:%S} {called(name, known)} by {by}, {size:.0f} cm, {fast:.0f} cm/s"
                                                 for at, by, name, size, _, fast, _ in sorted(unasked, key=lambda one: -one[3])[:10]) or "none"))


def test():
    of = {"base_yaw": 0, "shoulder": 2657 - 2048, "elbow": 2602 - 2048, "head_roll": 0, "head_pitch": 1772 - 2048}
    stand = [of[name] for name in idle.JOINTS]
    place, ahead = front(stand)
    assert 12 < math.degrees(math.asin(ahead[2])) < 18, "standing, it looks 15 degrees up (aim.rs)"
    turned = [count + (1024 if name == "base_yaw" else 0) for name, count in zip(idle.JOINTS, stand)]
    other = front(turned)[0]
    assert abs(other[2] - place[2]) < 0.01 and abs(math.hypot(*other[:2]) - math.hypot(*place[:2])) < 0.01
    assert abs(math.dist(place, other) - math.sqrt(2) * math.hypot(*place[:2])) < 0.01, "a quarter turn goes about the base"

    def body(at, yaw):
        return at, JOINTS, {"name": list(idle.JOINTS), "position": [(count + (yaw if name == "base_yaw" else 0)) / idle.COUNTS_A_RADIAN for name, count in zip(idle.JOINTS, stand)]}
    # Still for 20 s, a quarter turn within 2 s that the thinking asked for, still, and the way back that nobody told.
    yaw = lambda s: 1024 * (min(max((s - 20) / 2, 0), 1) - min(max((s - 40) / 4, 0), 1))
    found = [body(n * 80, yaw(n * 0.08)) for n in range(750)]
    found += [(19_900, "act/request", {"id": "t", "from": "thought", "action": {"kind": "body", "what": "move.look_up"}}),
              (20_000, "act/progress", {"id": "t", "status": "started", "kind": "move", "what": "move.look_up"}), (22_000, "act/progress", {"id": "t", "status": "done", "kind": "move", "what": "move.look_up"})]
    ran = sorted(found, key=lambda row: row[0])
    moves, seconds, breath = measure(ran)
    assert [(one[1], one[2]) for one in moves] == [("thought", "move.look_up"), (UNTOLD, "")] and 59 < seconds < 61, moves
    for one, took in zip(moves, (2, 4)):
        arc = math.pi / 2 * math.hypot(*place[:2])
        assert abs(one[3] - math.dist(place, other)) < 0.5 and abs(one[4] - arc) < 0.5 and abs(one[5] - arc / took) < 1.5, one
    assert breath and max(breath) < 0.01
    assert not measure([body(n * 80, 8 * math.sin(n / 10)) for n in range(750)])[0], "a small sway is no move"
    goal = lambda n, at: (n * 80, JOINTS, {"name": ["head_pitch"], "commanded": [at / idle.COUNTS_A_RADIAN]})
    assert held([goal(n, 5 * math.sin(n / 10) if n < 250 else 3) for n in range(500)]) == [(20_000, 39_920, 0)] and held([body(0, 0)]) is None
    assert [one for one in after(moves, [22, 50]) if 16.5 < one < 18.5] == after(moves, [22, 50]) != [] and after(moves, [50]) == [None]
    # The first minute has the thinking's quarter turn in it, the second nothing, the third a person's own ask, the fourth hardly any joints.
    long = [body(n * 80, yaw(min(n * 0.08, 39)) - yaw(0)) for n in range(2_300)] + [(n * 500, "world/state", "with it" if n < 130 else "nobody") for n in range(480)]
    found = still_minutes(long, [(20, "thought", "x", 18, 20, 9, 2), (70, "thought", "x", 2, 2, 1, 1), (130, restless.PERSON, "x", 18, 20, 9, 2)])
    assert dict(found) == {"with it": [1, 0, 1], "nobody": [2, 2, 0]}, found
    spoke = [(at * 1000, JOINTS, {}) for at in range(100)] + [(50_000, "hearing/line", {"final": True, "words": "Sorry, my thoughts are slow just now."}), (90_000, "hearing/line", {"final": True, "words": "Sorry, can you ask Anna about the train?"})]
    assert without_second(spoke, [(20, "thought", "x", 18, 20, 9, 2), (60, "thought", "x", 18, 20, 9, 2), (90, restless.PERSON, "x", 18, 20, 9, 2)], 100) == (1, 69 / 3600, 1)
    lies = [(at * 1_000, "stand", "folded" if at >= 60 else "standing") for at in range(121)]
    lay = stood(lies, [(20, "thought", "x", 18, 20, 9, 2), (30, "thought", "x", 2, 2, 1, 1), (40, restless.CALL, "x", 18, 20, 9, 2), (70, "thought", "x", 18, 20, 9, 2), (300, "thought", "x", 18, 20, 9, 2)])
    assert ([(stand, round(its), many) for stand, its, many in lay[0]], lay[1]) == ([("standing", 1, 1), ("folded", 1, 1)], 1), lay
    show(moves, seconds, breath, [(19_000, 30_000, 2)], found, lay, up_and_down([(20_500, "stand", "rising"), (21_000, "stand", "rising")], moves), (1, 1 / 60, 0), 12, after(moves, [22, 50]), {"look_up"}, meanwhile(ran, moves), [("move.look_up", "itself"), ("move.look_up", "nothing")])
    assert nodless(ran, [(19_000, 30_000, 2)], moves) == [("move.look_up", "itself")] and nodless(ran, [(21_000, 30_000, 2)], moves) == nodless(ran, None, moves) == []
    assert nodless(ran, [(19_000, 30_000, 2)], moves[1:]) == [("move.look_up", "nothing")], "told, and no joint went"
    other = [(*moves[0][:1], "attention", "move.look_at_face", *moves[0][3:])]
    assert nodless(ran, [(19_000, 30_000, 2)], other) == [("move.look_up", "something else")]
    # The way back begins at 40 s and takes four.
    now = lambda s, **more: (s * 1000, BODY, {"ask": None, "reflex": None, "other": False, "stand_motion": "still", **more})
    says = lambda *told: [one[1:] for one in meanwhile(sorted([*ran, *told], key=lambda row: row[0]), moves)]
    assert says() == says(now(30, sits_since_us=1)) == [(SAID[-1], "base_yaw")], "what is said is good for three seconds"
    assert says(now(39, ask="t"), now(40, sits_since_us=1), now(41, sits_since_us=1)) == [(SAID[7], "base_yaw")]
    assert says(now(40, sits_since_us=1), now(41)) == [(SAID[6], "base_yaw")] and says(now(40), now(41, other=True)) == [(SAID[2], "base_yaw")]
    thing, face = (41_000, GAZE, {"face": None, "thing": {"x": 0.2, "y": 0, "age_ms": 90}}), {"x": 0, "y": 0, "size": 0.2, "turned": 0}
    assert says(thing) == says(now(40), thing) == [(SAID[4], "base_yaw")] and says(now(40, ask="t"), thing) == [(SAID[3], "base_yaw")]
    assert says(now(40), (41_000, GAZE, {"face": face})) == [(SAID[5], "base_yaw")] and says(now(40), (41_000, GAZE, {"face": face, "let_go": True})) == [(SAID[6], "base_yaw")]
    assert says(now(40), now(41, stand_motion="folding"), now(60, stand_motion="rising")) == [(SAID[1], "base_yaw")]
    times(ran, moves, [(19_000, 30_000, 2)], {"look_up"})


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--times", action="store_true", help="when the nod's goal stood still and what played then, and the moves nobody told")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS = tuple({*restless.TOPICS, JOINTS, BODY, GAZE, "hearing/line"})
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    end += 86_400_000 * (end < begin)     # past midnight
    # A move that began before them is still whose it is.
    found = sorted((row for file in files for row in restless.rows(file) if begin - 60_000 <= row[0] < end and (row[0] >= begin or row[1] != JOINTS)), key=lambda row: row[0])
    found = list(restless.by_start(found))
    moves, seconds, breath = measure(found)
    if not seconds:
        sys.exit("no body/joint_states in that time")
    still, known = held(found), names()
    if given.times:
        return times(found, moves, still, known)
    for topic in (BODY, "world/state", "thought/step"):
        if not any(row[1] == topic for row in found):
            print(f"*Not one `{topic}` in this record: what hangs on it isn't known.*\n")
    show(moves, seconds, breath, still, still_minutes([row for row in found if row[0] >= begin], moves), stood([row for row in found if row[0] >= begin], moves), up_and_down(found, moves), without_second(found, moves, seconds), sum(row[0] >= begin and row[1] == "thought/step" for row in found), after(moves, [one[1] / 1000 for one in restless.count(found)[0] if one[2] == "moves"]), known, meanwhile(found, moves), nodless(found, still, moves))


if __name__ == "__main__":
    main()
