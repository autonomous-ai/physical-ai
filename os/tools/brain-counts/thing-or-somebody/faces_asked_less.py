#!/usr/bin/env python3
"""How somebody seems, asked for a reason and not by the clock (F of 8260816815 on #13392: 75 questions an hour -> 10). Of the questions of a real hour: how many stay by each way, and which new smile or laugh would be lost?

    python3 -B faces_asked_less.py --day 2026-12-31 --from 13:30 --to 14:30 FOLDER --bus FILE...     FOLDER: the thinking's day.*.jsonl; bus: world/state
    python3 -B faces_asked_less.py --day 2026-12-30 --moments FILE --bus FILE...     FILE: one HH:MM:SS a line, when somebody smiled or looked at it by the readers' word
    python3 -B faces_asked_less.py --test

The ways, each with the one before it, all of them after today's rule (nobody is asked about who is seen turned away):
- **turn:** only as somebody turns to it (`new: turned` in the record).
- **visit:** also the first one of somebody near, once for each of their visits.
- **thought:** also the newest one in the ten seconds before a thought begins, as that wants to know how they seem.
- **lost** is a new smile or laugh in a question that goes, by `faces_left_out.lost`, whatever a kept one says later. Those with a laugh heard in the ten seconds around it stand beside: the ear has that at once and without a question.
- What it can't show: a question that isn't asked by the clock leaves the next turn free at once, so somewhat fewer turns would wait; and with fewer thoughts the third way has fewer still, so its number is the most it can be.
- **Moments** need no question in the record: whether there was a turn that held for a second (`describe::TURNED`), a visit that began, or a laugh heard, from two seconds before to ten after. "Nothing" is a moment that only the clock had.
It prints times and numbers and no word of an answer."""
import argparse, bisect, datetime, glob, json, os, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import faces_left_out as left_out  # noqa: E402
import faces_on_the_lamp as faces  # noqa: E402
import real_talk  # noqa: E402

WAYS, BEFORE_MS, HEARD_MS, TURNED_MS = ("turn", "visit", "thought"), 10_000, 10_000, 1_000


def whose(one):
    """What a visit is known by; on days before it had a name, by the eyes' number"""
    return (one.get("visit") or {}).get("id") or one.get("track")


def by_way(its, worlds, thoughts):
    """Puts into each question the first way that keeps it, None if none does: `its` as `faces_left_out.count` has them"""
    times, met = [at for at, _ in worlds], set()
    before = {}
    asked = [one["at"] for one in its if one["kept"] is not False]
    for at in thoughts:
        n = bisect.bisect_right(asked, at) - 1
        if n >= 0 and at - asked[n] <= BEFORE_MS:
            before[asked[n]] = True
    for one in its:
        n = bisect.bisect_right(times, one["at"]) - 1
        near = {whose(who) for who in worlds[n][1]["people"] if who.get("near") is True and who.get("turned") != "away"} if n >= 0 and one["at"] - times[n] <= left_out.STALE_MS else set()
        one["way"] = None
        if one["kept"] is False:
            continue
        one["way"] = "turn" if one["turn"] else "visit" if near - met else "thought" if one["at"] in before else None
        if one["way"]:
            met |= near
    return its


def laughed(worlds):
    """When a laugh was heard, by the world"""
    return sorted({at - view["laughed_ms_ago"] for at, view in worlds if view.get("laughed_ms_ago") is not None})


def is_heard(laughs, at):
    n = bisect.bisect_left(laughs, at - HEARD_MS)
    return n < len(laughs) and laughs[n] <= at + HEARD_MS


def show(its, laughs):
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1_000, faces.ZONE):%H:%M:%S}"
    unknown, whole = sum(one["kept"] is None for one in its), left_out.lost(its, every=True)
    print(f"| asked | questions | new smiles and laughs lost, of {len(whole)} | of these a laugh the ear had |\n|---|---:|---:|---:|\n| in the record | {len(its)} | - | - |\n| today's rule | {sum(one['kept'] is not False for one in its)} | {len(left_out.lost(its))} | - |")
    said, gone = {}, []
    for n, way in enumerate(WAYS, 1):
        kept = [{**one, "kept": one["way"] in WAYS[:n]} for one in its]
        gone = left_out.lost(kept)
        said[way] = (sum(one["kept"] for one in kept), len(gone))
        print(f"| {'only at a ' if n == 1 else 'and at a '}{way} | {said[way][0]} | **{len(gone)}** | {sum(is_heard(laughs, at) for at, *_ in gone)} |")
    for at, you, later in gone:
        print(f"- lost by all three: {clock(at)}{' · at you' if you else ''} · {'never' if later is None else f'{later:.0f} s later'}{' · a laugh was heard' if is_heard(laughs, at) else ''}")
    print(f"\nnobody can say for {unknown}; no answer to {sum(one['has'] is None for one in its)}")
    return said


