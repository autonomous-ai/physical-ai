#!/usr/bin/env python3
"""Whoever is seen turned away is to be asked about no more (`moves/face-not-away`). Of the questions of a real hour that this leaves out: how many answers held a smile, a laugh or a look? The measure is the PM's (8247088539 on #13331): 0, and one is too many.

    python3 -B faces_left_out.py --day 2026-12-31 --from 13:30 --to 14:30 FOLDER --bus FILE...     FOLDER: the thinking's day.*.jsonl; bus: world/state
    python3 -B faces_left_out.py --day 2026-12-30 --moments FILE --bus FILE...     FILE: one HH:MM:SS a line, when somebody smiled or looked at it by the readers' word
    python3 -B faces_left_out.py --test

Each question asked in that hour is laid beside `world/state`'s `people[]` as it stood then, by the new rule word for word: somebody near is there whose `turned` isn't `away`; where the eyes can't tell, it is asked. One at a turn is always kept.
- The last table: how much of the time with somebody near the eyes say what.
- **Lost:** an answer that says "smiles" or "laughs" where the answer before it, asked or left out, had neither. Whether it is meant for the lamp the answer says only by "at you", so all count, and those stand beside.
- **Only later:** the next question that is kept says it as well, within a minute. That is written beside it, and it still counts as lost.
- "Looks" in an answer that is left out stands beside it: the program makes nothing of one unless the eyes have seen the turn, then as now. So it's no loss against today, but the PM's measure names it, and whoever judges should see it.
- **How thin a 0 is:** the new smiles and laughs of all questions, kept or not. Of those left out without a reading, `none` had no answer (today it brings nothing either) and `unread` had one that `them.py` can't read; the times of the latter are printed, for the smile it may hide.
- What the record can't say: a moment in which `world/state` is missing for more than five seconds. Such a question is counted apart, and with one of them there is no 0.
- **What it really spares** is less than what it leaves out (Radio, 8248806949): a question that is due waits for the first picture in which they aren't seen turned away. So both clocks are played over the same `world/state`, ten seconds from one question to the next. That a picture with nothing new is skipped, and the turns, are in neither: it is a part, not a number of calls.
- **Short turns:** each stretch in which the eyes say "to" of somebody near, by its length, and whether a face was asked about from its beginning to a second behind its end. On a build with the rule that is what a short glance hangs on. A question under way (some two seconds) and the ten seconds since the last one hold it back as well, before the rule and with it.
- **Moments** need no question in the record, so a day before `face.rs` does too: what the eyes said in the ten seconds from each, the time in which the clock asks once. "Away" all along is one that the rule loses; with nobody near it wasn't asked before either. That row says which: a face too small, nobody in `people[]`, or no `world/state` at all, of which nobody can say anything. Where the bus has `humans/faces/tracked`, the tallest face's part of the picture's height stands beside it (`near` begins at 14 of 100).
It prints times and numbers and no word of an answer."""
import argparse, bisect, datetime, json, os, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import faces_on_the_lamp as faces  # noqa: E402
import real_talk  # noqa: E402
import them  # noqa: E402

GLAD, STALE_MS, LATER_MS = {"smiles", "laughs"}, 5_000, 60_000


def seen(view):
    """What the eyes say of those near: "to" where anybody is, else "not told" where they can't tell of somebody, else "away"; None with nobody near."""
    near = [one.get("turned") for one in view.get("people") or [] if one.get("near") is True]
    return None if not near else "to" if "to" in near else "away" if all(one == "away" for one in near) else "not told"


def shares(worlds, since, until):
    """{what the eyes say: seconds} between the two"""
    out = {"to": 0.0, "not told": 0.0, "away": 0.0}
    worlds = sorted(worlds, key=lambda one: one[0])
    for (at, view), (then, _) in zip(worlds, worlds[1:]):
        if since <= at < until and then - at <= STALE_MS and seen(view):
            out[seen(view)] += (then - at) / 1_000
    return out


