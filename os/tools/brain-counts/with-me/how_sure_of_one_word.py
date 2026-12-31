#!/usr/bin/env python3
"""Is it worth thinking about a skill just now, read from how sure our Qwen is of one word? Asked for yes or no it lost picks or held nothing back (print 4701), and no wording makes its thinking shorter (print 4705).
The server can give the odds of each word it might have written (`logprobs`). So the PM, 8256182051 on #13331: one word written, and out of its odds the whole curve.

    python3 -B how_sure_of_one_word.py MOMENTS --day YYYY-MM-DD --from HH:MM --to HH:MM --today PRINT --check                          how many calls; no model, no key
    KEY=... python3 -B how_sure_of_one_word.py MOMENTS --day ... --from ... --to ... --today PRINT --part 1/2 > PART1                 the first day; asks our Qwen, one at a time
    python3 -B how_sure_of_one_word.py --sum PART1 PART2 > FIRST
    KEY=... python3 -B how_sure_of_one_word.py RECORD --day ... --from ... --to ... --points FIRST --part 1/2 > SECOND1               another day, only for the ways that held on the first
    python3 -B how_sure_of_one_word.py --points FIRST --sum SECOND1 SECOND2
    python3 -B how_sure_of_one_word.py --test

MOMENTS, RECORD and PRINT as in `a_quick_sieve.py`. **The moments are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways**, none thinks aloud, each writes one word:
- `worth`: the sieve's words, without the name behind it: look or rest.
- `nearest`: the sieve's words, without the name before it: far, near or there. Its odds are those of near and there against far.
- `asked`: today's question word for word. Its odds are those of any skill on offer against "none". *Without thinking it says "none" nearly always; how nearly is what's read here.*
How sure it is: the logarithm of those odds. 0 is as likely as not, 2.3 ten to one for looking, -2.3 ten to one against. An answer that can't be read goes through.

**The moments:** every one that brought a skill, twice each way, the sure ones of print 4693 eight times; and 96 that brought none, twice. On the second day at most 100 with a skill, spread over the day.

**The working point** is set on the first day alone: the highest at which every sure moment gets through each time, and 98 of 100 of the picks. On the second day it is only read. *It's where a detector is set, as the ear's for its name: which skill, and whether any, stays with the question behind it.*

**Bars, set on 31 December, 21:20, before any call:**
1. first day: at that point at least half of the moments that brought none are held back;
2. second day, at the same point: at least half of them again;
3. second day: at least 98 of 100 of the picks get through;
4. second day: no sure moment is held back. *Which are sure isn't known there, so each pick that is held back is put to today's question eight times: named in 6 and more, it was one.*
A part that isn't whole, a print of other moments: no verdict."""
import argparse, collections, contextlib, datetime, io, json, math, os, pathlib, sys, tempfile, time, urllib.request  # noqa: E401

import a_quick_sieve as sieve
import a_shorter_skill_question as shorter
import a_shorter_thinking as one_of
import what_never_changes_first as w
from with_me import LAMP, ZONE

NAME_TOO = "Answer with one word, look or rest, then a colon, and the name of the one that comes nearest."
ASK = {
    "worth": (sieve.ASK["worth"][0].replace(NAME_TOO, "Answer with one word: look or rest."), "Look or rest?"),
    "nearest": (sieve.HOW_NEAR + "\nAnswer with one word, for the one that comes nearest: far, near or there.", "How near is the one of your skills that comes nearest just now: far, near or there?"),
}
WAYS = ("worth", "nearest", "asked")
OTHERS, AT_MOST, THROUGH, HALF = 96, 100, 0.98, 0.5
GOES_THROUGH = 1_000.0  # In place of odds that can't be read.


class NoOdds(Exception):
    pass


def words(way, offered):
    """(the words that say yes, those that say no)"""
    return {"worth": (("look",), ("rest",)), "nearest": (("near", "there"), ("far",))}.get(way) or (tuple(offered), ("none",))


