#!/usr/bin/env python3
"""People at the desk look at the lamp some 370 times an hour, by the eyes' own word. Real glances, or does the word flicker? (The PM, 8214314869 on #13196.)

    glances.py --day 2026-12-30 --from 14:40 --to 15:35 BUS...      topics: humans/faces/tracked attention/focus body/joint_states world/state
    glances.py --test

Whether a face looks at the lamp goes by its eyes where these were read (`looking`: 16 degrees at most), **else by its head (`facing`: 60 degrees, and more at the picture's edge)** (`Face::turned_to_lamp`). So somebody who sits half turned to the lamp and looks at a screen isn't looking, and is again as soon as their eyes can't be read for a moment.
Each time a face begins to "look at it" is one *glance*, by what changed from the look before:
- *the eyes came*: both looks go by the eyes, and they turned to it
- *the reading went*: by the eyes no, and now, with no reading of them, by the head yes. **Nobody moved**
- *the head came*: both go by the head
- *a new face*: there is no look before
It ends the same way: *the reading came back* is the counterpart.
Beside it how far the head turned between the second before and the glance's middle, by `yaw`: under 5 degrees nobody turned.
Three rows of the laptop team's (blue, 8214547989): of the looks that say yes, by which ruler; where the eyes came, how long since the same face's last glance ended, as the eyes' mark has no band and somebody close beside it goes over it and back; and how many glances began within a second of the lamp's own move, 2 degrees and more in any joint, as the 16 degrees are measured to the camera.
**Bar, set before the run:** half and more of the glances are *the reading went*: it's the measure, and the mend is there. A quarter and fewer: not by the reading going, which isn't yet "real". Between: said and no more. A hundred glances at least."""
import argparse, bisect, collections, datetime, statistics, sys  # noqa: E401

import one_thing as ot

FACES, FOCUS, WORLD = "humans/faces/tracked", "attention/focus", "world/state"
BEGINS = ("the eyes came", "the reading went", "the head came", "a new face")
GONE = 2_000
STILL = 5
MOVED = 2


def by(face):
    """(what it goes by, whether it looks at the lamp)"""
    if face.get("looking") is not None:
        return "eyes", face["looking"]
    if face.get("facing") is not None:
        return "head", face["facing"]
    return None, False


def glances(rows):
    """[{id, from, to, begins, ends, turn}]"""
    last, open_ones, out, yaws = {}, {}, [], collections.defaultdict(list)
    for at, topic, body in rows:
        if topic != FACES:
            continue
        for face in body.get("faces") or []:
            name, (way, looks) = face["id"], by(face)
            if isinstance(face.get("yaw"), (int, float)):
                yaws[name].append((at, abs(face["yaw"]) * 57.2958))
            was = last.get(name)
            if was and at - was[0] > GONE:
                was = None
                if name in open_ones:
                    one = open_ones.pop(name)
                    out.append({**one, "to": last[name][0], "ends": "it was gone"})
            if looks and name not in open_ones:
                begins = BEGINS[3] if was is None else BEGINS[1] if was[1] == "eyes" and way == "head" else BEGINS[0] if way == "eyes" else BEGINS[2]
                open_ones[name] = {"id": name, "from": at, "begins": begins, "way": way, "yaw": abs(face["yaw"]) * 57.2958 if isinstance(face.get("yaw"), (int, float)) else None}
            elif not looks and name in open_ones:
                one = open_ones.pop(name)
                out.append({**one, "to": at, "ends": "the reading came back" if was and was[1] == "head" and way == "eyes" else "the eyes went" if way == "eyes" else "the head went" if way == "head" else "nothing could be read"})
            last[name] = (at, way, looks)
    for name, one in open_ones.items():
        out.append({**one, "to": last[name][0], "ends": "the record's end"})
    for one in out:
        before = [yaw for at, yaw in yaws[one["id"]] if one["from"] - 1_000 <= at < one["from"]]
        during = [yaw for at, yaw in yaws[one["id"]] if one["from"] <= at <= one["to"]]
        one["turn"] = abs(statistics.median(before) - statistics.median(during)) if before and during else None
    return sorted(out, key=lambda one: one["from"])


