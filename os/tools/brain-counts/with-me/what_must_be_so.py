#!/usr/bin/env python3
"""How many skill questions have nothing on offer, once what must be so for each skill is held against the world? Print 4714: a question about four skills thinks as long as one about all, so what costs is being asked. The PM, 8258708296 on #13392.
No model, no key, a minute.

    python3 -B what_must_be_so.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM     RECORD as in `a_quick_sieve.py`
    python3 -B what_must_be_so.py --test

**Prints numbers and the names of skills, no words of anybody.** The facts are read from the question's own text, "Now:", as the lamp told them from the world at that moment.

**What must be so, or it can't be meant.** Each in the least form: where the text doesn't say, it counts as so, and the skill stays on offer.
- `not-feeling-well`: a part of the lamp has failed ("Not working in you now"). In `wider` also one that works, but not as it should.
- `light-out`: its light isn't told as off, and nobody is told as here. ("Somebody has just gone" would need a number for "just".)
- `morning-mail`, `morning-agenda`, `tomorrows-plan`: not "No account is linked", and somebody may be here. (Their hour stands in no file.)
- `quiet-focus`, `stand-up`, `sip-of-water`, `rest-your-eyes`, `meal-check`, `wind-down`, `posture`: somebody may be here.
- In `wider` also `posture`: its own fact is met, or they are told as leaned in close or as sitting badly.
- `stuffy-air`, `smoky-air` and any other: as today. The air is held against the world already.

**The lamps:** `all`, with the skills this one had; `core`, with only those that every home gets (`kind = "core"`).

**Bars, set on 31 December, 23:00, before any run, for each way and each lamp by itself:** every pick of both days had its facts, none lost; at most half of the questions left. Fewer than ten picks: no verdict on the first."""
import argparse, collections, contextlib, datetime, io, json, pathlib, re, sys  # noqa: E401

import a_shorter_skill_question as shorter
from with_me import ZONE

CORE = {"light-out", "not-feeling-well", "posture", "stuffy-air", "smoky-air"}
READS = {"morning-mail", "morning-agenda", "tomorrows-plan"}
THERE = READS | {"quiet-focus", "stand-up", "sip-of-water", "rest-your-eyes", "meal-check", "wind-down", "posture"}
TOLD = {
    "a part has failed": r"^Not working in you now: ",
    "a part works badly": r"^Working in you, but not as it should: ",
    "somebody is here": r"^Someone (?:is here with you now|has been here with you for|has been sitting at the desk for)",
    "no face in view": r"^You (?:see no face now|have seen no face since)",
    "its light is told": r"^Your light now: ",
    "its light is off": r"^Your light now: off\b",
    "no account": r"^No account is linked",
    "leaned in or sits badly": r"been leaned in close|% was bad for them",
}


def facts(now):
    return {name for name, line in TOLD.items() if re.search(line, now, re.M)}


def left(one, so, way, lamp):
    """The skills that stay on offer."""
    lines = dict(re.findall(r"^- ([a-z0-9-]+): (.*)$", one["parts"][0].split("\n\n")[0], re.M))
    out = []
    for name, line in lines.items():
        if lamp == "core" and name not in CORE:
            continue
        if name == "not-feeling-well" and not ("a part has failed" in so or way == "wider" and "a part works badly" in so):
            continue
        if name == "light-out" and ("its light is off" in so or "somebody is here" in so):
            continue
        if name in READS and "no account" in so:
            continue
        if name in THERE and "no face in view" in so and "somebody is here" not in so:
            continue
        if name == "posture" and way == "wider" and "leaned in or sits badly" not in so and "(met)" not in line:
            continue
        out.append(name)
    return out


def read(source, since, until):
    source = pathlib.Path(source)
    if source.is_dir():
        return shorter.moments(source, since, until)
    found, strange = [], 0
    for one in json.loads(source.read_text(encoding="utf-8"))[0]:
        if since <= one["at"] < until:
            one["parts"] = shorter.cut([each["content"] for each in one["messages"]])
            strange += not one["parts"]
            found += [one] if one["parts"] else []
    return sorted(found, key=lambda one: one["at"]), strange


