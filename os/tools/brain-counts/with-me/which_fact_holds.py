#!/usr/bin/env python3
"""Nine skills are on offer by their sentence alone, so each keeps the skill question going all day (Brain Loop, 8264061262 on #13392). Which fact of the world is each for, how often is that so, and was it so as each was picked? No model, no key, a minute.

    python3 -B which_fact_holds.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM      RECORD: the folder with `day.*.jsonl`
    python3 -B which_fact_holds.py --test

**Facts and no minutes:** on 26 December these skills lost their triggers so that the lamp picks them by their sentence. Whether something is long or late stays the model's to say; a fact only says that there is something to ask about.
- `sits`: somebody sits at the desk (`signals.desk.sitting_since_us`)
- `first today`: they sit there, and nobody has today before them (`desk.first_today`). The world says nothing of it on a day on which it began anew and had seen nobody yet: told apart as `not known`
- `looks up`: their head has come up since the question before (`desk.head_down.until_us` is there, and another than the last known then)
- `no drink`, `no meal`: they sit, the eyes may see it (`desk.last_seen`), and nothing of it was seen since they sat down

**Each question goes by the world its last thought was told, a minute old at the most;** older, and it's `no world`.

**What is left of the questions** if each of the nine is offered by its fact in `FOR`, and every other skill by its own: one goes out if any fact is so. A skill that has neither a fact nor a place in `FOR` is named, as it alone would keep all going. `wind-down` and `tomorrows-plan` have no fact today: told with them and without.

**Bars, set on 1 January, 3:25, before any run:** a fact is right for a skill if it was so at 9 of 10 of its picks, of five picks at least; with fewer it's NO VERDICT and each pick is told as a yes or a no. *The day has few such picks: the PM counted 57 that aren't the air's or the dust's, of all kinds.*

Only questions that were answered whole: one thrown away half-way isn't in it.

**What it can't say:** whether a pick was good. And what a lamp would have picked that is asked at other moments. Prints numbers and names of skills, no word of anybody."""
import argparse, bisect, collections, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

from what_must_be_so import read
from with_me import MINUTE, ZONE, of, rows

FOR = {"morning-agenda": "first today", "morning-mail": "first today", "quiet-focus": "looks up", "stand-up": "looks up", "rest-your-eyes": "looks up", "sip-of-water": "looks up", "meal-check": "looks up"}
NONE_YET = ("wind-down", "tomorrows-plan")
NINE = (*FOR, *NONE_YET)
FACTS = ("sits", "first today", "looks up", "no drink", "no meal")
ENOUGH = 5


def so(desk, was):
    """{fact: True, False or None where the world doesn't say}, by the desk now; `was` is when their head had last come up, as known at the question before"""
    if not isinstance(desk, dict):
        return dict.fromkeys(FACTS)
    since, seen = desk.get("sitting_since_us"), desk.get("last_seen")
    up = of(desk, "head_down", "until_us")
    not_seen = lambda what: False if since is None else None if not isinstance(seen, dict) else (seen.get(what) or 0) < since
    return {"sits": since is not None, "first today": False if since is None else desk.get("first_today"), "looks up": up is not None and up != was,
            "no drink": not_seen("drank_us"), "no meal": not_seen("ate_us")}


def offered(head):
    """{skill on the list: whether a fact stands behind it}"""
    return {match[1]: "(met)" in match[2] for match in re.finditer(r"^- ([a-z0-9-]+): (.*)$", head.split("\n\n")[0], re.M)}


def look(found, worlds):
    """Each question with its facts"""
    times, was, out = [at for at, _ in worlds], None, []
    for one in found:
        at = bisect.bisect_right(times, one["at"]) - 1
        world = worlds[at][1] if at >= 0 and one["at"] - times[at] <= MINUTE else None
        desk = of(world, "signals", "desk")
        out.append({"pick": one.get("pick"), "world": world is not None, "leans": of(desk, "state") == "leaning_in", "so": so(desk, was), "list": offered(one["parts"][0])})
        # Whoever goes and comes back hasn't looked up by that.
        was = of(desk, "head_down", "until_us") or was
    return out


def goes_out(one, also=False):
    """Whether it would still be asked; and, if `also`, with those that have no fact yet"""
    for skill, met in one["list"].items():
        if skill in FOR:
            # What nobody knows is asked about, or it would be lost for that day.
            if one["so"][FOR[skill]] is not False:
                return True
        elif skill in NONE_YET:
            if also:
                return True
        elif met or skill == "posture" and one["leans"]:
            return True
    return False


