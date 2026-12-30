#!/usr/bin/env python3
"""People at the desk look at the lamp some 370 times an hour, by the eyes' own word. Real glances, or does the word flicker? (The PM, 8214314869 on #13196.)

    glances.py --day 2026-12-30 --from 14:40 --to 15:35 BUS...      topics: humans/faces/tracked attention/focus
    glances.py --test

Whether a face looks at the lamp goes by its eyes where these were read (`looking`: 16 degrees at most), **else by its head (`facing`: 60 degrees, and more at the picture's edge)** (`Face::turned_to_lamp`). So somebody who sits half turned to the lamp and looks at a screen isn't looking, and is again as soon as their eyes can't be read for a moment.
Each time a face begins to "look at it" is one *glance*, by what changed from the look before:
- *the eyes came*: both looks go by the eyes, and they turned to it
- *the reading went*: by the eyes no, and now, with no reading of them, by the head yes. **Nobody moved**
- *the head came*: both go by the head
- *a new face*: there is no look before
It ends the same way: *the reading came back* is the counterpart.
Beside it how far the head turned between the second before and the glance's middle, by `yaw`: under 5 degrees nobody turned.
**Bar, set before the run:** half and more of the glances are *the reading went*: it's the measure, and the mend is there. A quarter and fewer: they are real, by this. Between: said and no more. A hundred glances at least."""
import argparse, collections, datetime, statistics, sys  # noqa: E401

import one_thing as ot

FACES, FOCUS = "humans/faces/tracked", "attention/focus"
BEGINS = ("the eyes came", "the reading went", "the head came", "a new face")
GONE = 2_000
STILL = 5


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
                open_ones[name] = {"id": name, "from": at, "begins": begins}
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
    """{how the glance began: how often the head was turned to that face because it looked}"""
    out, last = collections.Counter(), None
    for at, topic, body in rows:
        if topic != FOCUS:
            continue
        now = (body.get("track"), body.get("why"))
        if now != last and body.get("why") == "facing":
            near = [one for one in found if one["id"] == now[0] and one["from"] - 200 <= at <= one["to"] + 1_500]
            out[near[-1]["begins"] if near else "no glance of theirs"] += 1
        last = now
    return out


def tell(rows, hours):
    found = glances(rows)
    ways = collections.Counter(by(face)[0] or "neither" for _, topic, body in rows if topic == FACES for face in body.get("faces") or [])
    looks = sum(ways.values())
    if not looks:
        print("**Not one face in this window: nothing can be said.**")
        return None
    print(f"{looks} looks at a face, " + ", ".join(f"{100 * n / looks:.0f} of 100 by the {way}" if way != "neither" else f"{100 * n / looks:.0f} of 100 can't be told" for way, n in ways.most_common()) + f"\n\n{len(found)} glances, {len(found) / hours:.0f} an hour\n\n| a glance began as | times | an hour | it lasted, s, middle | the head hadn't turned, under {STILL} degrees | the lamp turned to them for it |\n|---|---:|---:|---:|---:|---:|")
    for_it = turned(rows, found)
    for begins in BEGINS:
        its = [one for one in found if one["begins"] == begins]
        told = [one["turn"] for one in its if one["turn"] is not None]
        print(f"| {begins} | {len(its)} | {len(its) / hours:.0f} | {statistics.median((one['to'] - one['from']) / 1000 for one in its):.1f} | {sum(turn < STILL for turn in told)} of {len(told)} | {for_it[begins]} |" if its else f"| {begins} | 0 | 0 | – | – | {for_it[begins]} |")
    print(f"\nthe lamp turned to a face as it looked at it {sum(for_it.values())} times, {sum(for_it.values()) / hours:.0f} an hour; {for_it['no glance of theirs']} of them with no glance of that face near\n\nthey ended as: " + " · ".join(f"{ends} {n}" for ends, n in collections.Counter(one["ends"] for one in found).most_common()))
    went = sum(one["begins"] == BEGINS[1] for one in found)
    verdict = "too few" if len(found) < 100 else "the measure" if 2 * went >= len(found) else "real" if 4 * went <= len(found) else "between"
    print(f"\n- the reading went: {went} of {len(found)} · **{ {'the measure': 'it flickers: the mend is in the measure', 'real': 'real glances, by this', 'between': 'between, said and no more', 'too few': 'too few to say'}[verdict]}**")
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
    assert len(found) == 120 and {(one["begins"], one["ends"]) for one in found} == {(BEGINS[1], "the reading came back")} and turned(rows, found) == {BEGINS[1]: 1}
    assert all(one["turn"] == 0 for one in found) and tell(rows, 1) == "the measure"
    real = [faces(300 * n, looking=n % 6 > 3, yaw=0.1 if n % 6 > 3 else 0.9) for n in range(900)]
    assert tell(real, 1) == "real" and glances(real)[0]["begins"] == BEGINS[0] and glances(real)[0]["turn"] > 40
    assert tell(real[:60], 1) == "too few" and tell([(1, FOCUS, {})], 1) is None
    assert glances([faces(0), faces(5_000)])[0]["ends"] == "it was gone" and glances([faces(0, facing=False), faces(300, facing=True)])[0]["begins"] == BEGINS[2]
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
    rows = ot.need(sorted((one for name in args.files for one in ot.messages(name, (FACES,)) if since <= one[0] <= until), key=lambda one: one[0]), FACES, FOCUS)
    tell(rows, (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