def turned(rows, found):
    """({how the glance began: how often the head was turned to that face because it looked}, [(why it had been with somebody before, seconds since that face's last glance ended or None)] where none is near)"""
    out, last, others, whose = collections.Counter(), (None, None), [], {}
    for at, topic, body in rows:
        # The focus names a face by the world's track (`Attention::track_of`), a look by its passing id. Held id to id, 77 of 86 turns had "no glance near" (print 4277).
        if topic == WORLD:
            whose.update((name, one["track"]) for one in body.get("people") or [] for name in [*(one.get("ids") or []), one["track"]] if one.get("track"))
        if topic != FOCUS:
            continue
        now = (body.get("track"), body.get("why"))
        if now != last and body.get("why") == "facing":
            theirs = [one for one in found if now[0] in (one["id"], whose.get(one["id"])) and one["from"] - 200 <= at]
            near = theirs and at <= max(one["to"] for one in theirs) + 1_500
            out[theirs[-1]["begins"] if near else "no glance of theirs"] += 1
            if not near:
                others.append((f"the same one, {last[1]}" if last[0] == now[0] else "somebody else" if last[0] else "nobody", (at - max(one["to"] for one in theirs)) / 1000 if theirs else None))
        last = now
    return out, others


def what_drew(rows, found):
    """[(by which ruler that glance said yes, how far the head was turned in degrees or None, whether a new face was somebody the world had known in the minute before, whether the world had them near)] of each turn to a glance"""
    out, last, whose, there, close = [], (None, None), {}, collections.defaultdict(list), {}
    for at, topic, body in rows:
        if topic == WORLD:
            for one in body.get("people") or []:
                if one.get("track"):
                    there[one["track"]].append(at)
                    close[one["track"]] = bool(one.get("near"))
                    whose.update((name, one["track"]) for name in [*(one.get("ids") or []), one["track"]])
        if topic != FOCUS:
            continue
        now = (body.get("track"), body.get("why"))
        if now != last and body.get("why") == "facing":
            theirs = [one for one in found if now[0] in (one["id"], whose.get(one["id"])) and one["from"] - 200 <= at <= one["to"] + 1_500]
            if theirs:
                one = theirs[-1]
                out.append((one["way"], one["yaw"], one["begins"] == BEGINS[3] and any(one["from"] - 60_000 <= was <= one["from"] - 1_000 for was in there[now[0]]), close.get(now[0])))
        last = now
    return out


def moves(rows):
    """[when a joint had turned by MOVED degrees within the last second]"""
    out, kept = [], collections.deque()
    for at, topic, body in rows:
        if topic != ot.JOINTS:
            continue
        where = [57.2958 * one for one in body.get("position") or [] if isinstance(one, (int, float))]
        while kept and at - kept[0][0] > 1_000:
            kept.popleft()
        if any(len(was) == len(where) and any(abs(a - b) >= MOVED for a, b in zip(was, where)) for _, was in kept):
            out.append(at)
        # Ten a second are enough, and the oldest of the second stays.
        if not kept or at - kept[-1][0] >= 100:
            kept.append((at, where))
    return out