def moments(worlds, times):
    """[(when, what there was: "turn", "visit", "laugh")] from two seconds before each to ten after"""
    laughs, out = laughed(worlds), []
    for at in times:
        since, had, turned, now = {}, set(), False, False
        for then, view in worlds:
            if then < at - 60_000 or then > at + 10_000:
                continue
            near = {whose(who): who.get("turned") for who in view["people"] if who.get("near") is True}
            for who, to in near.items():
                if to == "away":
                    since.pop(who, None)
                elif to == "to" and who not in since:
                    since[who] = [then, False]
            for who in [who for who in since if who not in near]:
                del since[who]
            for one in since.values():
                if not one[1] and then - one[0] >= TURNED_MS:
                    one[1] = True
                    turned |= then >= at - 2_000
            now |= then >= at - 2_000 and bool(set(near) - had)
            had |= set(near)
        out.append((at, [what for what, is_so in (("turn", turned), ("visit", now), ("laugh", any(at - 2_000 <= one <= at + 10_000 for one in laughs))) if is_so]))
    return out


def read(files):
    real_talk.WANTED = ("world/state",)
    rows = [(at, {"people": [{key: one[key] for key in ("near", "turned", "track", "visit") if key in one} for one in body.get("people") or []], "laughed_ms_ago": (body.get("heard") or {}).get("laughed_ms_ago")}) for name in files for at, _, body in real_talk.rows(name)]
    return sorted(rows, key=lambda one: one[0])


def begun(folder, since, until):
    """When its thoughts began: the first round of each"""
    out = []
    for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl*"))):
        with faces.lines_of(path) as lines:
            for line in lines:
                if '"asked"' not in line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                facts = row.get("facts") or {}
                if row.get("what") == "asked" and facts.get("cause") in ("change", "clock") and since <= row.get("at_ms", 0) < until:
                    out.append(row["at_ms"])
    return sorted(out)


def test():
    person = lambda to, visit="v1", near=True: {"near": near, "turned": to, "visit": {"id": visit}}
    world = lambda s, *people, laughed=None: (s * 1_000, {"people": list(people), "laughed_ms_ago": laughed})
    one = lambda s, turn, glad, kept=True: {"at": s * 1_000 + 100, "kept": kept, "has": {"smiles"} if glad else set(), "answered": True, "you": False, "turn": turn}
    worlds = [world(n, person("to")) for n in range(60)] + [world(n, person("to"), person(None, "v2")) for n in range(60, 100)]
    its = [one(1, False, False), one(12, False, True), one(24, True, False), one(35, False, True), one(47, False, False), one(61, False, True), one(72, False, False), one(83, False, False, kept=False)]
    by_way(its, worlds, [48_000])
    assert [one["way"] for one in its] == ["visit", None, "turn", None, "thought", "visit", None, None]
    assert show(its, [36_000]) == {"turn": (1, 3), "visit": (3, 2), "thought": (4, 2)}
    assert is_heard([36_000], 45_000) and not is_heard([36_000], 47_000) and not is_heard([], 1)
    # Turned to it all along is no new turn, a flicker is none, and one that holds is. Somebody new near is a visit.
    still = [world(n, person("to")) for n in range(100)]
    flick = [world(n / 10, person("to" if n in (500, 501) else "away")) for n in range(1000)]
    holds = [world(n / 10, person("to" if n >= 500 else "away")) for n in range(1000)]
    comes = [world(n, *([person("away")] if n >= 50 else [])) for n in range(100)]
    laugh = [world(n, person("away"), laughed=(n - 51) * 1_000 if n >= 51 else None) for n in range(100)]
    assert [moments(sorted(rows, key=lambda one: one[0]), [50_000])[0][1] for rows in (still, flick, holds, comes, laugh)] == [[], [], ["turn"], ["visit"], ["laugh"]]
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"what": "asked", "at_ms": at, "facts": facts} for at, facts in ((5, {"cause": "change", "round": 1}), (6, {"round": 2}), (7, {"cause": "face"}), (8, {"cause": "look"}), (3, {"cause": "clock"}), (99, {"cause": "change"}))]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows) + "{\"asked\"", encoding="utf-8")
        assert begun(folder, 0, 50) == [3, 5]
    print("\ntest: green")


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
    of = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=faces.ZONE).timestamp() * 1000)
    worlds = read(given.bus)
    if not worlds:
        sys.exit("no world/state in " + " ".join(map(os.path.basename, given.bus)))
    if given.moments:
        found = moments(worlds, [of(line.strip()) for line in open(given.moments, encoding="utf-8") if line.strip()])
        print("| | there was |\n|---:|---|\n" + "\n".join(f"| {n} | {', '.join(had) or 'nothing'} |" for n, (_, had) in enumerate(found, 1)))
        return print(f"\n**{sum(not had for _, had in found)} of {len(found)} only by the clock**")
    since, until = of(given.begin), of(given.to)
    rows = faces.rows(given.folder, since, until)
    its = left_out.count(rows, worlds)
    show(by_way(its, worlds, begun(given.folder, since, until)), laughed(worlds))


if __name__ == "__main__":
    main()