def ask(one, way):
    if way == "asked":
        return one["messages"]
    job, last = ASK[way]
    page = one["parts"][1]
    system = one["parts"][0].split("\n\n")[0] + "\n\n" + job + ("\n\n" + page if page else "")
    return [{"role": "system", "content": system}, {"role": "user", "content": one["messages"][-1]["content"].rstrip("\n") + "\n\n" + last}]


def side(token, yes, no):
    """Which of the two a token begins or is: True, False, or None for neither or both."""
    token = token.strip(" \n\t*\"'`").lower()
    is_ = lambda each: bool(token) and any(word.startswith(token) or token.startswith(word) for word in each)
    a, b = is_(yes), is_(no)
    return None if a == b else a


def sure(content, yes, no):
    """The logarithm of the odds for yes, at the first place where it wrote one of the words; None if there's none. What isn't among the listed is at most as likely as the last of them."""
    for place in content:
        listed = place.get("top_logprobs") or []
        if side(place["token"], yes, no) is None or not listed:
            continue
        least = min(each["logprob"] for each in listed)
        a, b = ([math.exp(each["logprob"]) for each in listed if side(each["token"], yes, no) is wanted] or [math.exp(least)] for wanted in (True, False))
        return math.log(max(sum(a), 1e-30)) - math.log(max(sum(b), 1e-30))
    return None


def call(messages):
    """The places it wrote, each with the odds of what might have stood there, and how long it took."""
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": "none", "temperature": 0, "max_tokens": 6, "logprobs": True, "top_logprobs": 20, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60) as response:
        said = json.load(response)
    content = (said["choices"][0].get("logprobs") or {}).get("content")
    if not content or not any(place.get("top_logprobs") for place in content):
        raise NoOdds
    return content, time.monotonic() - began


def one_call(messages):
    for wait in (5, 20, None):
        try:
            return call(messages)
        except w.FAILS as why:
            code = getattr(why, "code", 500)
            if code < 500 and code != 429:
                raise one_of.Refused(str(code)) from why
            if wait is None:
                return None
            print("asked once more:", type(why).__name__, flush=True)
            time.sleep(wait)


def plan(found, today, second):
    """[(kind, n, moment, how often)]"""
    picks = [one for one in found if one["pick"]]
    known = {} if second else sieve.plan(found, today)[2]
    if second:
        picks = shorter.spread(picks, AT_MOST)
    others = shorter.spread([one for one in found if not one["pick"]], OTHERS)
    is_sure = lambda n: (known or {}).get(n, 0) >= sieve.SURE
    return [("sure" if is_sure(n) else "pick", n, one, 8 if is_sure(n) else 2) for n, one in enumerate(picks)] + [("none", n, one, 2) for n, one in enumerate(others)], known is not None


def count(moments, part, points):
    """{way: {"kind n": [how sure, each time]}}, what today's question said of the picks held back, seconds, whether whole."""
    at, most = part
    ways = [way for way in WAYS if points is None or way in points]
    jobs = [(kind, n, one) for kind, n, one, often in moments if n % most == at - 1 for _ in range(often)]
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    print(f"part {at} of {most}: {len(jobs) * len(ways)} calls", flush=True)
    odds, weighed, took, late = {way: collections.defaultdict(list) for way in ways}, {}, [], 0
    try:
        for turn, (kind, n, one) in enumerate(jobs):
            for step in range(len(ways)):
                way = ways[(step + turn) % len(ways)]
                said = one_call(ask(one, way))
                if said is None:
                    late += 1
                    print("call failed three times", flush=True)
                    if late > 1:
                        return odds, weighed, took, False
                    continue
                how = sure(said[0], *words(way, one["offered"]))
                odds[way][f"{kind} {n}"].append(GOES_THROUGH if how is None else round(how, 3))
                took.append(round(said[1], 2))
        for n, one in [(n, one) for kind, n, one, _ in moments if kind == "pick" and n % most == at - 1] if points else []:
            if any(how < points[way] for way in ways for how in odds[way].get(f"pick {n}", ())):
                rows = [one_of.answer(one, "today") for _ in range(sieve.OF)]
                if None in rows:
                    return odds, weighed, took, False
                weighed[n] = sum(row[0][1] == one["pick"] for row in rows)
    except one_of.Refused as why:
        print("refused:", why, flush=True)
        return odds, weighed, took, False
    except NoOdds:
        print("THE SERVER GIVES NO ODDS: this can't be counted there", flush=True)
        return odds, weighed, took, False
    return odds, weighed, took, not late