def words(held):
    return {True: "HELD", False: "MISSED", None: "NO VERDICT"}[held]


def count(found, strange):
    told = [facts(one["parts"][3]) for one in found]
    print(f"{len(found)} questions, {strange} not built as we know\n\n| told in \"Now:\" | questions, of 100 |\n|---|---:|")
    for name in TOLD:
        print(f"| {name} | {100 * sum(name in so for so in told) / len(found):.0f} |")
    out = {}
    print("\n| way, lamp | questions with something on offer today | left | of 100 | picks | their facts weren't so |\n|---|---:|---:|---:|---:|---|")
    keeps, verdicts = {}, []
    for lamp in ("all", "core"):
        for way in ("least", "wider"):
            today = kept = picks = 0
            lost, alone = collections.Counter(), collections.Counter()
            for one, so in zip(found, told):
                before = [name for name in one["offered"] if lamp == "all" or name in CORE]
                if not before:
                    continue
                now = left(one, so, way, lamp)
                today, kept = today + 1, kept + bool(now)
                alone.update(now)
                if one["pick"] in before:
                    picks += 1
                    lost[one["pick"]] += one["pick"] not in now
            lost = +lost
            keeps[way, lamp] = alone
            out[way, lamp] = (kept, today, picks, dict(lost))
            print(f"| `{way}`, {lamp} | {today} | {kept} | {100 * kept / max(1, today):.0f} | {picks} | {', '.join(f'{name} {much}' for name, much in lost.most_common()) or 'none'} |")
            one, two = not lost if picks >= 10 else None, 2 * kept <= today if today else None
            verdicts.append(f"- `{way}`, {lamp}: no pick lost **{words(one)}** · at most half left **{words(two)}**")
    names = sorted({name for each in keeps.values() for name in each})
    print("\n| still on offer at so many questions | " + " | ".join(f"`{way}`, {lamp}" for way, lamp in keeps) + " |\n|---|" + "---:|" * len(keeps))
    for name in names:
        print(f"| {name} | " + " | ".join(str(each[name]) for each in keeps.values()) + " |")
    print("\n" + "\n".join(verdicts))
    return out


def test():
    names = ("not-feeling-well", "light-out", "stand-up", "posture", "morning-mail", "stuffy-air")
    def one(now, offered=names[:5], pick=None):
        lines = "\n".join(f"- {name}: for it." for name in offered)
        return {"at": 0, "pick": pick, "offered": set(offered), "parts": ["You are a lamp:\n" + lines + "\n\nHas it come?", "", "", "Now:\n" + now]}
    say = lambda one, way="least", lamp="all": left(one, facts(one["parts"][3]), way, lamp)
    empty = one("You see no face now. The last one you saw was 3 min ago.\nYour light now: off, the person's own light, since 1 min ago.\n")
    assert say(empty) == []
    lit = one("You see no face now. The last one you saw was 3 min ago.\nYour light now: warm at level 2 of 5, your mood's glow, since 1 min ago.\n")
    assert say(lit) == ["light-out"]
    here = one("Someone has been here with you for 5 min.\nNo account is linked, so no skill of yours can read a calendar or mail.\nWorking in you, but not as it should: eyes, for 2 min.\n")
    assert say(here) == ["stand-up", "posture"] and say(here, "wider") == ["not-feeling-well", "stand-up"] and say(here, "least", "core") == ["posture"]
    # Told nothing, only what must be told stays out.
    assert say(one("")) == ["light-out", "stand-up", "posture", "morning-mail"]
    # Somebody is here whom it doesn't see.
    assert say(one("Someone has been here with you for 5 min.\nYou see no face now. The last one you saw was 9 s ago.\n")) == ["stand-up", "posture", "morning-mail"]
    down = one("Not working in you now: body, for 4 min.\n", pick="not-feeling-well")
    with contextlib.redirect_stdout(io.StringIO()):
        out = count([down] * 10 + [empty] * 10 + [{**empty, "pick": "light-out"}], 0)
    assert out["least", "all"] == (10, 21, 11, {"light-out": 1}) and out["least", "core"][0] == 10
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found, strange = read(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    count(found, strange)
    return None


if __name__ == "__main__":
    main()
