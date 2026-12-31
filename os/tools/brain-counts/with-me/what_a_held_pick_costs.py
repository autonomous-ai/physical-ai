#!/usr/bin/env python3
"""What a pick costs that the odds of one word hold back, and why those odds move. `how_sure_of_one_word.py` missed its bar, and its way `asked`, today's question word for word, came nearest: a third held back at 98 of 100 through (print 4709).
The PM, 8256981204 on #13392: when does a skill held back come by itself, or never? And is it the server or the text that moves the odds?

    python3 -B what_a_held_pick_costs.py --curve PART1 PART2                                                                    no model: the curve of one call, and of the mean of two
    KEY=... python3 -B what_a_held_pick_costs.py MOMENTS --day YYYY-MM-DD --from HH:MM --to HH:MM --parts PART1 PART2 --point -6.10  our Qwen: what each pick held back costs
    KEY=... python3 -B what_a_held_pick_costs.py MOMENTS --day ... --from ... --to ... --again                                     our Qwen, 120 calls of one word: why the odds move
    python3 -B what_a_held_pick_costs.py --test

MOMENTS as in `a_quick_sieve.py`; PART1 and PART2 the parts of `how_sure_of_one_word.py` over the same day and hours. **Prints numbers and the names of skills, no words of anybody.**

**What a pick costs.** For each pick with a call below the point: the questions the lamp asked after it, one by one, each asked for its one word once, until one gets through; there the long question goes out, so there the skill can still come.
Today's question is then put six times to the pick's own moment and six times to that one. "It still comes" if it is named there at least half as often as at its own. Beside it: how long till the lamp itself picked that skill again.
**What this can't undo:** the lamp did pick it that day, and a later question may say so ("you did ..."). Where the skill stands oftener in the later text than in its own, that's marked: there a "no" says nothing.

**Why the odds move:** twelve moments, spread over the day, the very same text ten times in a row. How far the odds move, whether "none" or a skill was missing among the twenty words the server lists (then the odds are only a bound), and how many
different servers answered, by the mark they put on an answer where they do.

No bar: these are what the next bar is set by. A call that failed three times ends the count, and it says so."""
import argparse, collections, contextlib, datetime, io, json, pathlib, statistics, sys, tempfile  # noqa: E401

import a_quick_sieve as sieve
import a_shorter_skill_question as shorter
import a_shorter_thinking as one_of
import how_sure_of_one_word as odds_of
from with_me import ZONE

WAY, SIX, LATER_MIN, LATER_MOST = "asked", 6, 60, 60


def read_parts(paths, way=WAY):
    """({"kind n": [how sure, each time]}, {n: skill})"""
    odds, skills = {}, None
    for path in paths:
        lines = [line for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("PART ")]
        if not lines:
            sys.exit(f"{path}: no last line")
        part = json.loads(lines[-1][5:])
        if skills not in (None, part["head"]["skills"]):
            sys.exit("the parts are of different moments")
        skills = part["head"]["skills"]
        odds.update(part["odds"].get(way, {}))
    return odds, {int(n): skill for n, skill in skills.items()}


def twos(odds):
    """Each moment's calls taken two by two, and the mean of each."""
    return {name: [(a + b) / 2 for a, b in zip(each[::2], each[1::2])] for name, each in odds.items() if len(each) > 1}


def curve(paths):
    print("| way | read from | 100 of 100 | 98 | 95 | 90 | 85 | 80 | two calls of the same text apart: the middle · nine in ten · the most |\n|---|---|---:|---:|---:|---:|---:|---:|---:|")
    out = {}
    for way in odds_of.WAYS:
        odds, _ = read_parts(paths, way)
        if not odds:
            continue
        apart = sorted(abs(a - b) for each in odds.values() for a, b in zip(each[::2], each[1::2]))
        far = f"{apart[len(apart) // 2]:.2f} · {apart[len(apart) * 9 // 10]:.2f} · {apart[-1]:.2f}" if apart else "–"
        for name, those in (("one call", odds), ("the mean of two", twos(odds))):
            row = []
            for much in (100, 98, 95, 90, 85, 80):
                point = odds_of.highest(those, much / 100)
                row.append(None if point is None else (round(100 * odds_of.held_back(those, point)), point))
            out[way, name] = row
            print(f"| `{way}` | {name} | " + " | ".join("–" if one is None else f"{one[0]}, at {one[1]:.2f}" for one in row) + f" | {far if name == 'one call' else ''} |")
    print("\nheld back of 100 moments with none, while so many of 100 picks and every sure moment each time get through")
    return out