def clocks(worlds, since, until):
    """(how often the clock asks as before, how often by the rule) between the two"""
    out = []
    for away_too in (True, False):
        last, n = -10_000, 0
        for at, view in sorted(worlds, key=lambda one: one[0]):
            says = seen(view)
            if since <= at < until and says and (away_too or says != "away") and at - last >= 10_000:
                last, n = at, n + 1
        out.append(n)
    return tuple(out)


def glances(worlds, its, since, until):
    """{length: (how many stretches of "to", how many of them were asked about)}"""
    out, begun, last = {name: [0, 0] for name in ("under 1 s", "1 to 3 s", "3 s and more")}, None, None
    for at, view in [*sorted(worlds, key=lambda one: one[0]), (float("inf"), {})]:
        if begun is not None and (seen(view) != "to" or at - last > STALE_MS):
            end = min(at, last + STALE_MS)
            long = out["under 1 s" if end - begun < 1_000 else "1 to 3 s" if end - begun < 3_000 else "3 s and more"]
            long[0] += 1
            long[1] += any(begun <= one["at"] <= end + 1_000 for one in its)
            begun = None
        if seen(view) == "to":
            if begun is None and since <= at < until:
                begun = at
            last = at
    return out


def moments(worlds, times, heights=()):
    """[(when, what the rule does, the shares, how many world/state, the tallest face in 100 of the picture or None)] of the ten seconds from each"""
    out = []
    for at in times:
        by = shares(worlds, at, at + 10_000)
        views = [view.get("people") or [] for then, view in worlds if at <= then < at + 10_000]
        tallest = max((100 * height for then, height in heights if at <= then < at + 10_000), default=None)
        what = "asked" if by["to"] + by["not told"] else "lost" if by["away"] else "nobody can say" if not views else "too small" if any(views) else "nobody in view"
        out.append((at, what, by, len(views), tallest))
    return out


def count(rows, worlds):
    """[{at, kept: True, False or None where nobody can say, has: the kinds or None}] of each question, oldest first."""
    stood = [(at, seen(view)) for at, view in sorted(worlds, key=lambda one: one[0])]
    times = [at for at, _ in stood]
    asked, out = {}, []
    for row in rows:
        if row.get("what") == "asked":
            n = bisect.bisect_right(times, row["at_ms"]) - 1
            kept = True if (row.get("facts") or {}).get("new") == "turned" else stood[n][1] != "away" if n >= 0 and row["at_ms"] - times[n] <= STALE_MS else None
            out.append({"at": row["at_ms"], "kept": kept, "has": None, "answered": False, "you": False, "turn": (row.get("facts") or {}).get("new") == "turned"})
            asked[row["id"]] = out[-1]
        elif row.get("what") == "answered" and row["id"] in asked:
            text = (row.get("words") or {}).get("text") or ""
            if (row.get("facts") or {}).get("ended") == "whole" and text.strip():
                asked[row["id"]].update(answered=True, has=them.kinds(text), you="at you" in text.lower())
    return out


def lost(its, every=False):
    """[(when, whether it says "at you", in how many seconds a kept one says it too or None)]; with `every` the new smiles of the kept ones too"""
    out, glad = [], False
    for n, one in enumerate(its):
        if one["has"] is None:
            continue
        now = bool(one["has"] & GLAD)
        if now and not glad and (every or not one["kept"]):
            later = next((next_["at"] - one["at"] for next_ in its[n + 1:] if next_["kept"] and next_["has"] and next_["has"] & GLAD and next_["at"] - one["at"] <= LATER_MS), None)
            out.append((one["at"], one["you"], None if later is None else later / 1_000))
        glad = now
    return out