def share(each, point):
    """Of these moments' calls, each moment as much as another, how many are at the point or above."""
    return sum(sum(how >= point for how in one) / len(one) for one in each) / max(1, len(each))


def kinds(odds, *which):
    return [each for name, each in odds.items() if name.split()[0] in which]


def highest(odds, through):
    """The highest point at which every sure moment gets through each time and `through` of all the picks."""
    picks, sure_ones = kinds(odds, "pick", "sure"), kinds(odds, "sure")
    fits = [point for point in {how for one in picks for how in one} if share(picks, point) >= through - 1e-9 and all(how >= point for one in sure_ones for how in one)]
    return max(fits, default=None)


def held_back(odds, point):
    return 1 - share(kinds(odds, "none"), point)


def first(odds, whole, fits, skills, took):
    print(f"\nseconds, each: {sum(took) / max(1, len(took)):.1f}\n\n| way | sure moments | the point, 98 of 100 through | held back of those with none | 100 of 100 | 95 | 90 | 80, sure ones or not | moves between two calls, the most | not to be read |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    out = {}
    for way, each in odds.items():
        picks = kinds(each, "pick", "sure")
        points = {much: highest(each, much / 100) for much in (100, 98, 95, 90)}
        free = sorted(sum(one) / len(one) for one in picks)
        points[80] = free[len(free) // 5] if free else None
        shown = {much: "–" if point is None else f"{100 * held_back(each, point):.0f} of 100" for much, point in points.items()}
        moves = max((max(one) - min(one) for one in each.values()), default=0)
        unread = sum(how == GOES_THROUGH for one in each.values() for how in one)
        point = points[98]
        print(f"| `{way}` | {len(kinds(each, 'sure'))} | {'–' if point is None else f'{point:.2f}'} | **{shown[98]}** | {shown[100]} | {shown[95]} | {shown[90]} | {shown[80]} | {moves:.2f} | {unread} |")
        enough = whole and fits and point is not None and len(kinds(each, "sure")) >= 3
        out[way] = (enough and held_back(each, point) >= HALF - 1e-9 if enough else None, point)
    by_skill(odds, skills, {way: point for way, (_, point) in out.items()})
    print()
    for way, (held, point) in out.items():
        print(f"- `{way}`: half of those with none held back **{word(held)}**")
    for way, (held, point) in out.items():
        if held:
            print(f"POINT {way} {point}")
    return out


def word(held):
    return {True: "HELD", False: "MISSED", None: "NO VERDICT"}[held]


def by_skill(odds, skills, points):
    ways = [way for way in odds if points.get(way) is not None]
    print("\n| the lamp's pick, at that point | moments | " + " | ".join(f"`{way}`" for way in ways) + " |\n|---|---:|" + "---:|" * len(ways))
    for skill in sorted(set(skills.values())):
        mine = [n for n in skills if skills[n] == skill]
        of = lambda way: [each for name, each in odds[way].items() if name.split()[0] != "none" and name.split()[1] in mine]
        print(f"| {skill} | {len(mine)} | " + " | ".join(f"{100 * share(of(way), points[way]):.0f} of 100" for way in ways) + " |")


def second(odds, weighed, whole, skills, points):
    print("\n| way | the point, from the first day | picks through | held back of those with none | picks held back that today's question names, 6 of 8 and more |\n|---|---:|---:|---:|---:|")
    out = {}
    for way, each in odds.items():
        point, picks = points[way], kinds(each, "pick")
        lost = [int(name.split()[1]) for name, one in each.items() if name.startswith("pick") and any(how < point for how in one)]
        sure_ones = [n for n in lost if weighed.get(str(n), 0) >= sieve.SURE]
        print(f"| `{way}` | {point:.2f} | {100 * share(picks, point):.0f} of 100, {len(picks)} moments | {100 * held_back(each, point):.0f} of 100 | {len(sure_ones)} of {len(lost)} |")
        full = whole and picks and kinds(each, "none")
        out[way] = (held_back(each, point) >= HALF - 1e-9, share(picks, point) >= THROUGH - 1e-9, not sure_ones) if full else (None,) * 3
    by_skill(odds, skills, points)
    print()
    for way, (half, picks, none_sure) in out.items():
        print(f"- `{way}`: half held back again **{word(half)}** · 98 of 100 picks through **{word(picks)}** · no sure moment held back **{word(none_sure)}**")
    return out


def points_of(path):
    points = {line.split()[1]: float(line.split()[2]) for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("POINT ")}
    if not points:
        sys.exit("NO WAY HELD ON THE FIRST DAY: there's nothing to read on a second")
    return points


def last_line(counted, part, moments, fits):
    odds, weighed, took, whole = counted
    head = {"skills": {n: one["pick"] for kind, n, one, _ in moments if kind != "none"}, "fits": fits, "asked": sum(often for _, _, _, often in moments)}
    return "PART " + json.dumps({"part": part, "whole": whole, "head": head, "odds": odds, "weighed": weighed, "took": took}) + "\n"


def summed(paths, points):
    odds, weighed, took, whole, seen, head = {}, {}, [], True, set(), None
    for path in paths:
        lines = [line for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("PART ")]
        if not lines:
            whole = False
            continue
        part = json.loads(lines[-1][5:])
        if head not in (None, part["head"]):
            sys.exit("the parts are of different moments")
        head, whole = part["head"], whole and part["whole"]
        seen.add(tuple(part["part"]))
        for way, each in part["odds"].items():
            odds.setdefault(way, {}).update(each)
        weighed.update(part["weighed"])
        took += part["took"]
    if head is None or not any(odds.values()):
        sys.exit("NOTHING READ: no part has an answer in its last line")
    whole = whole and seen == {(n + 1, len(seen)) for n in range(len(seen))} and all(sum(map(len, each.values())) == head["asked"] for each in odds.values())
    print(f"parts: {len(paths)}, whole: {whole}")
    return second(odds, weighed, whole, head["skills"], points) if points else first(odds, whole, head["fits"], head["skills"], took)


def test():
    assert "colon" not in ASK["worth"][0] and ASK["worth"][0].endswith("look or rest.")
    listed = lambda **odds: [{"token": token, "logprob": math.log(p)} for token, p in odds.items()]
    place = lambda token, **odds: {"token": token, "top_logprobs": listed(**odds)}
    skills = ("sip-of-water", "not-feeling-well")
    assert abs(sure([place("rest", rest=0.8, look=0.1, Look=0.1)], *words("worth", ())) - math.log(0.25)) < 1e-9
    assert abs(sure([place("\n", rest=0.5), place("near", near=0.5, there=0.25, far=0.25)], *words("nearest", ())) - math.log(3)) < 1e-9
    # "no" may begin "none" and "not-feeling-well", so it counts for neither.
    assert abs(sure([place("none", none=0.5, no=0.2, sip=0.1, **{"not": 0.15})], *words("asked", skills)) - math.log(0.5)) < 1e-9
    assert sure([place("rest", rest=0.9, x=0.01)], *words("worth", ())) < -4 and sure([place("hm", hm=1.0)], *words("worth", ())) is None
    system = "These are your skills:\n- sip-of-water: a sip\n\nHas it come?"
    base = {"parts": [system, "", "", "Now:\n"], "offered": ["sip-of-water", "stand-up"]}
    found = [{**base, "messages": [{"role": "system", "content": system}, {"role": "user", "content": f"Now:\nMoment {n}.\n"}], "at": n, "pick": "sip-of-water" if n < 10 else None} for n in range(300)]
    real, real_answer = call, one_of.answer
    def made_up(messages):
        n = int(messages[-1]["content"].split("Moment ")[1].split(".")[0])
        last = messages[-1]["content"].rsplit("\n", 1)[-1]
        # `worth` tells the picks from the rest; `nearest` doesn't; `asked` does, but for one pick in ten.
        if last == ASK["worth"][1]:
            p = 0.3 if n < 10 else 0.01 if n % 3 else 0.6
            return [place("rest", rest=1 - p, look=p)], 0.5
        if last == ASK["nearest"][1]:
            return [place("near", near=0.7, far=0.3)], 0.5
        p = 0.001 if n == 9 else 0.2 if n < 10 else 0.002
        return [place("none", none=1 - p, stand=p)], 0.5
    with tempfile.TemporaryDirectory() as folder:
        def played(moments, points, fits=True, parts=2):
            paths = []
            for part in range(1, parts + 1):
                quiet = io.StringIO()
                with contextlib.redirect_stdout(quiet):
                    counted = count(moments, (part, 2), points)
                paths.append(pathlib.Path(folder, f"{part}.txt"))
                paths[-1].write_text(quiet.getvalue() + last_line(counted, (part, 2), moments, fits))
            shown = io.StringIO()
            with contextlib.redirect_stdout(shown):
                out = summed(paths, points)
            pathlib.Path(folder, "first.txt").write_text(shown.getvalue())
            return out, shown.getvalue()
        globals()["call"] = made_up
        one_of.answer = lambda one, way: [("today", "sip-of-water", 1, False, 1.0)]
        try:
            moments, _ = plan(found, {"sip-of-water": [8, 8, 8, 0]}, False)
            assert sum(kind == "sure" for kind, *_ in moments) == 3 and sum(kind == "none" for kind, *_ in moments) == OTHERS
            assert not plan(found, {"stand-up": [1]}, False)[1]
            out, shown = played(moments, None)
            assert out["worth"][0] is True and out["nearest"][0] is False and out["asked"][0] is False, shown
            points = points_of(pathlib.Path(folder, "first.txt"))
            assert list(points) == ["worth"]
            assert played(moments, None, parts=1)[0]["worth"][0] is None
            assert played(moments, None, fits=False)[0]["worth"][0] is None
            later, _ = plan(found, {}, True)
            assert played(later, points)[0] == {"worth": (True, True, True)}
            # A point that lets one pick in ten go: today's question names it each time, so it was a sure one.
            assert played(later, {"asked": math.log(0.1)})[0] == {"asked": (True, False, False)}
            def no_odds(_):
                raise NoOdds
            globals()["call"] = no_odds
            with contextlib.redirect_stdout(io.StringIO()) as quiet:
                assert not count(moments, (1, 2), None)[3] and "NO ODDS" in quiet.getvalue()
        finally:
            globals()["call"], one_of.answer = real, real_answer
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("moments", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--today", help="print 4693, for the first day")
    given.add_argument("--points", help="the first day's sum, for the second")
    given.add_argument("--part", default="1/1")
    given.add_argument("--check", action="store_true")
    given.add_argument("--sum", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    points = points_of(given.points) if given.points else None
    if given.sum:
        summed(given.sum, points)
        return None
    if not given.today and not points:
        sys.exit("--today for the first day, --points for the second")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sieve.read(given.moments, ms(given.begin), ms(given.to))
    moments, fits = plan(found, sieve.todays(given.today) if given.today else {}, bool(points))
    kind = collections.Counter(kind for kind, *_ in moments)
    calls = sum(often for *_, often in moments) * (len(points) if points else len(WAYS))
    print(f"{len(found)} answered skill questions; {kind['pick'] + kind['sure']} moments with a pick, {kind['sure']} of them sure, {kind['none']} with none; {calls} calls of one word in all parts" + ("" if fits else ". THE PRINT IS OF OTHER MOMENTS: no verdict"), flush=True)
    if not kind["none"] or not kind["pick"] + kind["sure"]:
        sys.exit("NOTHING READ: no such question in that time")
    for _, _, one, _ in moments:
        for way in WAYS:
            ask(one, way)
    if given.check:
        return None
    part = tuple(map(int, given.part.split("/")))
    print(last_line(count(moments, part, points), part, moments, fits), end="")
    return None


if __name__ == "__main__":
    main()