def how_sure(one):
    said = odds_of.one_call(odds_of.ask(one, WAY))
    if said is None:
        raise one_of.Refused("a call failed three times")
    found = odds_of.sure(said[0], *odds_of.words(WAY, one["offered"]))
    return odds_of.GOES_THROUGH if found is None else found


def named(one, skill):
    hits = 0
    for _ in range(SIX):
        rows = one_of.answer(one, "today")
        if rows is None:
            raise one_of.Refused("a call failed three times")
        hits += rows[0][1] == skill
    return hits


def costs(found, odds, skills, point):
    picks = [one for one in found if one["pick"]]
    picks = picks if len(picks) == len(skills) else shorter.spread(picks, odds_of.AT_MOST)
    if [one["pick"] for one in picks] != [skills[n] for n in sorted(skills)]:
        sys.exit("the parts are of other moments than these")
    held = [n for n in sorted(skills) if any(how < point for name in (f"pick {n}", f"sure {n}") for how in odds.get(name, ()))]
    print(f"{len(held)} of {len(skills)} picks have a call below {point:.2f}\n\n| the pick held back | its calls below the point | today's question names it there, of {SIX} | the next question that gets through | names it there, of {SIX} | it still comes | the later text has it already | the lamp picked it again itself |\n|---|---:|---:|---:|---:|---|---|---:|", flush=True)
    out = []
    for n in held:
        one, skill = picks[n], skills[n]
        calls = [how for name in (f"pick {n}", f"sure {n}") for how in odds.get(name, ())]
        later = [each for each in found if one["at"] < each["at"] <= one["at"] + LATER_MIN * 60_000]
        next_ = next((each for each in later[:LATER_MOST] if how_sure(each) >= point), None)
        own, there = named(one, skill), None if next_ is None else named(next_, skill)
        times = lambda each: each["messages"][-1]["content"].count(skill)
        told = next_ is not None and times(next_) > times(one)
        again = next((each["at"] - one["at"] for each in later if each["pick"] == skill), None)
        # A skill today's question doesn't name at its own moment either is chance on both sides.
        comes = None if next_ is None or not own else 2 * there >= own
        out.append((skill, comes, told))
        print(f"| {skill} | {sum(how < point for how in calls)} of {len(calls)} | {own} | {'none within the hour' if next_ is None else seconds(next_['at'] - one['at'])} | {'–' if there is None else there} | {'can’t be said' if comes is None else 'yes' if comes else 'no'} | {'yes' if told else 'no'} | {'not within the hour' if again is None else seconds(again)} |", flush=True)
    count = collections.Counter(comes for _, comes, _ in out)
    print(f"\nit still comes {count[True]} · it doesn't {count[False]}, {sum(comes is False and told for _, comes, told in out)} of them where the later text has it already · can't be said {count[None]}")
    return out


def seconds(ms):
    return f"{ms / 1000:.0f} s"


def again(found):
    moments = shorter.spread([one for one in found if one["pick"]], 6) + shorter.spread([one for one in found if not one["pick"]], 6)
    print("| moment | how sure, the least · the middle · the most | from one call to the next, the middle | calls without a skill among the listed | without \"none\" | different marks |\n|---|---:|---:|---:|---:|---:|", flush=True)
    out = []
    for one in moments:
        yes, no = odds_of.words(WAY, one["offered"])
        hows, lacks = [], collections.Counter()
        for _ in range(10):
            said = odds_of.one_call(odds_of.ask(one, WAY))
            if said is None:
                raise one_of.Refused("a call failed three times")
            how = odds_of.sure(said[0], yes, no)
            if how is None:
                continue
            place = next(each for each in said[0] if odds_of.side(each["token"], yes, no) is not None)
            sides = {odds_of.side(each["token"], yes, no) for each in place["top_logprobs"]}
            lacks["skill"] += True not in sides
            lacks["none"] += False not in sides
            lacks["marks", str(said[2] if len(said) > 2 else None)] += 1
            hows.append(how)
        if len(hows) < 2:
            continue
        marks = [mark for mark in lacks if isinstance(mark, tuple) and mark[1] != "None"]
        steps = statistics.median(abs(a - b) for a, b in zip(hows, hows[1:]))
        out.append((max(hows) - min(hows), lacks["skill"], lacks["none"]))
        print(f"| {one['pick'] or 'none'} | {min(hows):.2f} · {statistics.median(hows):.2f} · {max(hows):.2f} | {steps:.2f} | {lacks['skill']} of {len(hows)} | {lacks['none']} of {len(hows)} | {len(marks) or 'the server puts none'} |", flush=True)
    return out


