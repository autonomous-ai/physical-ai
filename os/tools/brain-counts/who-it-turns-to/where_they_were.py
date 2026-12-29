#!/usr/bin/env python3
"""Somebody says something to the lamp and nobody is in its picture: is it known where they were last, and are they there? No model is asked, nothing is written, no word and
no number of anybody is printed: counts alone.

    python3 -B -I where_they_were.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I where_they_were.py --test

Of 85 lines for the lamp of 28 December 68 came with no face in any picture (Learn on #13080, 29 Dec). The lamp can't tell where a voice comes from. The world keeps who has gone out of
view, where in the picture, and which way they went (`signals.gone`, contract 0.484), and nothing on the lamp uses it.

FILE: `bus.jsonl` or `pai-bus record`, packed or not; of it `world/state`, `call/verdict`, `hearing/line`, `humans/faces/tracked` and `body/joint_states`. Where no joints were recorded the base is taken to stand
where it stood, and the lines are counted by themselves.

- *known*: how long before the line somebody near was last seen, by `gone` as the line began
- *there*: the first near face seen within `SOON` after the line began. In the same direction of the room as whoever was seen last, within half of what the picture holds to a side
  (33 degrees): a head turned to where they were would have had them well in view
- *a body*: what `humans/bodies/tracked` has of somebody, though no face of theirs is there, by the pictures **taken** from a second before the line began to eight after it: whoever is only heard is looked for by their body
  once the world knows of them. The head above the picture and large
  enough to be aimed at: a look up finds them. Pictures that disagree, a head just inside the edge, and lines without any such picture are told by themselves: the eyes look for a body only while somebody
  may be at the lamp, and none looked for is not nobody there. Points of a head and no face may be a head turned away, or one the eyes missed: these don't say which.
  **Bar: above the picture in 1 in 5 of those lines, and a look up at the call is the piece to build. Nothing of anybody in 4 of 5, and no move of the head helps.** Each has to hold whichever way
  the ones fall that can't be told, else nothing is built on it
- *the side*: the same, by left or right of where the head points alone
- *by chance*: the same two for a place at the middle, so for a head that stays as it is

Bars, before any run. The head is sent there only if all three hold:
- somebody was seen in the last five minutes before 1 in 2 of those lines
- of those seen again, 2 in 3 are there
- and that is more than for a head that stays as it is, by a third at least
Fewer than ten seen again say nothing.
"""
import argparse, base64, bisect, collections, datetime, gzip, json, math, re  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
WORLD, VERDICT, LINE, FACES, JOINTS, BODIES = "world/state", "call/verdict", "hearing/line", "humans/faces/tracked", "body/joint_states", "humans/bodies/tracked"
HALF = 760 * 360 / 4096         # degrees of the base for half the picture (`--gaze`)
SOON, NEAR, SURE = 30_000, 0.10, 0.3
AFTER = 8_000                   # ms: whoever is only heard is looked for by their body once the world knows of them, seconds after they began (`BusOut::someone`)
AIMS = 0.15                     # `NEAR` of `pai-attention`: smaller, and the head isn't aimed at them
LATELY = (10, 60, 300)          # seconds


def messages(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (WORLD, VERDICT, LINE, FACES, JOINTS, BODIES):
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        yield one["header"]["at_unix_ms"], found[1], json.loads(base64.b64decode(one["payload_b64"]))
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError):
                    continue
        except EOFError:        # one still being written
            pass


def near(face):
    return face["ymax"] - face["ymin"] >= NEAR


def stands(body):
    """What of somebody is in the picture, by the points it is sure of, as `head_of` in `pai-attention` reckons it: where their head must be, and how large. A body of which neither head nor shoulders are sure is a part of one."""
    points = body.get("keypoints") or []
    head, shoulders = [one for one in points[:5] if one["score"] >= SURE], [one for one in points[5:7] if one["score"] >= SURE]
    if len(shoulders) < 2:
        # The eyes told of a body, by whatever points: that isn't nobody (Learn on #13080, 29 Dec).
        return PART
    left, right = shoulders
    wide = math.hypot((left["x"] - right["x"]) * 4 / 3, left["y"] - right["y"])
    if wide * 0.5 < NEAR:
        return FAR
    if head:
        return HEAD
    middle = (left["y"] + right["y"]) / 2 - 0.6 * wide
    if middle >= 0:
        return EDGE if middle < 0.1 else NONE
    return ABOVE if wide * 0.5 >= AIMS else SMALL


