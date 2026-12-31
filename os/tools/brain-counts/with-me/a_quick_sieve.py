#!/usr/bin/env python3
"""Is it worth thinking about a skill just now? "Does a skill fit?" thinks aloud before nearly every "none", and that is half of all our Qwen writes for a lamp (80,700 of 174,700 tokens, 31 December, 13:30, 8254359871 on #13331).
Without thinking it names nothing (2 of 108, print 4693). So the PM, 8254360104: one short question before it, without thinking, that needn't choose: which comes nearest, and how near. Only then today's question, as it is.

    python3 -B a_quick_sieve.py MOMENTS --day YYYY-MM-DD --from HH:MM --to HH:MM --check                                 how many moments and calls; no model, no key
    KEY=... python3 -B a_quick_sieve.py MOMENTS --day ... --from ... --to ... --today PRINT --part 1/4 > PART1           asks our Qwen, one at a time; URL and MODEL as with `with_me.py`
    python3 -B a_quick_sieve.py --today PRINT --sum PART1 PART2 PART3 PART4
    python3 -B a_quick_sieve.py --test

MOMENTS: the file `moments-....json` that `1711-behind_the_thought.py` has kept beside itself, or a record's folder with `day.*.jsonl`. PRINT: `1946-4693-pm-behind-the-thought-sum.txt`: how often today's question named the lamp's pick at each of
its 27 moments, 8 times asked; nothing of that is asked again. **The moments are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways**, each without thinking aloud, over the same skills, page, day and now, word for word as the lamp asked:
- `nearest`: the name of the one that comes nearest, and far, near or there. Far is held back.
- `doing`: first in at most ten words what they are in the middle of and what has just changed, then the same.
- `weighed`: Quiet's (8254371917): in four short lines the nearest, what speaks for it, what against it, and how near. The job's own paragraph stands before it; its examples don't, as most of them answer "none".
- `worth`: whether a closer look now would find that the moment for one has come: look or rest, and the name. Rest is held back.
An answer that can't be read goes through: whatever breaks costs time and no skill.

**The moments:** every one that brought a skill in that stretch, twice each way; the 27 of print 4693 four times; of these the sure ones (named in 6 of 8 and more) eight times; and 96 that brought none, once each.

**Bars, set on 31 December, 20:00, before any call.** A way is worth building if
1. every sure moment gets through each time;
2. of the 27 moments' 108 as many are named through it as by today's question alone, less three (its hits there, times how often the moment gets through);
3. of all that the lamp picked in the stretch at least 19 of 20 get through. *The sure ones are five; most picks are of moments where the question says so one time in three, and those are skills people got as well;*
4. at least half of the moments that brought none are held back.
A part that isn't whole, or a print that doesn't fit the moments: no verdict on what hangs on it."""
import argparse, collections, contextlib, datetime, io, json, pathlib, re, sys, tempfile, time  # noqa: E401

import a_shorter_skill_question as shorter
import what_never_changes_first as w
from with_me import ZONE

HOW_NEAR = """You are told your day so far and how things are now. One of these skills always comes nearest to this moment. Say which, and how near:
- far: nothing of what it is for is so just now.
- near: something of what it is for is so, and only a closer look can tell whether this is the time.
- there: what it is for has just come, or has been so for a while and nobody has said so.
The closer look comes right after, and weighs whether they would be glad of it now. Here it counts only that no moment is missed that is worth that look."""
ASK = {
    "nearest": (HOW_NEAR + "\nAnswer with its name, a colon, and one word: far, near or there.", "Which of your skills comes nearest just now, and how near: far, near or there?"),
    "doing": (HOW_NEAR + "\nAnswer in two lines. The first: in at most ten words, what they are in the middle of and what has just changed. The second: its name, a colon, and one word: far, near or there.",
              "First what they are in the middle of and what has just changed. Then, on a line of its own: which of your skills comes nearest just now, and how near: far, near or there?"),
    "weighed": ("""Which one of them comes nearest just now? One always does. Answer with these four short lines and nothing else:
nearest: its name
for it: what of all you were told speaks for it just now, in at most eight words
against it: what speaks against it, in at most eight words
how near: far, near or there""", "Which one of them comes nearest just now, and how near? Answer with the four short lines."),
    "worth": ("""You are told your day so far and how things are now. Soon you may weigh with care whether the moment one of these skills is for has come. That takes long, and in most moments nothing would come of it.
Would it now? Look, if something of what one of them is for is so, or has been so for a while and nobody has said so. Rest, if nothing is.
Answer with one word, look or rest, then a colon, and the name of the one that comes nearest.""", "Look or rest, and which of your skills comes nearest?"),
}
WAYS, HELD_BACK = tuple(ASK), {"far", "rest"}
SAID = re.compile(r"\b(far|near|there|look|rest)\b")
NONE_OF_THEM = " Most of the time none is. Answer with its name"
OTHERS, SURE, OF, MOST = 96, 6, 8, 160
TODAY_WRITES = 91_300 / 292  # Tokens of a skill question with its thinking, 13:30 to 14:30, by the journal (8254359871).
LETTERS_A_TOKEN = 3.7


