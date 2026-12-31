#!/usr/bin/env python3
"""How many skill questions have nothing on offer, once what must be so for each skill is held against the world? Print 4714: a question about four skills thinks as long as one about all, so what costs is being asked. The PM, 8258708296 on #13392.
No model, no key, a minute.

    python3 -B what_must_be_so.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM     RECORD as in `a_quick_sieve.py`
    python3 -B what_must_be_so.py RECORD --day ... --from ... --to ... --home         the same days as a home's lamp would have them
    python3 -B what_must_be_so.py --test

**Prints numbers and the names of skills, no words of anybody.** The facts are read from the question's own text, "Now:", as the lamp told them from the world at that moment.

**What must be so, or it can't be meant.** Each in the least form: where the text doesn't say, it counts as so, and the skill stays on offer.
- `not-feeling-well`: a part of the lamp has failed ("Not working in you now"). In `wider` also one that works, but not as it should.
- `light-out`: its light isn't told as off, and nobody is told as here. ("Somebody has just gone" would need a number for "just".)
- `morning-mail`, `morning-agenda`, `tomorrows-plan`: not "No account is linked", and somebody may be here. (Their hour stands in no file.)
- `quiet-focus`, `stand-up`, `sip-of-water`, `rest-your-eyes`, `meal-check`, `wind-down`, `posture`: somebody may be here.
- In `wider` also `posture`: its own fact is met, or they are told as leaned in close or as sitting badly.
- `stuffy-air`, `smoky-air` and any other: as today. The air is held against the world already.

**The lamps:** `all`, with the skills this one had; `core`, with only the core ones (`kind = "core"`). With `--home` also `shipped`: of the core ones those that every home has today, so without `light-out`.

**Bars, set on 31 December, 23:00, before any run, for each way and each lamp by itself:** every pick of both days had its facts, none lost; at most half of the questions left. Fewer than ten picks: no verdict on the first.

`--without 08:07:11-08:29:09 ...`: times of that day to leave out, as those of a film over the camera (Pipeline, 8259422683). What an hour has is then reckoned without them.

**`--home`** (the PM, 8259029992): on this lamp `pai-tasks` is off on purpose, and that was told as a failed part at every question of both days. So once more, `wider`, with that part left out. No bar: it says where we are.
- `not-feeling-well`: while a part has failed, until it has been picked for that part.
- `light-out`: as above, and not while its own light shows already.
- `stuffy-air`, three ways: `clean`, the air is never over its line; `once`, from its pick until the air is good again it isn't on offer, said or not; `again`, it's said at once, and then on offer as the program has it today: as long as the air is so.
  Its picks are the lamp's own, so before the first one it is on offer as it was that day."""
import argparse, collections, contextlib, datetime, io, json, pathlib, re, sys  # noqa: E401

import a_shorter_skill_question as shorter
from with_me import ZONE

# Of the core skills, those in every home today: the others stand in `install::NOT_PRODUCT_SKILLS` (Quiet 2, 8259681991).
SHIPPED = {"not-feeling-well", "posture", "stuffy-air"}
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
        if lamp != "all" and name not in (CORE if lamp == "core" else SHIPPED):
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


AIR = re.compile(r"^(?:The air is dusty\.|Stuffiness from CO₂: (?:very )?stuffy)", re.M)
ITS_OWN = re.compile(r"^Your light now: .*the light of the skill light-out", re.M)


def failed(now):
    """The parts that have failed, without the one that is off on purpose."""
    line = re.search(r"^Not working in you now: (.*)$", now, re.M)
    return {part for part in re.findall(r"(?:^|; )([a-z][a-z_-]*), for ", line[1]) if part != "tasks"} if line else set()