ABOVE, SMALL, EDGE = "the head above the picture, and large enough to look up to", "the head above the picture, too small for the head to be aimed at", "the head at the upper edge, still inside"
HEAD, NONE, PART = "points of the head, and no face", "shoulders, no head to be seen", "a part of a body"
FAR = "a body, too small to be at the lamp"
MIXED, SOME, EMPTY, UNLOOKED = "above in one picture and otherwise in another", "above in one picture and nobody in another", "looked for a body, and none there", "no body looked for in those nine seconds"
HOW = (ABOVE, MIXED, SOME, SMALL, EDGE, HEAD, NONE, PART, FAR, EMPTY, UNLOOKED)


def body_of(shots):
    """One line's: what all the pictures taken around its beginning say together. `shots`: of each picture what each body in it was."""
    if not shots:
        return UNLOOKED
    had = [{how for how in shot if how} for shot in shots]
    every = set().union(*had)
    if not every:
        return EMPTY
    if ABOVE in every:
        # Learn's case: one picture says above and eight show the head. Neither is taken for the other.
        return ABOVE if all(ABOVE in shot for shot in had) else MIXED if any(shot and ABOVE not in shot for shot in had) else SOME
    return next(how for how in HOW if how in every)


def either(sure, open_, of, part, whole):
    """A bar of `part` in `whole`, whichever way the ones fall that can't be told."""
    if of < 10:
        return "too few to say"
    if sure * whole >= of * part:
        return "held, also with none of those that can't be told"
    return "**missed**, also with all of them" if (sure + open_) * whole < of * part else "**can't be told:** it hangs on those that can't"


def gather(rows):
    kept = collections.namedtuple("Kept", "looks far bodies base worlds lines verdicts ahead")([], [], [], [], [], {}, {}, [None])
    for at, topic, body in rows:
        if topic == FACES:
            kept.looks.append((at, [face["xmin"] / 2 + face["xmax"] / 2 for face in body.get("faces") or [] if near(face)]))
            if any(not near(face) for face in body.get("faces") or []):
                kept.far.append((at, True))
        elif topic == BODIES:
            kept.bodies.append((at, body.get("stamp"), [stands(one) for one in body.get("bodies") or []]))
        elif topic == JOINTS:
            turn = dict(zip(body.get("name") or [], body.get("position") or [])).get("base_yaw")
            if turn is not None and (not kept.base or at - kept.base[-1][0] >= 100):
                kept.base.append((at, math.degrees(turn)))
        elif topic == WORLD:
            for told in (body.get("happened") or {}).get("entries") or []:
                if isinstance(told.get("at_us"), int):
                    off = at * 1000 - told["at_us"]
                    kept.ahead[0] = off if kept.ahead[0] is None else min(kept.ahead[0], off)
            kept.worlds.append((at, (body.get("signals") or {}).get("gone") or []))
        elif topic == LINE and body.get("final") and body.get("start_us"):
            kept.lines.setdefault(body["line"], body["start_us"])
        elif topic == VERDICT and body.get("settled"):
            stops = body.get("kind") in ("stop", "pause")
            kept.verdicts[body["line"]] = bool((body.get("called") or {}).get("open")) or stops
    return kept


def runs(rows):
    """The rows of each run of the lamp by itself: its own clock begins at nothing with each, and one offset over a power cut put every line behind it hours too early, where nobody had looked (the laptop team on #13122, 29 Dec). The world counts its
    states from one with each start."""
    out, last = [[]], None
    for row in rows:
        seq = row[2].get("seq") if row[1] == WORLD else None
        if seq is not None:
            if last is not None and seq < last:
                out.append([])
            last = seq
        out[-1].append(row)
    return out


def count(rows):
    did, gaps = collections.Counter(), []
    for one in runs(rows):
        its, after = count_run(one)
        did += its
        gaps += after
    return did, gaps