def ask(one, way):
    skills, page = one["parts"][0].split("\n\n")[0], one["parts"][1]
    job, last = ASK[way]
    if way == "weighed":
        its_job, found, _ = one["parts"][0].partition(NONE_OF_THEM)
        if not found:
            sys.exit("the job isn't worded as we know: " + NONE_OF_THEM)
        job = its_job.partition("\n\n")[2] + "\n\n" + job
    return [{"role": "system", "content": skills + "\n\n" + job + ("\n\n" + page if page else "")}, {"role": "user", "content": one["messages"][-1]["content"].rstrip("\n") + "\n\n" + last}]


def through(text, way):
    """Whether today's question would follow: what the last line says, and yes where that can't be read."""
    known = {"look", "rest"} if way == "worth" else {"far", "near", "there"}
    last = ([line for line in (text or "").lower().split("\n") if line.strip()] or [""])[-1]
    last = last.partition(":")[0] if way == "worth" else last.rpartition(":")[2]
    # A skill's own name may hold such a word: "rest-your-eyes".
    said = [word for word in SAID.findall(re.sub(r"[a-z0-9_]+(?:-[a-z0-9_]+)+", " ", last)) if word in known]
    return (said[-1] not in HELD_BACK, said[-1]) if len(set(said)) == 1 else (True, None)


def named(text, offered):
    """The skill it says comes nearest: the first on offer in its answer. Another than the lamp's own pick is no fault, as today's question chooses among all of them after it."""
    return next((word for word in re.findall(r"[a-z0-9_-]+", (text or "").lower()) if word in offered), None)


def read(source, since, until):
    """Every question with a whole answer, by time; from the PM's file only those that stood behind a thought, as that count took them."""
    source = pathlib.Path(source)
    if source.is_dir():
        found = [one for one in shorter.moments(source, since, until)[0] if w.job(one["parts"])]
        return found
    found = [one for one in json.loads(source.read_text(encoding="utf-8"))[0] if one.get("behind") and since <= one["at"] < until]
    for one in found:
        one["parts"] = shorter.cut([each["content"] for each in one["messages"]])
    return sorted(found, key=lambda one: one["at"])


def todays(path):
    """{skill: [how often of 8 today's question named it, moment by moment]} from print 4693."""
    out, on = collections.defaultdict(list), False
    for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines():
        on = line.startswith("| the lamp's pick, moment by moment |") or on and line.startswith("|")
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        if on and len(cells) >= 3 and cells[1].isdigit():
            out[cells[0]].append(int(cells[1]) + int(cells[2]))
    return dict(out)


def plan(found, today):
    """[(n, the moment, how often)] for the picks, the same for the others, {n: today's hits of 8} for those of the print; the last is None where the print is of other moments."""
    picks = [one for one in found if one["pick"]]
    number = {id(one): n for n, one in enumerate(picks)}
    hits = collections.defaultdict(list)
    for one in w.few(picks, 4):
        hits[one["pick"]].append(number[id(one)])
    fits = {skill: len(each) for skill, each in hits.items()} == {skill: len(each) for skill, each in today.items()}
    known = {n: hit for skill, each in hits.items() for n, hit in zip(each, today[skill])} if fits else None
    often = lambda n: 2 if n not in (known or {}) else OF if known[n] >= SURE else 4
    return [(n, one, often(n)) for n, one in enumerate(picks)], [(n, one, 1) for n, one in enumerate(shorter.spread([one for one in found if not one["pick"]], OTHERS))], known


