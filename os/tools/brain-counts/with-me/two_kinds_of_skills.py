#!/usr/bin/env python3
"""Must "does a skill fit?" be asked 268 times an hour? The PM, 8257457339 on #13392: two kinds lie in one list, those that hang on a moment and those that hang on something that lasts. Asked apart, the second needs no question every thirteen seconds.

    python3 -B two_kinds_of_skills.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM --check                      questions, picks and stays by kind; no model, no key
    KEY=... python3 -B two_kinds_of_skills.py RECORD --day ... --from ... --to ... --part 1/4 > PART1              asks our Qwen, one at a time; URL and MODEL as with `with_me.py`
    python3 -B two_kinds_of_skills.py --sum PART1 PART2 PART3 PART4
    python3 -B two_kinds_of_skills.py --test

RECORD: a folder with `day.*.jsonl`, or the file kept by `1711-behind_the_thought.py`. **The moments are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The kinds, by each skill's own sentence on when it's for, named before any call:**
- of a moment: `quiet-focus` (a head that has just come up), `light-out` (somebody has gone and it still burns), `not-feeling-well` (a part of the lamp itself has failed), `smoky-air`. And every skill that isn't named here.
- that last: `stuffy-air`, `stand-up`, `sip-of-water`, `rest-your-eyes`, `posture`, `meal-check`, `wind-down`.

**The ways:**
- `today`: the question word for word.
- `moment`: the same at the same moments, with only the first kind on its list. Is none of them on offer, it isn't asked.
- `moment*`: `moment`, only where something has happened since the question before (Quiet 2, 8257520155): not where the two texts differ by nothing but numbers and times, with the same skills on offer. No calls of its own; a pick at a question it leaves out is lost.
- `lasting`: the same words with only the second kind on its list, and one line more: when to look at them again, "look again in 9 min". It goes through the day by itself: asked at the first recorded question, then at the first one after the minutes it said,
  or as soon as one of them is on offer that wasn't at its last look (the air has turned, or a number its own file asks for is newly met: one that isn't met isn't offered). An answer without minutes is asked again at the next question. No minutes are ours.

**What is counted**
- Every pick of the first kind, four times by `today` and four times by `moment`; 96 questions that brought none, once each, for their tokens.
- A stay: the lamp's picks of one lasting skill, none more than ten minutes after the last. `lasting` has it if it picks that skill from ten minutes before its beginning to three minutes after. **Today's own repeat** has it if today's question, put again to the recorded
  questions of those three minutes one by one, names it. *The lamp's pick is one throw of many, so what today's question itself wouldn't bring again can't be asked of another.*

**Bars, set on 31 December, 22:15, before any call:**
1. `moment` names its picks no less often than `today` does, less three calls, and none that `today` names in 3 and more of 4 less than twice;
2. of the stays that today's own repeat has, `lasting` has nine of ten;
3. `lasting` has no more stays of its own than the lamp had;
4. both together write at most half of today's tokens an hour.
1 and 4 are read for `moment` and for `moment*`, each by itself.
A part that isn't whole: no verdict. Fewer than five picks of the first kind, or fewer than ten stays by today's repeat: none on that row; add the days up with --sum over all parts of both."""
import argparse, bisect, collections, contextlib, datetime, io, json, pathlib, re, sys, tempfile  # noqa: E401

import a_quick_sieve as sieve
import a_shorter_skill_question as shorter
import a_shorter_thinking as one_of
from with_me import ZONE

LASTS = {"stuffy-air", "stand-up", "sip-of-water", "rest-your-eyes", "posture", "meal-check", "wind-down"}
NONE_AT_ALL = "or with: none"
AGAIN = (NONE_AT_ALL + ". Then, on a line of its own, when to look at them again: \"look again in N min\", the soonest that one of them could be worth a word by what you are told. "
         "Is another one of them on offer before that, you are asked at once.")
SAID = re.compile(r"again in (\d+(?:\.\d+)?)\s*(s|min|h)")
MIN, OTHERS, FOUR = 60_000, 96, 4
STAY, BEFORE, AFTER = 10 * MIN, 10 * MIN, 3 * MIN


def split(one):
    """(the skills on its list of a moment, those that last)"""
    names = re.findall(r"^- ([a-z0-9-]+): ", one["parts"][0].split("\n\n")[0], re.M)
    return [name for name in names if name not in LASTS], [name for name in names if name in LASTS]