def show(its, by=None, played=None, turns=None):
    left, unknown, gone = [one for one in its if one["kept"] is False], sum(one["kept"] is None for one in its), lost(its)
    unread = [one for one in left if one["answered"] and one["has"] is None]
    print(f"| | |\n|---|---:|\n| asked | {len(its)} |\n| **left out by the rule** | **{len(left)}** |\n| still asked | {sum(one['kept'] is True for one in its)} |\n| of these at a turn | {sum(one['turn'] for one in its)} |\n| nobody can say | {unknown} |\n| of those left out: none | {sum(not one['answered'] for one in left)} |\n| of those left out: unread | {len(unread)} |\n| of those left out: \"looks\", which the program makes nothing of | {sum('looks' in (one['has'] or ()) for one in left)} |\n| **new smiles and laughs in all the hour, kept or not** | **{len(lost(its, every=True))}** |\n| **a smile or a laugh that would be lost** | **{len(gone)}** |\n| of these \"at you\" | {sum(you for _, you, _ in gone)} |")
    for at, you, later in gone:
        print(f"- {datetime.datetime.fromtimestamp(at / 1_000, faces.ZONE):%H:%M:%S}{' · at you' if you else ''} · {'never' if later is None else f'{later:.0f} s later'}")
    for one in unread:
        print(f"- {datetime.datetime.fromtimestamp(one['at'] / 1_000, faces.ZONE):%H:%M:%S} · unread")
    if by:
        print("\n| the eyes say of those near | seconds |\n|---|---:|\n" + "\n".join(f"| {what} | {n:.0f} |" for what, n in by.items()))
    if played:
        print(f"\nthe clock over the same hour: {played[0]} questions as before, {played[1]} by the rule, as one that is due waits")
    if turns:
        print("\n| turned to it for | times | asked about |\n|---|---:|---:|\n" + "\n".join(f"| {name} | {n} | {asked} |" for name, (n, asked) in turns.items()))
    said = "no verdict: nothing asked" if not its else "0 LOST" if not gone and not unknown else f"{len(gone)} LOST" if gone else "no verdict: the world is missing"
    print(f"\n**{said}**")
    return said


def test():
    def play(steps):
        """(second, how the one near is turned, asked at a turn?, the answer)"""
        rows, worlds = [], []
        for n, (at, to, new, text) in enumerate(steps):
            worlds.append((at * 1_000 - 100, {"people": [] if to == "nobody" else [{"near": True, "turned": to}]}))
            rows += [{"what": "asked", "id": f"r-{n}-face", "at_ms": at * 1_000, "facts": {"new": new}}, {"what": "answered", "id": f"r-{n}-face", "at_ms": at * 1_000 + 900, "facts": {"ended": "whole" if text else "failed"}, "words": {"text": text}}]
        return rows, worlds
    its = count(*play([(10, "to", "turned", "looks at you"), (20, None, "another", "smiles at you"), (30, "away", "another", "smiles (left)"), (40, "away", "another", "no"), (50, None, "another", "laughs"), (60, "to", "turned", "them: smiles at you"),
                       (70, "away", "another", None), (80, "nobody", "another", "no")]))
    assert [one["kept"] for one in its] == [True, True, False, False, True, True, False, True]
    assert lost(its) == [] and show(its) == "0 LOST"
    # A laugh while they are seen turned away is lost, and seen ten seconds later.
    its = count(*play([(10, None, "another", "no"), (20, "away", "another", "laughs"), (30, "to", "turned", "smiles at you")]))
    assert len(lost(its, every=True)) == 1 and [one["answered"] for one in count(*play([(10, "away", "another", None), (20, "away", "another", "hm")]))] == [False, True]
    assert lost(its) == [(20_000, False, 10.0)] and show(its) == "1 LOST"
    assert show(count(*play([(10, "to", "turned", "smiles"), (20, "away", "another", "no")]))) == "0 LOST"
    rows, worlds = play([(10, "to", "another", "no"), (20, "to", "another", "no")])
    assert show(count(rows, worlds[:1])).startswith("no verdict") and show([]).startswith("no verdict")
    # Whoever is far back doesn't count, and one of two near is enough.
    near = lambda *turns: {"people": [{"near": True, "turned": one} for one in turns] + [{"near": False}]}
    assert [seen(near(*turns)) for turns in ((), ("away",), ("away", None), ("away", "to"), ("away", "away"))] == [None, "away", "not told", "to", "away"]
    assert shares([(0, near("away")), (1_000, near("to")), (3_000, near()), (4_000, near("to")), (90_000, near("to"))], 0, 10**6) == {"to": 2.0, "not told": 0.0, "away": 1.0}
    # Turned away but for one look in the 14th second: by the rule it waits for that one, and then for nobody.
    assert clocks([(n * 1_000, near("to" if n == 14 else "away")) for n in range(30)], 0, 10**6) == (3, 1)
    # Half a second, nobody asked; two seconds, asked at once; and one that's cut off by a gap in the record.
    looks = [(0, near("away")), (500, near("to")), (1_000, near("away")), (5_000, near("to")), (6_000, near("to")), (7_000, near("away")), (20_000, near("to")), (90_000, near("away"))]
    assert glances(looks, [{"at": 5_100}], 0, 10**6) == {"under 1 s": [1, 0], "1 to 3 s": [1, 1], "3 s and more": [1, 0]}
    worlds_ = [(n * 1_000, near("away")) for n in range(20)] + [(n * 1_000, near(None)) for n in range(20, 31)] + [(n * 1_000, near()) for n in range(31, 60)]
    worlds_ += [(70_000, {"people": []})]
    assert [(what, rows, tallest) for _, what, _, rows, tallest in moments(worlds_, [0, 15_000, 40_000, 65_000, 90_000], [(5_000, 0.25), (41_000, 0.08), (42_000, 0.05)])] == [("lost", 10, 25), ("asked", 10, None), ("too small", 10, 8), ("nobody in view", 1, None), ("nobody can say", 0, None)]
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder) / "bus.jsonl"
        name.write_text("".join(json.dumps({"t": "world/state", "at": at, "b": body}) + "\n" for at, body in worlds), encoding="utf-8")
        assert read([str(name)]) == worlds
        name.write_text(json.dumps({"t": "humans/faces/tracked", "at": 7, "b": {"faces": [{"ymin": 0.5, "ymax": 0.6}, {"ymin": 0.25, "ymax": 0.5}]}}) + "\n", encoding="utf-8")
        assert tall([str(name)]) == [(7, 0.25)]
    print("\ntest: green")