def one_call(messages):
    for wait in (5, 20, None):
        try:
            return shorter.call(messages, "none", MOST)
        except w.FAILS as why:
            if wait is None or getattr(why, "code", 500) < 500:
                return None
            print("asked once more:", type(why).__name__, flush=True)
            time.sleep(wait)


def count(picks, others, part):
    at, most = part
    jobs = [(kind, n, one) for kind, each in (("pick", picks), ("other", others)) for n, one, often in each if n % most == at - 1 for _ in range(often)]
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    print(f"part {at} of {most}: {len(jobs) * len(WAYS)} calls", flush=True)
    sums, late = collections.Counter(), 0
    for turn, (kind, n, one) in enumerate(jobs):
        for step in range(len(WAYS)):
            way = WAYS[(step + turn) % len(WAYS)]
            answer = one_call(ask(one, way))
            if answer is None:
                late += 1
                print("call failed three times, or was refused", flush=True)
                if late > 1:
                    return sums, False
                continue
            goes, word = through(answer[0], way)
            add(sums, way, kind, n, goes, word is not None, len(answer[0]), answer[3])
            sums[way, "word", kind, word or "not to be read"] += 1
            sums[way, "right"] += kind == "pick" and named(answer[0], one["offered"]) == one["pick"]
    return sums, not late


def add(sums, way, kind, n, goes, could, letters, took):
    for what, much in ((("asked", kind, n), 1), (("through", kind, n), goes), (("calls",), 1), (("unread",), not could), (("letters",), letters), (("ms",), int(took * 1000))):
        sums[(way,) + what] += int(much)


def share(sums, way, kind, n):
    asked = sums[way, "asked", kind, n]
    return sums[way, "through", kind, n] / asked if asked else None