def ask(one, names, again=False):
    system, page = one["parts"][0], one["parts"][1]
    listed, gap, job = system.partition("\n\n")
    kept = [line for line in listed.split("\n") if not (its := re.match(r"- ([a-z0-9-]+): ", line)) or its[1] in names]
    if again:
        if job.count(NONE_AT_ALL) != 1:
            sys.exit("the job isn't worded as we know: " + NONE_AT_ALL)
        job = job.replace(NONE_AT_ALL, AGAIN)
    return [{"role": "system", "content": "\n".join(kept) + gap + job + ("\n\n" + page if page else "")}, *one["messages"][1:]]


def minutes(text):
    said = SAID.findall((text or "").lower())
    return float(said[-1][0]) * {"s": 1 / 60, "min": 1, "h": 60}[said[-1][1]] if said else None


def bare(one):
    """What it was told, without numbers and times."""
    text = one["messages"][-1]["content"]
    return re.sub(r"\d+(?:[.:]\d+)*(?: ?(?:s|sec|seconds?|min|minutes?|h|hours?|days?)\b)?", "#", text), tuple(sorted(one["offered"]))


def happened(found):
    """For each question, whether anything but time has gone by since the one before."""
    texts = [bare(one) for one in found]
    return [True] + [old != new for old, new in zip(texts, texts[1:])]


def stays(found):
    """[(skill, when it began)] of the lasting ones."""
    last, out = {}, []
    for one in found:
        skill = one["pick"]
        if skill in LASTS:
            if one["at"] - last.get(skill, -STAY - 1) > STAY:
                out.append((skill, one["at"]))
            last[skill] = one["at"]
    return out


def put(messages):
    said = one_of.one_call(messages, "low")
    if said is None:
        raise one_of.Refused("a call failed three times")
    return said


def chain(found):
    """[(when, the skill picked or None, tokens, the minutes it said)], through these questions."""
    out, due, seen = [], 0, set()
    for one in found:
        lasting = split(one)[1]
        new = set(lasting) - seen
        if not lasting or one["at"] < due and not new:
            seen &= set(lasting)
            continue
        said = put(ask(one, lasting, True))
        wait = minutes(said[0])
        out.append((one["at"], shorter.named(said[0], lasting), said[1], wait))
        due, seen = one["at"] + (wait or 0) * MIN, set(lasting)
    return out


def repeat(found, skill, began):
    """How long after its beginning today's question, put again, names it within the three minutes; None if it doesn't."""
    for one in found[bisect.bisect_left(found, began, key=lambda one: one["at"]):]:
        if one["at"] > began + AFTER:
            return None
        if shorter.named(put(one["messages"])[0], one["offered"]) == skill:
            return one["at"] - began
    return None


def plan(found):
    picks = [one for one in found if one["pick"] and one["pick"] not in LASTS]
    return [(n, one, FOUR) for n, one in enumerate(picks)], [(n, one, 1) for n, one in enumerate(shorter.spread([one for one in found if not one["pick"]], OTHERS))]