def tall(files):
    """[(when, the tallest face's height as a part of the picture)] of the eyes' own looks"""
    real_talk.WANTED = ("humans/faces/tracked",)
    return [(at, max(one["ymax"] - one["ymin"] for one in body["faces"])) for name in files for at, _, body in real_talk.rows(name) if body.get("faces")]


def read(files):
    real_talk.WANTED = ("world/state",)
    # Only what is wanted of each: an hour of it is large.
    return [(at, {"people": [{key: one[key] for key in ("near", "turned") if key in one} for one in body.get("people") or []]}) for name in files for at, _, body in real_talk.rows(name)]


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--bus", nargs="+", default=[])
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--moments")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.moments:
        times = [int(datetime.datetime.fromisoformat(f"{given.day}T{line.strip()}").replace(tzinfo=faces.ZONE).timestamp() * 1000) for line in open(given.moments, encoding="utf-8") if line.strip()]
        found = moments(read(given.bus), times, tall(given.bus))
        print("| | the rule | to, s | not told, s | away, s | rows | tallest face, of 100 |\n|---:|---|---:|---:|---:|---:|---:|")
        print("\n".join(f"| {n} | {what} | {by['to']:.1f} | {by['not told']:.1f} | {by['away']:.1f} | {rows} | {'' if tallest is None else f'{tallest:.0f}'} |" for n, (_, what, by, rows, tallest) in enumerate(found, 1)))
        return print(f"\n**{sum(one[1] == 'lost' for one in found)} of {len(found)} lost, {sum(one[1] == 'nobody can say' for one in found)} nobody can say**")
    since, until = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=faces.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    worlds = read(given.bus)
    if not worlds:
        sys.exit("no world/state in " + " ".join(map(os.path.basename, given.bus)))
    its = count(faces.rows(given.folder, since, until), worlds)
    show(its, shares(worlds, since, until), clocks(worlds, since, until), glances(worlds, its, since, until))


if __name__ == "__main__":
    main()