def verdict(sums, picks, others, known, whole):
    """`picks`: {n: skill}; `others`: how many. Prints both tables, returns {way: its four bars}."""
    print("\n| way | seconds, each | letters written, each | not to be read | sure moments, each time | of the 27's named through it | of all the lamp's picks through | of those with none held back | our Qwen writes, today = 100 |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    held = {}
    for way in WAYS:
        calls = max(1, sums[way, "calls"])
        rate = {n: share(sums, way, "pick", n) for n in picks}
        none = [share(sums, way, "other", n) for n in range(others)]
        full = whole and None not in rate.values() and None not in none and calls > 1
        rate, none = {n: each or 0 for n, each in rate.items()}, [1 if each is None else each for each in none]
        sure = [n for n, hit in (known or {}).items() if hit >= SURE]
        got, alone = (sum(hit * by(n) for n, hit in (known or {}).items()) / 2 for by in (lambda n: rate[n], lambda n: 1))
        kept, back = sum(rate.values()) / max(1, len(rate)), 1 - sum(none) / max(1, len(none))
        letters = sums[way, "letters"] / calls
        writes = 100 * (letters / LETTERS_A_TOKEN / TODAY_WRITES + 1 - back)
        lost = sum(rate[n] < 1 for n in sure)
        held[way] = (None if not full or len(sure) < 3 else not lost, None if not full or not known else got >= alone - 3 - 1e-9, None if not full or not rate else kept >= 0.95 - 1e-9, None if not full or not none else back >= 0.5 - 1e-9)
        print(f"| `{way}` | {sums[way, 'ms'] / 1000 / calls:.1f} | {letters:.0f} | {sums[way, 'unread']} of {sums[way, 'calls']} | {len(sure) - lost} of {len(sure)} | {got:.0f} of {alone:.0f} | {100 * kept:.0f} of 100 | {100 * back:.0f} of 100 | {writes:.0f} |")
    print("\n| the lamp's pick | moments | " + " | ".join(f"`{way}`" for way in WAYS) + " |\n|---|---:|" + "---:|" * len(WAYS))
    for skill in sorted(set(picks.values())):
        mine = [n for n in picks if picks[n] == skill]
        print(f"| {skill} | {len(mine)} | " + " | ".join(f"{100 * sum(share(sums, way, 'pick', n) or 0 for n in mine) / len(mine):.0f} of 100" for way in WAYS) + " |")
    words = ("far", "near", "there", "rest", "look", "not to be read")
    print("\n| how often each word came: at the lamp's picks · at those with none | " + " | ".join(words) + " | the lamp's own pick is the nearest |\n|---|" + "---:|" * (len(words) + 1))
    for way in WAYS:
        asked = sum(sums[way, "word", "pick", word] for word in words)
        print(f"| `{way}` | " + " | ".join(f"{sums[way, 'word', 'pick', word]} · {sums[way, 'word', 'other', word]}" for word in words) + f" | {sums[way, 'right']} of {asked} |")
    say = {True: "HELD", False: "MISSED", None: "NO VERDICT"}
    print()
    for way in WAYS:
        a, b, c, d = (say[each] for each in held[way])
        print(f"- `{way}`: every sure moment gets through **{a}** · as many named of the 27's **{b}** · 19 of 20 of all picks **{c}** · half of the others held back **{d}**")
    return held


def summed(paths, today):
    sums, all_whole, seen, head = collections.Counter(), True, set(), None
    for path in paths:
        lines = [line for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.startswith("PART ")]
        if not lines:
            all_whole = False
            continue
        part = json.loads(lines[-1][5:])
        if head not in (None, part["head"]):
            sys.exit("the parts are of different moments")
        head = part["head"]
        all_whole &= part["whole"]
        seen.add(tuple(part["part"]))
        sums.update({tuple(key): much for key, much in part["sums"]})
    if head is None:
        sys.exit("NOTHING READ: no part has its last line")
    known = {int(n): hit for n, hit in head["known"].items()} if head["known"] is not None else None
    whole = all_whole and seen == {(n + 1, len(seen)) for n in range(len(seen))}
    print(f"parts: {len(paths)}, whole: {whole}")
    return verdict(sums, {int(n): skill for n, skill in head["picks"].items()}, head["others"], known, whole)


def test():
    assert through("sip-of-water: far", "nearest") == (False, "far") and through("**stand-up**: There.", "nearest") == (True, "there")
    assert through("They type on; nothing is near.\nrest-your-eyes: far", "doing") == (False, "far")
    assert through("rest: rest-your-eyes", "worth") == (False, "rest") and through("look: stand-up", "worth") == (True, "look")
    four = "nearest: stand-up\nfor it: they sat for long\nagainst it: they are near the end\nhow near: "
    assert through(four + "far", "weighed") == (False, "far") and through(four + "near", "weighed") == (True, "near") and named(four, {"stand-up", "sip-of-water"}) == "stand-up"
    assert through(four, "weighed") == (True, None)
    for broken in ("", None, "none", "sip-of-water", "near or far"):
        assert through(broken, "nearest") == (True, None), broken
    base = {"messages": [{"role": "system", "content": "x"}, {"role": "user", "content": "Now:\nIt is 9:47.\n"}], "parts": ["These are your skills:\n- sip-of-water: a sip\n- stand-up: a break\n\nYou are told a thing. Has it come? Most of the time none is. Answer with its name, or with: none", "Ana likes tea.", "", "Now:\nIt is 9:47.\n"]}
    system, user = (each["content"] for each in ask(base, "nearest"))
    assert system.startswith("These are your skills:\n- sip-of-water: a sip\n- stand-up: a break\n\nYou are told your day") and system.endswith("far, near or there.\n\nAna likes tea.") and "with: none" not in system
    weighed = ask(base, "weighed")[0]["content"]
    assert "You are told a thing. Has it come?\n\nWhich one of them" in weighed and weighed.endswith("near or there\n\nAna likes tea.") and "none is" not in weighed
    assert user.startswith("Now:\nIt is 9:47.\n\nWhich of your skills")
    found = [{**base, "offered": ["sip-of-water", "stand-up"], "at": n, "pick": "sip-of-water" if n < 9 else "stand-up" if n < 12 else None} for n in range(300)]
    with tempfile.TemporaryDirectory() as folder:
        sheet = pathlib.Path(folder, "print.txt")
        sheet.write_text("| way | x |\n|---|---:|\n| `today` | 5 |\n\n| the lamp's pick, moment by moment | today | again | behind |\n|---|---:|---:|---:|\n" + "".join(f"| {skill} | {a} | {b} | 0 |\n" for skill, a, b in [("sip-of-water", 4, 4), ("sip-of-water", 1, 0), ("sip-of-water", 3, 3), ("sip-of-water", 0, 0), ("stand-up", 4, 2), ("stand-up", 0, 1), ("stand-up", 2, 2)]))
        today = todays(sheet)
        assert today == {"sip-of-water": [8, 1, 6, 0], "stand-up": [6, 1, 4]}, today
        picks, others, known = plan(found, today)
        assert known == {0: 8, 2: 1, 4: 6, 6: 0, 9: 6, 10: 1, 11: 4} and [often for _, _, often in picks] == [8, 2, 4, 2, 8, 2, 4, 2, 2, 8, 4, 4] and len(others) == OTHERS, (known, picks)
        assert plan(found, {"stand-up": [1]})[2] is None
        answers = {"nearest": lambda one: "sip-of-water: near" if one["pick"] or one["at"] % 2 else "stand-up: far", "doing": lambda one: "They type.\nstand-up: far", "weighed": lambda one: four + "far", "worth": lambda one: "look: stand-up"}
        real = shorter.call
        def call(messages, effort, most):
            assert effort == "none"
            way = next(way for way in WAYS if ASK[way][1] in messages[1]["content"] and ASK[way][0] in messages[0]["content"])
            return answers[way](now), 0, 0, 0.5
        shorter.call = call
        paths = []
        try:
            for part in range(1, 5):
                real_ask = globals()["ask"]
                def asks(one, way):
                    nonlocal now
                    now = one
                    return real_ask(one, way)
                now, globals()["ask"] = None, asks
                quiet = io.StringIO()
                with contextlib.redirect_stdout(quiet):
                    sums, whole = count(picks, others, (part, 4))
                globals()["ask"] = real_ask
                paths.append(pathlib.Path(folder, f"{part}.txt"))
                paths[-1].write_text(quiet.getvalue() + last_line(sums, whole, (part, 4), picks, others, known))
        finally:
            shorter.call = real
        shown = io.StringIO()
        with contextlib.redirect_stdout(shown):
            held = summed(paths, today)
            short = summed(paths[:3], today)
        half = sum(one["at"] % 2 == 0 for _, one, _ in others) >= OTHERS / 2
        assert held == {"nearest": (True, True, True, half), "doing": (False, False, False, True), "weighed": (False, False, False, True), "worth": (True, True, True, False)}, (held, shown.getvalue())
        assert set(short["nearest"]) == {None}
    print("test: green")


def last_line(sums, whole, part, picks, others, known):
    head = {"picks": {n: one["pick"] for n, one, _ in picks}, "others": len(others), "known": known}
    return "PART " + json.dumps({"part": part, "whole": whole, "head": head, "sums": [[list(key), much] for key, much in sums.items()]}) + "\n"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("moments", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--today", help="print 4693")
    given.add_argument("--part", default="1/1")
    given.add_argument("--check", action="store_true")
    given.add_argument("--sum", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    today = todays(given.today) if given.today else {}
    if given.sum:
        return summed(given.sum, today)
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = read(given.moments, ms(given.begin), ms(given.to))
    picks, others, known = plan(found, today)
    calls = sum(often for _, _, often in picks + others) * len(WAYS)
    print(f"{len(found)} answered skill questions, {len(picks)} with a pick, {len(others)} others; {calls} calls in all parts. " + ("The print's moments are among them." if known is not None else "THE PRINT IS OF OTHER MOMENTS: no verdict on the sure ones and the 27."), flush=True)
    if not picks or not others:
        sys.exit("NOTHING READ: no such question in that time")
    # Each text is put together once before any call, so that none ends the run halfway.
    letters = [sum(len(each["content"]) for each in ask(one, way)) for _, one, _ in picks + others for way in WAYS]
    if given.check:
        return print(f"every text can be put together; letters each, the middle: {sorted(letters)[len(letters) // 2]}")
    part = tuple(map(int, given.part.split("/")))
    sums, whole = count(picks, others, part)
    print(last_line(sums, whole, part, picks, others, known), end="")
    return None


if __name__ == "__main__":
    main()