def tell(rows, hours):
    found = glances(rows)
    ways = collections.Counter(by(face)[0] or "neither" for _, topic, body in rows if topic == FACES for face in body.get("faces") or [])
    looks = sum(ways.values())
    if not looks:
        print("**Not one face in this window: nothing can be said.**")
        return None
    print(f"{looks} looks at a face, " + ", ".join(f"{100 * n / looks:.0f} of 100 by the {way}" if way != "neither" else f"{100 * n / looks:.0f} of 100 can't be told" for way, n in ways.most_common()) + f"\n\n{len(found)} glances, {len(found) / hours:.0f} an hour\n\n| a glance began as | times | an hour | it lasted, s, middle | the head hadn't turned, under {STILL} degrees | the lamp turned to them for it |\n|---|---:|---:|---:|---:|---:|")
    for_it, others = turned(rows, found)
    for begins in BEGINS:
        its = [one for one in found if one["begins"] == begins]
        told = [one["turn"] for one in its if one["turn"] is not None]
        print(f"| {begins} | {len(its)} | {len(its) / hours:.0f} | {statistics.median((one['to'] - one['from']) / 1000 for one in its):.1f} | {sum(turn < STILL for turn in told)} of {len(told)} | {for_it[begins]} |" if its else f"| {begins} | 0 | 0 | – | – | {for_it[begins]} |")
    print(f"\nthe lamp turned to a face as it looked at it {sum(for_it.values())} times, {sum(for_it.values()) / hours:.0f} an hour; {for_it['no glance of theirs']} of them with no glance of that face near\n\nthey ended as: " + " · ".join(f"{ends} {n}" for ends, n in collections.Counter(one["ends"] for one in found).most_common()))
    if others:
        lag = [since for _, since in others if since is not None]
        print("\nthose with no glance near, by whom it was with just before: " + " · ".join(f"{who} {n}" for who, n in collections.Counter(who for who, _ in others).most_common()) + f"; their last glance had ended {statistics.median(lag):.1f} s before, in the middle of {len(lag)}, {len(others) - len(lag)} had had none" * bool(lag))
    drew = what_drew(rows, found)
    if drew:
        print("\n| the lamp turned to a glance, the yes came by | turns | head turned under 16 degrees | 16 to 30 | 30 to 60 | more, at the edge | not told |\n|---|---:|---:|---:|---:|---:|---:|")
        for way in ("eyes", "head"):
            its = [yaw for one, yaw, *_ in drew if one == way]
            told = [yaw for yaw in its if yaw is not None]
            print(f"| the {way} | {len(its)} | " + " | ".join(str(sum(low <= yaw < high for yaw in told)) for low, high in ((0, 16), (16, 30), (30, 60), (60, 361))) + f" | {len(its) - len(told)} |")
        print(f"\n- a new face that was nobody new, the world had them in the minute before: {sum(known for _, _, known, _ in drew)}")
        far = [not near for *_, near in drew if near is not None]
        print(f"- turned to somebody the world didn't have near, across the room: {sum(far)} of {len(far)}, {len(drew) - len(far)} not told")
    yes = collections.Counter(by(face)[0] for _, topic, body in rows if topic == FACES for face in body.get("faces") or [] if by(face)[1])
    print(f"\n- of {sum(yes.values())} looks that say yes: {yes['eyes']} by the eyes, {yes['head']} by the head")
    ended, gaps = {}, []
    for one in found:
        if one["begins"] == BEGINS[0] and one["id"] in ended:
            gaps.append((one["from"] - ended[one["id"]]) / 1000)
        ended[one["id"]] = one["to"]
    print(f"- the eyes came: {len(gaps)} had a glance of the same face before" + (f", it had ended {statistics.median(gaps):.1f} s before in the middle, under 2 s in {sum(gap < 2 for gap in gaps)}" if gaps else ""))
    own = moves(rows)
    if own:
        near = lambda one: (n := bisect.bisect_right(own, one["from"])) > 0 and one["from"] - own[n - 1] <= 1_000  # noqa: E731
        begun = collections.Counter(one["begins"] for one in found if near(one))
        span = rows[-1][0] - rows[0][0]
        free = sum(min(b - a, 1_000) for a, b in zip(own, own[1:] + [rows[-1][0]])) / span if span else 0
        print(f"- within a second of the lamp's own move: {sum(begun.values())} of {len(found)}, by chance {100 * free:.0f} of 100 (" + " · ".join(f"{name} {begun[name]}" for name in BEGINS) + ")")
    went = sum(one["begins"] == BEGINS[1] for one in found)
    verdict = "too few" if len(found) < 100 else "the measure" if 2 * went >= len(found) else "real" if 4 * went <= len(found) else "between"
    print(f"\n- the reading went: {went} of {len(found)} · **{ {'the measure': 'it flickers: the mend is in the measure', 'real': 'not by the reading going; whether they are real this cannot say', 'between': 'between, said and no more', 'too few': 'too few to say'}[verdict]}**")
    return verdict


