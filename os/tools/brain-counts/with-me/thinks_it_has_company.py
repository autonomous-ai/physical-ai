#!/usr/bin/env python3
"""An empty room at night, and the lamp thinks that somebody is here: by what? (Table D of 30 Dec, D5, 8223289540 on #13196: "it fidgets when nobody's there".)
No model; no word, no name and no id printed.
topics: world/state call/verdict act/request

    thinks_it_has_company.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...
    thinks_it_has_company.py --test

In the hour of 1:26 on 30 December nobody was there, and print 3513 has "in the room" for 56 of its 60 minutes: whoever has company moves, and only a lamp alone lies still. So, for a stretch in which the room is known to have been empty:
- **the time by what it had to go by**, from `world/state`: a face in view · somebody here (`here.someone`), the last sign of them a voice, a face or a touch, whichever is newest (`heard_us`, `last_sign_us`, `felt_us`) · nobody here, but somebody spoke in the last 2 minutes, which is what our counts call "in the room" · nobody at all
- **the lines it heard**, by the last verdict on each: the lamp's, somebody else's, no person's, or that nobody could tell
- **what was asked for of its body** (`act/request`: act, look, body, move) in each of these times, and by whom
**Bars, set before any run,** in a room known to be empty: "somebody here" or "a voice lately" for at most 1 minute in 10; it knows that it's alone. Of the lines heard there, at least 9 in 10 are no person's or can't be told: else the ear's door lets in what it shouldn't.
**What it can't say:** whether there really was a voice: a guard, a corridor, a call through a wall are people too. Only whoever knows the room can."""
import argparse
import collections
import datetime
import pathlib
import sys

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parent.parent / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import turned_for_a_line as line  # noqa: E402

WORLD, ASK, VERDICT = "world/state", "act/request", "call/verdict"
LATELY, HOLE = 120_000, 2_000
BODY = ("act", "look", "body", "move")
TIMES = ("a face in view", "somebody here, the last sign a voice", "somebody here, the last sign a face", "somebody here, the last sign a touch", "somebody here, by no sign told", "nobody here, a voice within two minutes", "nobody at all")


def place(world):
    if (world.get("people_in_view") or 0) > 0:
        return TIMES[0]
    here = world.get("here") or {}
    if here.get("someone"):
        signs = {TIMES[1]: here.get("heard_us") or here.get("last_heard_us"), TIMES[2]: here.get("unseen_since_us") or here.get("last_sign_us"), TIMES[3]: here.get("felt_us")}
        signs = {name: at for name, at in signs.items() if at}
        return max(signs, key=lambda name: (signs[name], name == TIMES[1])) if signs else TIMES[4]
    spoke = (world.get("heard") or {}).get("spoke_ms_ago")
    return TIMES[5] if isinstance(spoke, (int, float)) and spoke < LATELY else TIMES[6]


def count(rows):
    """({place: ms}, {whose: lines}, {(place, kind, from): times})"""
    time, verdicts, asked, last, seen = collections.Counter(), {}, collections.Counter(), None, set()
    for at, topic, body in rows:
        if topic == WORLD:
            if last:
                time[last[1]] += min(at - last[0], HOLE)
            last = (at, place(body))
        elif topic == VERDICT and body.get("line"):
            verdicts[body["line"]] = body
        elif topic == ASK and body.get("id") not in seen:
            seen.add(body.get("id"))
            action = body.get("action") or {}
            if action.get("kind") in BODY:
                asked[last[1] if last else TIMES[6], action["kind"], body.get("from") or "not said"] += 1
    return time, collections.Counter(line.whose(one) for one in verdicts.values()), asked


def tell(time, lines, asked):
    all_, heard = sum(time.values()), sum(lines.values())
    if all_ < 1_800_000:
        print(f"{all_ / 60_000:.0f} minutes of world/state: under half an hour, no verdict\n")
    print("| what it had to go by | minutes | of 100 | asked of its body in it |\n|---|---:|---:|---|")
    for name in TIMES:
        its = collections.Counter()
        for (where, kind, by), n in asked.items():
            if where == name:
                its[f"{kind} by {by}"] += n
        print(f"| {name} | {time[name] / 60_000:.1f} | {100 * time[name] / all_:.0f} | {' · '.join(f'{what} {n}' for what, n in its.most_common())} |" if all_ else f"| {name} | 0 | – | |")
    print(f"\n{heard} lines heard: " + " · ".join(f"{name} {lines[name]}" for name in line.WHOSE))
    company = sum(time[name] for name in TIMES[1:6])
    alone = None if all_ < 1_800_000 else 10 * company <= all_
    door = None if heard < 30 else 10 * (lines[line.WHOSE[2]] + lines[line.WHOSE[3]]) >= 9 * heard
    say = {None: "too few to say", True: "held", False: "**MISSED**"}
    print(f"\n- it knows that it's alone, at most 1 minute in 10 with company: {say[alone]}\n- what it hears there is taken for nobody's, 9 in 10: {say[door]}")
    return alone, door


def test():
    def hour(**world):
        return [(n * 1_000, WORLD, {"people_in_view": 0, **world}) for n in range(3_600)]
    assert tell(*count(hour(here={"someone": False}))) == (True, None)
    lines = [(n * 1_000 + 5, VERDICT, {"line": f"l{n}", "called": {"open": False}, "said_to": "person"}) for n in range(0, 3_600, 60)]
    voice = hour(here={"someone": True, "heard_us": 9, "last_sign_us": 5}) + lines + [(500_000, ASK, {"id": "a", "from": "thought", "action": {"kind": "act"}})] * 2 + [(500_000, ASK, {"id": "b", "from": "thought", "action": {"kind": "light"}})]
    time, whose, asked = count(sorted(voice, key=lambda one: one[0]))
    assert round(time[TIMES[1]] / 60_000) == 60 and whose == {"somebody else's": 60} and asked == {(TIMES[1], "act", "thought"): 1} and tell(time, whose, asked) == (False, False)
    assert place({"here": {"someone": True, "last_sign_us": 7, "heard_us": 3}}) == TIMES[2] and place({"here": {"someone": True}}) == TIMES[4] and place({"people_in_view": 1}) == TIMES[0]
    assert place({"here": {"someone": False}, "heard": {"spoke_ms_ago": 5_000}}) == TIMES[5] and place({"heard": {"spoke_ms_ago": 500_000}}) == TIMES[6]
    # A hole in the record is nobody's time.
    assert sum(count([(0, WORLD, {}), (900_000, WORLD, {})])[0].values()) == HOLE
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    for name in ("--day", "--to"):
        given.add_argument(name)
    given.add_argument("--from", dest="begin")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    zone = datetime.timezone(datetime.timedelta(hours=7))
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=zone).timestamp() * 1000 for clock in (given.begin, given.to))
    rows = ot.need(sorted((one for name in given.files for one in ot.messages(name, (WORLD, ASK, VERDICT)) if since <= one[0] <= until), key=lambda one: one[0]), WORLD)
    tell(*count(rows))


if __name__ == "__main__":
    main()