def home(found, lamp, air):
    """What stays on offer at each question, one after the other."""
    out, told, picked = [], set(), False
    for one in found:
        now = one["parts"][3]
        on = [name for name in left(one, facts(now), "wider", lamp) if name not in ("not-feeling-well", "stuffy-air")]
        if ITS_OWN.search(now):
            on = [name for name in on if name != "light-out"]
        down, so = failed(now), bool(AIR.search(now))
        told &= down
        if down - told and "not-feeling-well" in one["offered"]:
            on.append("not-feeling-well")
        if one["pick"] == "not-feeling-well":
            told |= down
        picked = picked and so
        if so and air != "clean" and not (air == "once" and picked):
            on.append("stuffy-air")
        picked = picked or so and one["pick"] == "stuffy-air"
        out.append(on)
    return out


def between(spans, since, until):
    """How much of that time isn't in one of `spans`, in ms."""
    return until - since - sum(max(0, min(end, until) - max(begin, since)) for begin, end in spans)


def homes(found, spans=()):
    hours = max(1e-9, between(spans, found[0]["at"], found[-1]["at"]) / 3_600_000)
    print(f"{len(found)} questions in {hours:.1f} h, {len(found) / hours:.0f} an hour; the air was over its line at {100 * sum(bool(AIR.search(one['parts'][3])) for one in found) / len(found):.0f} of 100; a part other than `tasks` had failed at {sum(bool(failed(one['parts'][3])) for one in found)}")
    print("\n| a healthy lamp | the air | questions left | of 100 | an hour | what still keeps them going |\n|---|---|---:|---:|---:|---|")
    out = {}
    for lamp in ("shipped", "core", "all"):
        for air in ("clean", "once", "again"):
            each = home(found, lamp, air)
            much = sum(map(bool, each))
            out[lamp, air] = much
            by = collections.Counter(name for on in each for name in on).most_common()
            print(f"| { {'shipped': 'as it ships', 'core': 'with the light out beside it', 'all': 'all that this one had'}[lamp]} | `{air}` | {much} | {100 * much / len(found):.0f} | {much / hours:.0f} | {', '.join(f'{name} {n}' for name, n in by) or 'nothing'} |")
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
    assert between([(0, 10), (50, 60), (90, 200)], 5, 100) == 70
    # A home: dusty at 1 to 5 and picked at 2, good at 6, dusty at 7; the eyes fail at 8 and 9 and it's told at 8. `tasks` is off throughout.
    off = "Not working in you now: tasks, for 3 h: has never reported"
    seen = "Someone has been here with you for 5 min.\n"
    core = ("not-feeling-well", "light-out", "posture", "stuffy-air")
    day = [one(seen + ("The air is dusty.\n" if n in (1, 2, 3, 4, 5, 7) else "Fine dust is not elevated.\n") + off + ("; eyes, for 2 min" if n in (8, 9) else "") + ".\n", core, {2: "stuffy-air", 8: "not-feeling-well"}.get(n)) for n in range(10)]
    day.append(one("You see no face now. The last one you saw was 3 min ago.\nYour light now: warm at level 1 of 5, the light of the skill light-out, since 1 min ago.\n", core))
    for n, each in enumerate(day):
        each["at"] = n * 60_000
    with contextlib.redirect_stdout(io.StringIO()):
        left_ = homes(day)
    assert [left_["core", air] for air in ("clean", "once", "again")] == [1, 4, 7], left_
    dark = {**one("You see no face now. The last one you saw was 3 min ago.\nYour light now: warm at level 2 of 5, your mood's glow, since 1 min ago.\n", core), "at": 0}
    assert home([dark], "core", "clean") == [["light-out"]] and home([dark], "shipped", "clean") == [[]]
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--home", action="store_true")
    given.add_argument("--without", nargs="+", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M" + ":%S" * (clock.count(":") == 2)).replace(tzinfo=ZONE).timestamp() * 1000)
    found, strange = read(given.record, ms(given.begin), ms(given.to))
    spans = [tuple(map(ms, span.split("-"))) for span in given.without]
    before, found = len(found), [one for one in found if not any(begin <= one["at"] <= end for begin, end in spans)]
    if spans:
        print(f"left out: {before - len(found)} questions in {len(spans)} times")
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    if given.home:
        homes(found, spans)
    else:
        count(found, strange)
    return None


if __name__ == "__main__":
    main()