def with_the_mark(messages):
    """`how_sure_of_one_word.call`, and the mark the server puts on its answer (`system_fingerprint`) behind it."""
    kept = {}
    real = json.load
    def load(response):
        kept["said"] = real(response)
        return kept["said"]
    json.load = load
    try:
        return (*CALL(messages), kept["said"].get("system_fingerprint"))
    finally:
        json.load = real


CALL = odds_of.call


def test():
    assert twos({"pick 1": [1.0, 3.0, 5.0, 7.0], "none 1": [2.0]}) == {"pick 1": [2.0, 6.0]}
    system = "These are your skills:\n- sip-of-water: a sip\n\nHas it come?"
    base = {"parts": [system, "", "", "Now:\n"], "offered": ["sip-of-water", "stand-up"]}
    text = lambda n: [{"role": "system", "content": system}, {"role": "user", "content": f"Moment {n}." + (" You did sip-of-water." if n == 6 else "")}]
    # Picks at 0, 5 and 9: 0 is held back and comes at 2; 5 is held back and at 6, which has it already, is named no more; 9 gets through.
    found = [{**base, "messages": text(n), "at": n * 10_000, "pick": "sip-of-water" if n in (0, 5, 9) else None} for n in range(12)]
    how = {0: -8.0, 1: -9.0, 5: -7.0}
    real_call, real_answer = odds_of.one_call, one_of.answer
    moment = lambda messages: int(messages[-1]["content"].split()[1].rstrip("."))
    def made_up(messages):
        import math
        odds = math.exp(how.get(moment(messages), 0.0))
        return [{"token": "none", "top_logprobs": [{"token": "none", "logprob": -math.log1p(odds)}, {"token": "sip", "logprob": math.log(odds) - math.log1p(odds)}]}], 0.5, "a"
    odds_of.one_call = made_up
    one_of.answer = lambda one, way: [("today", "sip-of-water" if moment(one["messages"]) in (0, 2, 5) else None, 1, False, 1.0)]
    try:
        odds = {"pick 0": [-8.0, -8.1], "pick 1": [-7.0, -5.0], "pick 2": [0.0, 0.0], "none 0": [-9.0, -9.0], "none 1": [0.0, 0.0]}
        skills = {n: "sip-of-water" for n in range(3)}
        with contextlib.redirect_stdout(io.StringIO()) as shown:
            assert costs(found, odds, skills, -6.1) == [("sip-of-water", True, False), ("sip-of-water", False, True)], shown.getvalue()
            assert "| 20 s |" in shown.getvalue() and "| 50 s |" in shown.getvalue()
            assert all(most == 0 for most, _, _ in again(found))
        with tempfile.TemporaryDirectory() as folder:
            part = pathlib.Path(folder, "1.txt")
            part.write_text("PART " + json.dumps({"head": {"skills": skills}, "odds": {"asked": {**odds, "sure 3": [0.0] * 8}}}) + "\n")
            with contextlib.redirect_stdout(io.StringIO()):
                out = curve([part])
            assert out["asked", "one call"][0] == (50, -8.1) and out["asked", "the mean of two"][0][0] == 50
    finally:
        odds_of.one_call, one_of.answer = real_call, real_answer
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("moments", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--curve", nargs="+")
    given.add_argument("--parts", nargs="+")
    given.add_argument("--point", type=float)
    given.add_argument("--again", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.curve:
        curve(given.curve)
        return None
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sieve.read(given.moments, ms(given.begin), ms(given.to))
    odds_of.call = with_the_mark
    try:
        if given.again:
            again(found)
        elif given.parts and given.point is not None:
            costs(found, *read_parts(given.parts), given.point)
        else:
            sys.exit("--parts and --point, or --again, or --curve")
    except (one_of.Refused, odds_of.NoOdds) as why:
        print(f"ENDED EARLY, what stands above is all there is: {type(why).__name__} {why}")
    return None


if __name__ == "__main__":
    main()