def test():
    def faces(at, looking=None, facing=True, yaw=0.6, name="a"):
        return (at, FACES, {"faces": [{"id": name, "yaw": yaw, **({} if looking is None else {"looking": looking}), "facing": facing}]})
    rows, at = [], 0
    for n in range(120):
        # Half turned, eyes on a screen; every third second the eyes can't be read.
        for looking in (False, False, False, None, None, False):
            rows.append(faces(at, looking))
            at += 300
    rows.append((950, FOCUS, {"track": "a", "why": "facing"}))
    rows = sorted(rows, key=lambda one: one[0])
    found = glances(rows)
    assert len(found) == 120 and {(one["begins"], one["ends"]) for one in found} == {(BEGINS[1], "the reading came back")} and turned(rows, found) == ({BEGINS[1]: 1}, [])
    assert all(one["turn"] == 0 for one in found) and tell(rows, 1) == "the measure"
    real = [faces(300 * n, looking=n % 6 > 3, yaw=0.1 if n % 6 > 3 else 0.9) for n in range(900)]
    assert tell(real, 1) == "real" and glances(real)[0]["begins"] == BEGINS[0] and glances(real)[0]["turn"] > 40
    assert tell(real[:60], 1) == "too few" and tell([(1, FOCUS, {})], 1) is None
    assert glances([faces(0), faces(5_000)])[0]["ends"] == "it was gone" and glances([faces(0, facing=False), faces(300, facing=True)])[0]["begins"] == BEGINS[2]
    # The same face under the world's own track.
    named = [(0, WORLD, {"people": [{"track": "t-1", "ids": ["a"]}]})] + [(at, topic, {"track": "t-1", "why": "facing"}) if topic == FOCUS else (at, topic, body) for at, topic, body in rows]
    assert turned(named, found) == turned(rows, found) and turned(named[1:], found) != turned(rows, found)
    assert [(way, known, near) for way, _, known, near in what_drew(named, found)] == [("head", False, False)]
    back = [(0, WORLD, {"people": [{"track": "t", "ids": ["old"]}]}), (20_000, WORLD, {"people": [{"track": "t", "ids": ["old", "z"]}]}), faces(20_000, name="z"), (20_100, FOCUS, {"track": "t", "why": "facing"})]
    assert [one[2] for one in what_drew(back, glances(back))] == [True] and [one[2] for one in what_drew(back[1:], glances(back))] == [False]
    nearer = [(0, WORLD, {"people": [{"track": "t-1", "ids": ["a"], "near": True}]}), *named[1:]]
    assert [one[3] for one in what_drew(nearer, found)] == [True] and tell(nearer, 1) == "the measure"
    # Blue's three, and a turn to somebody whose glance was long over, out of a line they had said.
    more = real + [(40_000, FOCUS, {"track": "b", "why": "heard"}), (41_000, FOCUS, {"track": "b", "why": "facing"})] + [faces(30_000, looking=True, name="b"), faces(30_300, looking=False, name="b")]
    more += [(1_200 + 20 * n, ot.JOINTS, {"name": ["base_yaw"], "position": [0.002 * n]}) for n in range(60)]
    more.sort(key=lambda one: one[0])
    assert turned(more, glances(more)) == ({"no glance of theirs": 1}, [("the same one, heard", 10.7)])
    assert 1_200 < moves(more)[0] < 2_000 and len(moves(more)) > 30 and tell(more, 1) == "real"
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(f"{args.day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    rows = ot.need(sorted((one for name in args.files for one in ot.messages(name, (FACES, ot.JOINTS, WORLD)) if since <= one[0] <= until), key=lambda one: one[0]), FACES, FOCUS, WORLD)
    tell(rows, (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