def of_part(found, part):
    at, most = part
    return [one for n, one in enumerate(found) if n * most // len(found) == at - 1]


def count(found, part):
    at, most = part
    out = {"moment": [], "chain": [], "stays": [], "whole": False}
    picks, others = plan(found)
    jobs = [(kind, n, one) for kind, each in (("pick", picks), ("none", others)) for n, one, often in each if n % most == at - 1 for _ in range(often)]
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    try:
        for turn, (kind, n, one) in enumerate(jobs):
            for way in (("today", "moment"), ("moment", "today"))[turn % 2]:
                of_moment = split(one)[0]
                if way == "moment" and not of_moment:
                    out["moment"].append((kind, n, one["pick"], way, None, 0))
                    continue
                said = put(one["messages"] if way == "today" else ask(one, of_moment))
                out["moment"].append((kind, n, one["pick"], way, shorter.named(said[0], one["offered"]), said[1]))
        mine = of_part(found, part)
        out["chain"] = chain(mine)
        inside = (mine[0]["at"], mine[-1]["at"])
        out["stays"] = [(skill, began, repeat(found, skill, began)) for skill, began in stays(found) if inside[0] <= began <= inside[1]]
        out["whole"] = True
    except one_of.Refused as why:
        print("ended early:", why, flush=True)
    return out


def words(held):
    return {True: "HELD", False: "MISSED", None: "NO VERDICT"}[held]


def verdict(days, whole):
    """`days`: one {"moment", "chain", "stays", "questions", "hours", "none_of"} for each stretch."""
    rows = [(day, *row) for day, each in enumerate(days) for row in each["moment"]]
    middle = lambda each: sum(each) / max(1, len(each))
    print("\n| | tokens at a pick of the first kind | at none | names the lamp's pick | another skill there | a skill at none |\n|---|---:|---:|---:|---:|---:|")
    hits, tokens = {}, {}
    for way in ("today", "moment"):
        mine = [row for row in rows if row[4] == way]
        pick, none = ([row for row in mine if row[1] == kind] for kind in ("pick", "none"))
        hits[way] = collections.Counter((row[0], row[2], row[3]) for row in pick if row[5] == row[3])
        tokens[way] = {day: middle([row[6] for row in none if row[0] == day]) for day in range(len(days))}
        other = sum(bool(row[5]) and row[5] != row[3] for row in pick)
        print(f"| `{way}` | {middle([row[6] for row in pick]):.0f} | {middle([row[6] for row in none]):.0f} | {sum(hits[way].values())} of {len(pick)} | {other} | {sum(bool(row[5]) for row in none)} of {len(none)} |")
    every = sorted({(row[0], row[2], row[3]) for row in rows if row[1] == "pick"}, key=str)
    print("\n| a pick of the first kind, moment by moment, of 4 | `today` | `moment` |\n|---|---:|---:|")
    for each in every:
        print(f"| {each[2]} | {hits['today'][each]} | {hits['moment'][each]} |")
    all_stays = [(day, *each) for day, one in enumerate(days) for each in one["stays"]]
    came, more = {}, 0
    for day, one in enumerate(days):
        for n, (skill, began, _) in enumerate(one["stays"]):
            came[day, n] = next((at - began for at, picked, _, _ in one["chain"] if picked == skill and began - BEFORE <= at <= began + AFTER), None)
        own = stays([{"at": at, "pick": picked} for at, picked, _, _ in one["chain"]])
        more += len(own)
    print("\n| what lasts | the lamp's stays | today's own repeat has | `lasting` has | of those the repeat has | later than the lamp, the middle |\n|---|---:|---:|---:|---:|---:|")
    both = both_of = 0
    for skill in sorted({each[1] for each in all_stays}):
        mine = [(came[day, n], again) for day, one in enumerate(days) for n, (name, _, again) in enumerate(one["stays"]) if name == skill]
        there = sorted(max(0, delay) for delay, _ in mine if delay is not None)
        again = [delay is not None for delay, repeated in mine if repeated is not None]
        both, both_of = both + sum(again), both_of + len(again)
        print(f"| {skill} | {len(mine)} | {len(again)} | {len(there)} | {sum(again)} of {len(again)} | {f'{there[len(there) // 2] / 1000:.0f} s' if there else '–'} |")
    said = sorted(wait for one in days for _, _, _, wait in one["chain"] if wait is not None)
    asked = sum(len(one["chain"]) for one in days)
    print(f"\nminutes till the next look, as `lasting` said: {said[len(said) // 4]:.0f} · {said[len(said) // 2]:.0f} · {said[len(said) * 3 // 4]:.0f} (a quarter, the middle, three quarters), the commonest {collections.Counter(said).most_common(1)[0][0]:.0f} in {collections.Counter(said).most_common(1)[0][1]}, {asked - len(said)} of {asked} without" if said else f"\n`lasting` said no minutes in {asked} answers")
    print("\n| an hour | questions | tokens |\n|---|---:|---:|")
    hours = max(1e-9, sum(one["hours"] for one in days))
    today = sum(one["questions"] * tokens["today"][day] for day, one in enumerate(days)) / hours
    moment = sum(one["questions"] * tokens["moment"][day] for day, one in enumerate(days)) / hours
    lasting = sum(tokens_ for one in days for _, _, tokens_, _ in one["chain"]) / hours
    fewer = sum(one["questions"] * tokens["moment"][day] * one["happened"] / max(1, one["with_moment"]) for day, one in enumerate(days)) / hours
    print(f"| `today` | {sum(one['questions'] for one in days) / hours:.0f} | {today:.0f} |\n| `moment*` | {sum(one['happened'] for one in days) / hours:.0f} | {fewer:.0f} |\n| `moment` | {sum(one['with_moment'] for one in days) / hours:.0f} | {moment:.0f} |\n| `lasting` | {asked / hours:.0f} | {lasting:.0f} |")
    lost = [each for each in every if hits["today"][each] >= 3 and hits["moment"][each] < 2]
    one = sum(hits["moment"].values()) >= sum(hits["today"].values()) - 3 and not lost if whole and len(every) >= 5 else None
    two = both >= 0.9 * both_of - 1e-9 if whole and both_of >= 10 else None
    three = more <= len(all_stays) if whole and all_stays else None
    four = moment + lasting <= today / 2 if whole and today else None
    print(f"\n- no pick of a moment lost **{words(one)}** ({sum(hits['moment'].values())} against {sum(hits['today'].values())}, {len(lost)} lost) · nine of ten that last within three minutes **{words(two)}** ({both} of {both_of}) · no more of them than the lamp had **{words(three)}** ({more} against {len(all_stays)}) · at most half of today's tokens **{words(four)}** ({100 * (moment + lasting) / max(1, today):.0f} of 100)")
    kept = collections.Counter({each: much for each, much in hits["moment"].items() if each[1] not in days[each[0]]["left_out"]})
    lost = [each for each in every if hits["today"][each] >= 3 and kept[each] < 2]
    star = sum(kept.values()) >= sum(hits["today"].values()) - 3 and not lost if one is not None else None
    half = fewer + lasting <= today / 2 if four is not None else None
    print(f"- with `moment*` in its place: no pick of a moment lost **{words(star)}** ({sum(kept.values())}, {len(lost)} lost, {sum(len(one['left_out']) for one in days)} picks at a question it leaves out) · at most half of today's tokens **{words(half)}** ({100 * (fewer + lasting) / max(1, today):.0f} of 100)")
    return one, two, three, four, star, half


def head(found, day):
    of_moment = [bool(split(one)[0]) for one in found]
    new = happened(found)
    picks = [so for one, so in zip(found, new) if one["pick"] and one["pick"] not in LASTS]
    return {"day": day, "questions": len(found), "with_moment": sum(of_moment), "happened": sum(so and there for so, there in zip(new, of_moment)), "left_out": [n for n, so in enumerate(picks) if not so], "hours": (found[-1]["at"] - found[0]["at"]) / 3_600_000}


def summed(paths):
    days, parts, whole = {}, collections.defaultdict(set), True
    for path in paths:
        lines = [line for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("PART ")]
        if not lines:
            whole = False
            continue
        part = json.loads(lines[-1][5:])
        name = json.dumps(part["head"], sort_keys=True)
        day = days.setdefault(name, {**part["head"], "moment": [], "chain": [], "stays": []})
        for what in ("moment", "chain", "stays"):
            day[what] += part[what]
        whole = whole and part["whole"]
        parts[name].add(tuple(part["part"]))
    if not days:
        sys.exit("NOTHING READ: no part has its last line")
    whole = whole and all(each == {(n + 1, len(each)) for n in range(len(each))} for each in parts.values())
    for day in days.values():
        day["chain"].sort(key=lambda each: each[0])
    print(f"parts: {len(paths)}, days: {len(days)}, whole: {whole}")
    return verdict(list(days.values()), whole)


def test():
    assert minutes("none\nlook again in 9 min") == 9 and minutes("none; Look again in 1 h.") == 60 and minutes("none") is None
    system = "These are your skills:\n- quiet-focus: a word\n- stuffy-air: the air\n- new-one: new\n\nHas it come? Answer with its name; or with: none"
    def moment(n, pick=None, names=("quiet-focus", "stuffy-air", "new-one")):
        listed = "\n".join(line for line in system.split("\n\n")[0].split("\n") if not line.startswith("- ") or line[2:].split(":")[0] in names) + "\n\n" + system.split("\n\n")[1]
        return {"at": n * 10_000, "pick": pick, "offered": list(names), "parts": [listed, "Page.", "", "Now:\n"], "messages": [{"role": "system", "content": listed + "\n\nPage."}, {"role": "user", "content": f"Moment {n}."}]}
    assert split(moment(0)) == (["quiet-focus", "new-one"], ["stuffy-air"])
    lasting = ask(moment(0), ["stuffy-air"], True)[0]["content"]
    assert "quiet-focus" not in lasting and "- stuffy-air: the air" in lasting and "look again in N min" in lasting and lasting.endswith("Page.") and ask(moment(0), split(moment(0))[0])[0]["content"].count("or with: none") == 1
    text = lambda said, names=("a",): {"messages": [{"content": said}], "offered": names}
    assert happened([text("9:04 They sit for 45 min."), text("9:05 They sit for 1 h."), text("9:06 They sit for 1 h.", ("a", "b")), text("9:06 They stand for 1 min.", ("a", "b"))]) == [True, False, True, True]
    # The air is on offer from 100 to 400; the lamp picked it at 100, 110 and 300: two stays. A head came up at 20, 40, 60, 80 and 95.
    ups = (20, 40, 60, 80, 95)
    found = [moment(n, "quiet-focus" if n in ups else "stuffy-air" if n in (100, 110, 300) else None, ("quiet-focus", "stuffy-air") if 100 <= n <= 400 else ("quiet-focus", "new-one")) for n in range(480)]
    assert stays(found) == [("stuffy-air", 1_000_000), ("stuffy-air", 3_000_000)]
    real, seen = one_of.one_call, collections.Counter()
    def made_up(messages, effort):
        n = int(messages[1]["content"].split()[1].rstrip("."))
        if "look again in N min" in messages[0]["content"]:
            seen["lasting"] += 1
            return ("stuffy-air: it turned\nlook again in 30 min" if n < 150 else "stuffy-air: still\nlook again in 5 min" if n >= 280 else "none\nlook again in 5 min"), 100, False, 1.0
        both = "stuffy-air" in messages[0]["content"]
        return ("quiet-focus: now" if n in ups else "stuffy-air: now" if both and n in (102, 300) else "none"), 300 if both else 60, False, 1.0
    one_of.one_call = made_up
    try:
        assert repeat(found, "stuffy-air", 1_000_000) == 20_000 and repeat(found, "stuffy-air", 2_000_000) is None
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as shown:
            paths = []
            for part in (1, 2):
                out = count(found, (part, 2))
                paths.append(pathlib.Path(folder, f"{part}.txt"))
                paths[-1].write_text("PART " + json.dumps({"part": (part, 2), "head": head(found, "a"), **out}) + "\n")
            held = summed(paths)
            # Every made-up moment differs by its number alone, so `moment*` leaves these picks out and says so.
            assert held[0] is True and held[4] is False and "5 picks at a question it leaves out" in shown.getvalue(), shown.getvalue()
            assert "| stuffy-air | 2 | 2 | 2 | 2 of 2 |" in shown.getvalue(), shown.getvalue()
            assert set(summed(paths[:1])) == {None}
        # Once as it comes on offer, and then only by its own minutes.
        with_all = chain(found)
        assert with_all[0][0] == 1_000_000 and with_all[1][0] == 1_000_000 + 30 * MIN and len(with_all) < 10, with_all
    finally:
        one_of.one_call = real
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("moments", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--part", default="1/1")
    given.add_argument("--check", action="store_true")
    given.add_argument("--sum", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.sum:
        summed(given.sum)
        return None
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sieve.read(given.moments, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    ask(found[0], LASTS, True)
    picks, others = plan(found)
    its = head(found, given.day)
    by = collections.Counter(skill for skill, _ in stays(found))
    print(f"{its['questions']} answered skill questions in {its['hours']:.1f} h, {its['with_moment']} with a skill of a moment on offer, {its['happened']} of them where more than time had gone by; {len(picks)} picks of the first kind, {len(its['left_out'])} where only time had: {dict(collections.Counter(one['pick'] for _, one, _ in picks))}; stays of the second: {dict(by)}")
    print(f"calls: {8 * len(picks) + 2 * len(others)} for the first kind; for the second as many as it says itself, and at most {sum(1 for skill, began in stays(found) for one in found if began <= one['at'] <= began + AFTER)} for today's own repeat", flush=True)
    if given.check:
        return None
    part = tuple(map(int, given.part.split("/")))
    print("PART " + json.dumps({"part": part, "head": its, **count(found, part)}))
    return None


if __name__ == "__main__":
    main()