def count_run(rows):
    kept = gather(rows)
    ahead = kept.ahead[0] or 0
    look_at, base_at, world_at = ([at for at, _ in some] for some in (kept.looks, kept.base, kept.worlds))
    did, gaps = collections.Counter(), []

    def taken(at, stamp):
        """When the picture was taken, by the camera's own time, in seconds since 1970 (`camera_image.rs`); when it was told where that can't be so."""
        shot = stamp * 1000 if isinstance(stamp, (int, float)) else at
        return shot if at - 5000 <= shot <= at else at
    bodies = [(taken(at, stamp), all_) for at, stamp, all_ in kept.bodies]

    def base(at):
        n = bisect.bisect_right(base_at, at) - 1
        return kept.base[n][1] if n >= 0 and at - base_at[n] <= 5000 else None
    for line, start_us in kept.lines.items():
        if not kept.verdicts.get(line):
            continue
        did["lines for the lamp"] += 1
        began = (start_us + ahead) // 1000
        # In view from a second before it to its first second.
        around = kept.looks[bisect.bisect_left(look_at, began - 1000):bisect.bisect_right(look_at, began + 1000)]
        if not around:
            did["the eyes didn't look"] += 1
            continue
        if any(faces for _, faces in around):
            did["somebody near in view"] += 1
            continue
        did["nobody near in view"] += 1
        did[body_of([all_ for at, all_ in bodies if began - 1000 <= at <= began + AFTER])] += 1
        did["a body looked for as they began"] += any(began - 1000 <= at <= began + 1000 for at, _ in bodies)
        n = bisect.bisect_right(world_at, began) - 1
        gone = [one for one in (kept.worlds[n][1] if n >= 0 else []) if one.get("wide", 0) * 1.6 >= NEAR]
        last = max(gone, key=lambda one: one["last_us"], default=None)
        ago = None if last is None else (start_us - last["last_us"]) / 1e6
        for lately in LATELY:
            did[f"seen in the last {lately} s"] += ago is not None and ago <= lately
            # By the eyes' own pictures, as `gone` holds four at most and lets go of all as the camera shuts.
            looks = kept.looks[bisect.bisect_left(look_at, began - lately * 1000):bisect.bisect_right(look_at, began - 1000)]
            did[f"by the pictures themselves, {lately} s"] += any(faces for _, faces in looks)
        # Across the room, too small to be somebody at the lamp.
        did["somebody far off in view"] += any(far for at, far in kept.far if began - 1000 <= at <= began + 1000)
        after = next(((at, faces) for at, faces in kept.looks[bisect.bisect_right(look_at, began + 1000):] if faces or at > began + SOON), None)
        seen = after is not None and after[1] and after[0] <= began + SOON
        did["a near face within 30 s after"] += bool(seen)
        if seen:
            gaps.append((after[0] - began) / 1000)
        if last is None or ago > LATELY[-1] or not seen:
            continue
        did["both known"] += 1
        then, now, stands = base((last["last_us"] + ahead) // 1000), base(after[0]), base(began)
        known = None not in (then, now, stands)
        did["of these by the joints too"] += known
        # More yaw brings what is at the picture's right to its middle.
        was = (then - stands if known else 0) + (last["at"]["x"] * 2 - 1) * HALF
        there = [(now - stands if known else 0) + (x * 2 - 1) * HALF for x in after[1]]
        did["there"] += min(abs(one - was) for one in there) <= HALF / 2
        did["there, for a head that stays"] += min(abs(one) for one in there) <= HALF / 2
        did["on that side"] += any(one * was > 0 for one in there)
        did["it left by the side"] += abs(last["at"]["x"] * 2 - 1) > 0.5
    return did, sorted(gaps)


def show(did, gaps):
    print("| | lines |\n|---|---:|")
    for what in ("lines for the lamp", "the eyes didn't look", "somebody near in view", "nobody near in view", "somebody far off in view", "a body looked for as they began", *HOW, *(f"seen in the last {lately} s" for lately in LATELY), *(f"by the pictures themselves, {lately} s" for lately in LATELY), "a near face within 30 s after", "both known",
                 "of these by the joints too", "it left by the side", "there", "on that side", "there, for a head that stays"):
        print(f"| {what} | {did[what]} |")
    if gaps:
        print(f"\n- from the line's beginning to the first near face: {gaps[len(gaps) // 2]:.1f} s in the middle")
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    unseen, both, there, stays = did["nobody near in view"], did["both known"], did["there"], did["there, for a head that stays"]
    can = did[MIXED] + did[SOME] + did[SMALL] + did[EDGE] + did[PART] + did[UNLOOKED]
    print(f"- the head above the picture in 1 of 5: {did[ABOVE]} of {unseen}, and {can} that can't be told: {either(did[ABOVE], can, unseen, 1, 5)}")
    print(f"- nothing of anybody in 4 of 5: {did[EMPTY]} of {unseen}, and {did[UNLOOKED] + did[PART] + did[SOME]} that can't be told: {either(did[EMPTY], did[UNLOOKED] + did[PART] + did[SOME], unseen, 4, 5)}")
    print(f"- *{did[UNLOOKED]} of {unseen} had no picture looked at for a body, also once they had been heard*")
    print(f"- somebody seen in the last five minutes before 1 in 2: {did[f'seen in the last {LATELY[-1]} s']} of {unseen}, {word(unseen and did[f'seen in the last {LATELY[-1]} s'] * 2 >= unseen)}")
    print(f"- there in 2 of 3: {there} of {both}, {'too few to say' if both < 10 else word(there * 3 >= both * 2)}")
    print(f"- more than for a head that stays, by a third: {there} and {stays}, {'too few to say' if both < 10 else word(there * 3 >= stays * 4)}")


def test():
    s = 1000

    def face(x):
        return {"id": "f1", "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.3, "ymax": 0.5}

    def play(left_at, back_at, ago=20, turned=0.0, back=5, verdict=True, seen=False):
        """Somebody goes out of view at `left_at`, says a line `ago` seconds later, and is seen `back` seconds after at `back_at`, the base `turned` meanwhile."""
        began, rows = 1_000 * s, []
        gone = [{"n": 1, "last_us": (began - ago * s) * 1000, "at": {"x": left_at, "y": 0.4}, "wide": 0.12, "moved": 0.1}]
        rows.append((began - ago * s - 1, WORLD, {"happened": {"entries": [{"at_us": (began - ago * s - 1) * 1000}]}}))
        for at in range(began - ago * s - 500, began + 40 * s, 250):
            there = at >= began + back * s
            rows.append((at, FACES, {"faces": [face(back_at)] if there or seen else []}))
            rows.append((at, JOINTS, {"name": ["base_yaw"], "position": [math.radians(turned) if there else 0.0]}))
            rows.append((at, WORLD, {"signals": {"gone": gone}}))
        rows += [(began + 2 * s, LINE, {"line": "l", "final": True, "start_us": began * 1000}), (began + 3 * s, VERDICT, {"line": "l", "settled": True, "called": {"open": verdict}})]
        return count(sorted(rows, key=lambda one: one[0]))[0]
    did = play(0.9, 0.85)
    assert (did["nobody near in view"], did["seen in the last 60 s"], did["seen in the last 10 s"], did["there"], did["on that side"], did["there, for a head that stays"]) == (1, 1, 0, 1, 1, 0), did
    assert (did["by the pictures themselves, 60 s"], did["by the pictures themselves, 10 s"], did["somebody far off in view"]) == (0, 0, 0), "nobody was in the pictures of this play before"
    assert play(0.9, 0.9, seen=True)["by the pictures themselves, 60 s"] == 0, "only of lines with nobody in view"
    did = play(0.9, 0.1)
    assert (did["there"], did["on that side"]) == (0, 0), "they came back on the other side"
    # The head turned right by 50 degrees meanwhile, and they stand in its middle: that is where they were.
    did = play(0.9, 0.5, turned=50.0)
    assert (did["there"], did["there, for a head that stays"]) == (1, 0), did
    assert play(0.9, 0.9, seen=True)["somebody near in view"] == 1 and play(0.9, 0.9, verdict=False)["lines for the lamp"] == 0
    assert play(0.9, 0.9, ago=400)["both known"] == 0 and play(0.9, 0.9, back=35)["both known"] == 0
    # Seen in the pictures for a while, and `gone` knows nothing of it.
    rows = [(at, FACES, {"faces": [face(0.5)] if at < 960 * s else [{**face(0.5), "ymax": 0.35}]}) for at in range(900 * s, 1_040 * s, 250)]
    rows += [(1_002 * s, LINE, {"line": "l", "final": True, "start_us": 1_000 * s * 1000}), (1_003 * s, VERDICT, {"line": "l", "settled": True, "called": {"open": True}})]
    lost = count(sorted([*rows, (900 * s, WORLD, {"happened": {"entries": [{"at_us": 900 * s * 1000}]}})], key=lambda one: one[0]))[0]
    assert (lost["seen in the last 60 s"], lost["by the pictures themselves, 60 s"], lost["by the pictures themselves, 10 s"], lost["somebody far off in view"]) == (0, 1, 0, 1), lost
    def person(shoulders, head=0.1, apart=0.30):
        points = [{"x": 0.5, "y": max(shoulders - 0.15, 0), "score": head}] * 5 + [{"x": 0.5 - apart / 2, "y": shoulders, "score": 0.9}, {"x": 0.5 + apart / 2, "y": shoulders, "score": 0.9}]
        return {"score": 0.8, "keypoints": points + [{"x": 0.5, "y": 0.9, "score": 0.1}] * 10}
    # Learn's cases (#13080, 29 Dec): size, the upper edge, one against eight, a picture told late, and none at all.
    assert [stands(person(0.20)), stands(person(0.12, apart=0.18)), stands(person(0.26)), stands(person(0.7)), stands(person(0.6, head=0.9)), stands(person(0.2, apart=0.1))] == [ABOVE, SMALL, EDGE, NONE, HEAD, FAR]
    legs = {"score": 0.5, "keypoints": [{"x": 0.5, "y": 0.5, "score": 0.1}] * 7 + [{"x": 0.5, "y": 0.8, "score": 0.8}] * 10}
    assert stands(legs) == PART and body_of([[stands(legs)], []]) == PART
    assert body_of([[FAR]] * 8) == FAR and body_of([[FAR], []]) == FAR, "somebody far off is not nobody"
    assert body_of([[ABOVE], [ABOVE]]) == ABOVE and body_of([[ABOVE], [ABOVE], []]) == SOME and body_of([[ABOVE]] + [[HEAD]] * 8) == MIXED and body_of([[], [None]]) == EMPTY and body_of([]) == UNLOOKED and body_of([[HEAD, PART]]) == HEAD

    def line_with(*shots):
        """A line at 1000 s; `shots`: told at, taken at (s), the bodies."""
        # The lamp's own clock runs from its start, 900 s behind the world's here; the camera's stamp is of the world's, as Learn found.
        base = [(at, topic, {**body, "start_us": body["start_us"] - 900 * s * 1000} if topic == LINE else body) for at, topic, body in rows if topic not in (BODIES, WORLD)]
        base.append((900 * s, WORLD, {"happened": {"entries": [{"at_us": 0}]}}))
        return count(sorted([*base, *((round(told * s), BODIES, {"stamp": taken, "bodies": bodies}) for told, taken, bodies in shots)], key=lambda one: one[0]))[0]
    late = line_with((999.05, 998.95, [person(0.2)]), (1000.0, 999.9, []))
    assert late[EMPTY] == 1 and late[ABOVE] == 0, "taken more than a second before, told within it"
    assert line_with((1000.0, 999.9, [person(0.2)]))[ABOVE] == 1 and line_with((998.7, 998.6, []))[UNLOOKED] == 1 and line_with((1005.0, 1004.9, [person(0.2)]))[ABOVE] == 1 and line_with((1009.0, 1008.9, [person(0.2)]))[UNLOOKED] == 1 and line_with((1000.0, 5.0, [person(0.2)]))[ABOVE] == 1, "a stamp of no such time isn't gone by"
    # The power is cut and the lamp begins anew two hours later, its clock at nothing: its lines lie where they were said, each run by itself.
    one = [*rows, (900 * s, WORLD, {"seq": 7, "happened": {"entries": [{"at_us": 900 * s * 1000}]}})]
    again = {LINE: {"line": "m", "start_us": 100 * s * 1000}, VERDICT: {"line": "m"}}
    other = [(at + 7_200 * s, topic, {**body, **again.get(topic, {})}) for at, topic, body in rows]
    both = sorted([*one, *other, (8_100 * s - 1, WORLD, {"seq": 1, "happened": {"entries": [{"at_us": 0}]}})], key=lambda one: one[0])
    assert (count(both)[0]["lines for the lamp"], count(both)[0]["the eyes didn't look"]) == (2, 0), count(both)[0]
    assert count_run(both)[0]["the eyes didn't look"] == 1, "with one clock for both the second lies hours too early"
    assert either(2, 0, 10, 1, 5).startswith("held") and either(1, 0, 10, 1, 5).startswith("**missed") and either(1, 1, 10, 1, 5).startswith("**can't") and either(2, 8, 10, 4, 5).startswith("**can't")
    show(did, [5.0])
    print("\ntest: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    # One file a topic, or an hour: in order by the clock.
    show(*count(sorted((one for name in args.files for one in messages(name) if (ends[0] is None or one[0] >= ends[0]) and (ends[1] is None or one[0] <= ends[1])), key=lambda one: one[0])))


if __name__ == "__main__":
    main()