def tell(all_, hours):
    told = [one for one in all_ if one["world"]]
    print(f"{len(all_)} questions in {hours:.1f} h, {len(told)} with a world of the last minute\n")
    if not told:
        return {}
    print("| fact | so | not so | not known | so, of 100 |\n|---|---:|---:|---:|---:|")
    for fact in FACTS:
        n = collections.Counter(one["so"][fact] for one in told)
        print(f"| {fact} | {n[True]} | {n[False]} | {n[None]} | {100 * n[True] / len(told):.0f} |")
    print("\n| skill | on the list | picked | " + " | ".join(FACTS) + " | its fact | |\n|---|---:|---:|" + "---:|" * len(FACTS) + "---|---|")
    verdict = {}
    for skill in NINE:
        picks = [one for one in told if one["pick"] == skill]
        was = {fact: sum(one["so"][fact] is True for one in picks) for fact in FACTS}
        its = FOR.get(skill)
        verdict[skill] = None if its is None or len(picks) < ENOUGH else 10 * was[its] >= 9 * len(picks)
        said = "no fact yet" if its is None else {True: "HELD", False: "MISSED", None: "NO VERDICT"}[verdict[skill]]
        print(f"| {skill} | {sum(skill in one['list'] for one in told)} | {len(picks)} | " + " | ".join(str(was[fact]) for fact in FACTS) + f" | {its or '–'} | **{said}** |")
    bare = collections.Counter(skill for one in told for skill, met in one["list"].items() if not met and skill not in NINE)
    print(f"\non the list with no fact beside them, and not of the nine: {', '.join(f'{name} {n}' for name, n in bare.most_common()) or 'none'}\n")
    print("| questions | how many | an hour |\n|---|---:|---:|")
    left = {"today": len(told), "each by its fact": sum(map(goes_out, told)), "and the two without one, asked as today": sum(goes_out(one, True) for one in told)}
    for name, n in left.items():
        print(f"| {name} | {n} | {n / hours:.0f} |")
    return {**verdict, **left}


def test():
    s = 1_000_000
    desk = {"state": "at_desk", "sitting_since_us": 100 * s, "first_today": True, "head_down": {"since_us": 200 * s, "until_us": 900 * s}, "last_seen": {"since_us": 1, "drank_us": 50 * s, "ate_us": 300 * s}}
    assert so(desk, None) == {"sits": True, "first today": True, "looks up": True, "no drink": True, "no meal": False}
    assert so(desk, 900 * s)["looks up"] is False
    assert so({**desk, "head_down": {"since_us": 200 * s}}, 900 * s)["looks up"] is False, "it's down again"
    assert so({"state": "away"}, 900 * s) == {"sits": False, "first today": False, "looks up": False, "no drink": False, "no meal": False}
    assert so({"sitting_since_us": 1}, None) == {"sits": True, "first today": None, "looks up": False, "no drink": None, "no meal": None}
    assert so(None, None)["sits"] is None
    head = "You are a lamp:\n- sip-of-water: A sip. You last did it 2 h ago.\n- stuffy-air: The air. Now: air.feel says stuffy (met).\n\nHas it come?\n- not: a skill"
    assert offered(head) == {"sip-of-water": False, "stuffy-air": True}
    question = lambda at, pick, names, met="": {"at": at, "pick": pick, "parts": ["You are:\n" + "\n".join(f"- {name}: x{met}" for name in names) + "\n\nHas it?", "", "", ""]}
    away = {"signals": {"desk": {"state": "away"}}}
    there = lambda up: {"signals": {"desk": {**desk, "first_today": False, "head_down": {"since_us": 1, "until_us": up * s}}}}
    worlds = [(1_000 * n, there(n)) for n in range(1, 7)] + [(100_000, away), (400_000, there(6))]
    found = [question(1_000 * n + 1, "stand-up", ["stand-up"]) for n in range(1, 7)]
    found += [question(100_001, None, ["stand-up", "morning-agenda"]), question(100_002, None, ["wind-down"]), question(100_003, "stuffy-air", ["stuffy-air"], " (met)"), question(300_000, None, ["stand-up"]), question(400_001, "stand-up", ["stand-up"])]
    out = tell(look(found, worlds), 1.0)
    # Six as their head comes up, and once it was picked with nothing new; nobody there: neither is asked; one is too old to tell.
    assert out["stand-up"] is False and out["today"] == 10 and out["each by its fact"] == 7 and out["and the two without one, asked as today"] == 8, out
    assert tell(look(found[:6], worlds), 1.0)["stand-up"] is True and tell(look(found[:3], worlds), 1.0)["stand-up"] is None
    with tempfile.TemporaryDirectory() as folder:
        row = {"by": "stream", "what": "facts", "at_ms": 5, "words": {"world": away}}
        pathlib.Path(folder, "day.1.jsonl").write_text(json.dumps(row) + "\n" + json.dumps({**row, "by": "voice"}) + "\n")
        assert the_worlds(folder, 0, 10) == [(5, away)] and the_worlds(folder, 6 + MINUTE, 7 + MINUTE) == []
    print("test: green")


def the_worlds(folder, since, until):
    told = [(row.get("at_ms"), of(row, "words", "world")) for row in rows(folder) if row.get("by") == "stream" and row.get("what") == "facts"]
    return sorted(((at, world) for at, world in told if at and isinstance(world, dict) and since - MINUTE <= at < until), key=lambda each: each[0])


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    found, strange = read(given.record, since, until)
    worlds = the_worlds(given.record, since, until)
    if not found or not worlds:
        sys.exit(f"NOTHING READ: {len(found)} questions, {len(worlds)} worlds in that time")
    print(f"{given.day}, {given.begin} to {given.to}; {strange} not built as we know, {len(worlds)} worlds\n")
    tell(look(found, worlds), (found[-1]["at"] - found[0]["at"]) / 3_600_000 or 1.0)
    return None


if __name__ == "__main__":
    main()
