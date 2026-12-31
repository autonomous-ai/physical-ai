#!/usr/bin/env python3
"""Whether a skill fits is asked 160 times an hour among people, and nearly always the answer is "none" (#13331, 31 December). The full thought has read the same a second before, and the pictures. Does it know when one could fit, so that the question goes out only then?

    KEY=… python3 -B the_thought_says_it.py RECORD --from "2026-12-29 08:00" --to "2026-12-30 20:00" [--part 1/4]        our Qwen, one call at a time; URL and MODEL as with `with_me.py`
    python3 -B the_thought_says_it.py RECORD … --check                                                                   no model: how many moments there are, and behind how many picks a thought stands
    python3 -B the_thought_says_it.py --sum PRINT PRINT PRINT PRINT                                                      what the parts found together, and the verdict
    python3 -B the_thought_says_it.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways:** `was`, the thought word for word as it was asked · `line`, the same with every skill's sentence in its opening, where the program would put them, and one line more at the very end, behind the actions: "a skill: none", or its name (last, as Brain Loop asked, 8247035570: a line more in the look had cost it half of what it was there for, by where it stood) · `today`, the question whether a skill fits, word for word as it was asked then.
Whatever name stands in that line brings today's question, which does the choosing: so any name counts, and beside it stands how often it was the right one.
**The picture** isn't in the record, by design. What the thought wrote then as `seeing:` stands in for it, both ways alike. So what only the picture could tell is missing here, and the lamp would do better than this print, not worse.
**The moments:** every one at which a skill was picked, the same skill within ten minutes once, each with the last whole thought before it, at most two minutes old, and with what the question was told of since then set behind its moment, as a thought asked just then would have it: `today` four times, `line` twice, `was` twice; more than forty are spread over the days. And forty-eight thoughts behind which the answer was "none", `line` once and `was` twice.
**When that thought would come** is a matter of its own: of 160 questions in an hour among people 63 went out as others had stopped talking, behind no thought, and of 92 picks on 30 December 9 stood right behind one (prints 4673 and 4674). Such a question would wait for the next thought, or stay as it is.
`--check` prints, without a model, how long after each pick the next thought was asked.
**A moment is a skill's own** where today's question names that skill there in 3 of 4 (Quiet, 8246815066 on #13331): asked again at its own picks it said the same in 73 of 101, so what it names once in four is a throw of the dice.

**Bars, set on 31 December, 13:50, before any run:**
1. a name in at least 9 of 10 of the calls at a skill's own moments, and none of them with no name in both;
2. a name in at most 1 in 5 of the others (the PM's was 5 of 48; the question behind it decides, so that is what it costs and not what it does wrong);
3. over all moments a talk of its own at most 2 times in 48 oftener than without the line, and no more answers without a whole record;
4. (14:03, Brain Loop's condition) what it wishes stays as it was: asked twice without the line, the thought differs from itself in some share of the moments, by the kinds of its actions, the name of its act and whom it heard; with the line it differs from the first of those in at most 1 in 10 more. The words of a talk no script can judge: they aren't.
Under twenty such moments: no verdict on the first."""
import argparse, collections, datetime, json, pathlib, re, sys, tempfile, time, urllib.error  # noqa: E401

import a_shorter_skill_question as shorter
import a_skill_by_its_own as own
import what_never_changes_first as order
import why_a_skill_again as again
import with_me
from with_me import ZONE, of, rows, told

BEFORE_MS, AGAIN_MS, OTHERS, PICKS, FEW = 120_000, 600_000, 48, 40, 20
RECORD = re.compile(r"^At every step, answer with exactly this record and nothing else: (?:eleven|twelve) short lines, then your actions(\.)$", re.M)
SKILLS, ACTS = "Your skills, each with what it is for:\n{}\n\n", "Your acts, by name, and what each shows:\n"
LINE = "a skill: ... (the name of the one whose moment may just have come, by what its sentence says; you are asked right after whether it really has. Else none)"
LAST = ", and last one line on your skills."
# Where the record's own form ends, and each example of a whole one: behind its actions.
FORM = re.compile(r"(?<=\nactions:)\n- act: \.\.\.[^\n]*")
EXAMPLE = re.compile(r"\nExample of a whole record[^\n]*(?:\n(?!Example of|actions:)[^\n]*)*\nactions:(?: none|(?:\n- [^\n]*)+)")
SAID = re.compile(r"^\W*a skill\W*:\W*([a-z][a-z0-9_-]*)", re.I | re.M)


def thoughts(folder, since, until):
    """Every whole thought: when it was asked and came, its messages, and what it saw."""
    parts, waits, out = {}, {}, []
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked" and of(row, "facts", "cause") in ("change", "clock") and since <= row["at_ms"] < until:
            messages = [{"role": one.get("role"), "content": told(one.get("content"), parts)} for one in of(row, "words", "messages") or []]
            if messages and None not in [one["content"] for one in messages]:
                waits[name] = {"asked": row["at_ms"], "messages": messages, "model": of(row, "facts", "model")}
        elif what == "answered" and name in waits:
            one, text = waits.pop(name), of(row, "words", "text") or ""
            seeing = re.search(r"^seeing: *(.+)$", text, re.M)
            if of(row, "facts", "ended") == "whole" and with_me.wishes(text) is not None:
                out.append({**one, "came": row["at_ms"], "seeing": seeing[1] if seeing else "nothing new"})
    return sorted(out, key=lambda one: one["came"])


def since(messages, at, then):
    """What the question asked at `at` was told of that a thought asked at `then` hadn't heard."""
    out = []
    for line in messages[-1]["content"].rpartition("Just now, oldest first:\n")[2].split("\n"):
        if not (hit := again.AGO.match(line)):
            break
        n, unit, more, _ = hit.groups()
        ago = int(n or 0) * {"s": 1, "min": 60, "h": 3600, None: 1}[unit] + int(more or 0) * 60
        out += [line] * (at - ago * 1_000 > then)
    return "\nSince then, oldest first:\n" + "\n".join(out) if out else ""


def moments(whole, asked, texts):
    """(the thoughts behind which a skill was picked, those behind which the answer was "none", the skills picked with none in the two minutes before)"""
    picks, others, alone, at, last = [], [], collections.Counter(), 0, {}
    for then, _, how, skill in asked:
        while at < len(whole) and whole[at]["came"] <= then:
            at += 1
        one = whole[at - 1] if at and then - whole[at - 1]["came"] <= BEFORE_MS and then in texts else None
        if one:
            one = {**one, "since": since(texts[then], then, one["asked"])}
        if how == again.PICK:
            anew, last[skill] = then - last.get(skill, -AGAIN_MS) >= AGAIN_MS, then
            if anew and one is None:
                alone[skill] += 1
            elif anew:
                picks.append({**one, "pick": skill, "at": then, "today": texts[then]})
        elif how == again.NONE and one is not None:
            others.append({**one, "pick": None, "at": then})
    return picks, others, alone


def ask(one, way, skills):
    """The messages in that way; None where the opening isn't one we know."""
    if way == "today":
        return one["today"]
    messages = [dict(message) for message in one["messages"]]
    first = messages[0]["content"]
    if not (len(RECORD.findall(first)) == len(FORM.findall(first)) == first.count(ACTS) == 1 and EXAMPLE.search(first)):
        return None
    if way == "line":
        first = RECORD.sub(lambda hit: hit[0][:-1] + LAST, first)
        # Where the program puts them: behind the skills for a named task, before its acts.
        first = first.replace(ACTS, SKILLS.format(skills) + ACTS)
        # Its examples have the line too, else it leaves it out as they do.
        first = EXAMPLE.sub(lambda hit: hit[0] + "\na skill: none", FORM.sub(lambda hit: hit[0] + "\n" + LINE, first))
    messages[0]["content"] = first
    messages[-1]["content"] += one.get("since", "") + f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def like(text):
    """What it does, for laying two answers side by side; None for one that isn't whole."""
    if with_me.wishes(text) is None:
        return None
    heard = re.search(r"^listening:\W*(for me|not for me)", text, re.M | re.I)
    return tuple(sorted(set(with_me.wishes(text)))), tuple(re.findall(r"^- *act *: *([a-z_]+)", text, re.M)), heard and heard[1].lower()


def add(sums, moments_, n, one, way, text, names):
    if way == "today":
        moments_[one["pick"], n, "today"] += shorter.named(text, names) == one["pick"]
        moments_[one["pick"], n, "asked"] += 1
        return
    wishes, says = with_me.wishes(text), SAID.search(text or "")
    sums[way, "of"] += 1
    for kind in set(wishes or []):
        sums[way, f"does {kind}"] += 1
    sums[way, "talks"] += "talk" in (wishes or [])
    sums[way, "no record"] += wishes is None
    if way == "line":
        name = says[1].lower() if says and says[1].lower() in names else None
        if one["pick"]:
            moments_[one["pick"], n, "calls"] += 1
            moments_[one["pick"], n, "named"] += bool(name)
            moments_[one["pick"], n, "right"] += name == one["pick"]
        else:
            sums["other", "of"] += 1
            sums["other", "named"] += bool(name)
        sums["no line"] += not says


def verdict(sums, moments_):
    each = sorted({key[:2] for key in moments_})
    of_ = lambda one, what: moments_[(*one, what)]
    print("\n| the pick then | `today` names it, of 4 | `line`: a name, of 2 | that very one |\n|---|---:|---:|---:|")
    for one in each:
        print(f"| {one[0]} | {of_(one, 'today')} | {of_(one, 'named')} | {of_(one, 'right')} |")
    ripe = [one for one in each if of_(one, "today") >= 3]
    calls, named = sum(of_(one, "calls") for one in ripe), sum(of_(one, "named") for one in ripe)
    print(f"\nA skill's own moments: {len(ripe)} of {len(each)}. There `line` has a name in {named} of {calls}, at the \"none\" in {sums['other', 'named']} of {sums['other', 'of']}. Without such a line: {sums['no line']}.")
    print("\n| of 100 calls | " + " | ".join(kinds := sorted({key[1][5:] for key in sums if key[1].startswith("does ")})) + " | no whole record | calls |\n|---|" + "---:|" * (len(kinds) + 2))
    for way in ("was", "line"):
        print(f"| `{way}` | " + " | ".join(f"{100 * sums[way, 'does ' + kind] / max(1, sums[way, 'of']):.0f}" for kind in kinds) + f" | {sums[way, 'no record']} | {sums[way, 'of']} |")
    print("\nDiffers from the first `was`: " + " · ".join(f"`{way}` {sums['differs', way]} of {sums['beside', way]}" for way in ("was", "line")))
    share = lambda way, what: sums[way, what] / max(1, sums[way, "of"])
    apart = lambda way: sums["differs", way] / max(1, sums["beside", way])
    held = (None if len(ripe) < FEW else 10 * named >= 9 * calls and all(of_(one, "named") for one in ripe), 5 * sums["other", "named"] <= sums["other", "of"] if sums["other", "of"] else None,
            share("line", "talks") - share("was", "talks") <= 2 / 48 + 1e-9 and share("line", "no record") <= share("was", "no record") + 1e-9,
            apart("line") <= apart("was") + 0.1 + 1e-9 if sums["beside", "was"] and sums["beside", "line"] else None)
    print()
    for what, it in zip(("1. it knows the moment", "2. seldom else", "3. no more talk of its own, and whole records", "4. it does as before"), held):
        print(f"- {what}: " + {None: f"NO VERDICT ({len(ripe)} such moments, {FEW} are wanted)", True: "HELD", False: "MISSED"}[it])
    return held


def jobs_of(picks, others):
    """Moment by moment, so that a part has each of its moments whole."""
    out = [[(n, one, way) for way in ("today", "was", "line", "today", "was", "today", "line", "today")] for n, one in enumerate(picks)]
    return out + [[(n, one, way) for way in ("was", "line", "was")] for n, one in enumerate(others)]


def summed(prints):
    each = [json.loads(line[5:]) for text in prints for line in text.split("\n") if line.startswith("PART ")]
    of_ = {one["part"][1] for one in each}
    if len(of_) != 1 or sorted(one["part"][0] for one in each) != list(range(1, max(of_, default=0) + 1)) or not all(one["done"] for one in each):
        sys.exit(f"NO VERDICT: a part is missing, twice there or ended early: {[(one['part'], one['done']) for one in each]}")
    sums, moments_ = collections.Counter(), collections.Counter()
    for one in each:
        for kept, counted in (("sums", sums), ("moments", moments_)):
            counted.update({tuple(key) if isinstance(key, list) else key: much for key, much in one[kept]})
    return verdict(sums, moments_)


def count(jobs, skills, part, call=None):
    # As the lamp asks each: the thought at once, the question with a little thinking first.
    call = call or (lambda messages, model, way: shorter.call(messages)[0] if way == "today" else with_me.call(messages, model))
    sums, moments_, late = collections.Counter(), collections.Counter(), 0
    names = {line[2:].partition(": ")[0] for line in skills.split("\n")}
    mine = [job for at, moment in enumerate(jobs) if part is None or at % part[1] == part[0] - 1 for job in moment]
    first = None
    print(f"{len(mine)} calls", flush=True)
    done = lambda whole: print("PART " + json.dumps({"part": part, "done": whole, "sums": [[key, much] for key, much in sums.items()], "moments": [[key, much] for key, much in moments_.items()]})) if part else verdict(sums, moments_)
    for at, (n, one, way) in enumerate(mine):
        try:
            text, late = call(ask(one, way, skills), one["model"], way), 0
        except order.FAILS as why:
            late += 1
            if order.refused(why, late):
                done(False)
                sys.exit("ended: it was refused, or two failed in a row")
            continue
        add(sums, moments_, n, one, way, text, names)
        if way != "today" and (does := like(text)):
            if way == "was" and (first is None or first[0] is not one):
                first = one, does
            elif first and first[0] is one:
                sums["beside", way] += 1
                sums["differs", way] += does != first[1]
        if at % 40 == 39:
            print(f"{at + 1} of {len(mine)}", flush=True)
    return done(True)


def test():
    opening = (with_me.LAMP / "thought/record.md").read_text(encoding="utf-8").strip()
    assert RECORD.match(opening), "the record's first line has changed"
    one = {"messages": [{"role": "system", "content": f"You are a lamp.\n{opening}\n\n{ACTS}- lean: it leans"}, {"role": "user", "content": "Now: quiet."}], "seeing": "a mug", "model": "m", "pick": None}
    was, line = ask(one, "was", "- a: b"), ask(one, "line", "- a: b")
    assert was[0] == one["messages"][0] and was[1]["content"].endswith('"a mug".') and was[1] == line[1]
    words = line[0]["content"]
    assert words.index("twelve short lines, then your actions, and last one line on your skills.\n") < words.index(LINE) < words.index("- a: b") < words.index("- lean: it leans") and words.count("\na skill: none") == 3 and "\nactions: none\na skill: none" in words
    assert ask({**one, "messages": [{"role": "system", "content": "Else."}]}, "was", "") is None
    # The page as it was on 29 and 30 December.
    assert "eleven short lines, then your actions, and last" in ask({**one, "messages": [{"role": "system", "content": was[0]["content"].replace("twelve short", "eleven short")}, one["messages"][1]]}, "line", "- a: b")[0]["content"]
    N, P = again.NONE, again.PICK
    quiet, whole = [{"content": "Now:\n"}], [{"asked": at - 500, "came": at, "name": at} for at in (1_000, 9_000, 30_000)]
    picks, others, alone = moments(whole, [(1_100, None, N, None), (9_500, None, P, "sip"), (30_100, None, again.LET_GO, None), (30_200, None, P, "sip"), (190_000, None, P, "stand-up")], {then: quiet for then in (1_100, 9_500, 30_200, 190_000)})
    assert [one["name"] for one in picks] == [9_000] and [one["name"] for one in others] == [1_000] and alone == {"stand-up": 1}
    told_ = [{"content": "Now:\nJust now, oldest first:\n  - 2 min ago, came\n  - 7 s ago, facing (f)\n  - 2 s ago, said to somebody else: \"x\"\nThe most recent of these was a, 5 s ago.\n"}]
    assert since(told_, 100_000, 95_000) == "\nSince then, oldest first:\n  - 2 s ago, said to somebody else: \"x\"" and since(told_, 100_000, 99_000) == ""
    assert "Since then" in ask({**one, "since": since(told_, 100_000, 95_000)}, "was", "")[1]["content"]
    assert SAID.search("thought: x\n**a skill:** stand-up\nactions: none")[1] == "stand-up" and SAID.search("a skill: none")[1] == "none" and not SAID.search("seeing: a skill")
    # One that knows it, one that always has a name, one that never has; in parts the same as whole.
    many, none = [{**one, "pick": "a", "today": "ask"} for _ in range(24)], [dict(one) for _ in range(48)]
    jobs = jobs_of(many, none)
    every = [job for moment in jobs for job in moment]
    assert len(every) == 24 * 8 + 48 * 3
    fixed = lambda word, today="a: now": lambda messages, model, way: today if way == "today" else f"actions: none\na skill: {word}"
    knows = fixed("a")
    assert count(jobs, "- a: b", None, knows) == (True, False, True, True)
    assert count(jobs, "- a: b", None, fixed("none")) == (False, True, True, True) and count(jobs, "- a: b", None, fixed("x")) == (False, True, True, True)
    # Where today's question throws dice, nothing is said of the word.
    assert count(jobs, "- a: b", None, fixed("a", "none"))[0] is None
    asked_ = iter(every)
    assert count(jobs, "- a: b", None, lambda messages, model, way: (lambda job: "a" if way == "today" else f"actions: none\na skill: {'a' if job[1]['pick'] else 'none'}")(next(asked_))) == (True, True, True, True)
    # One that acts otherwise as soon as it has the line, and one that throws dice with and without it.
    assert count(jobs, "- a: b", None, lambda messages, model, way: "a" if way == "today" else "actions:\n- act: lean\na skill: a" if way == "line" else "actions: none")[2:] == (True, False)
    dice = iter(["lean", "nod", "shy"] * 1_000)
    assert count(jobs, "- a: b", None, lambda messages, model, way: "a" if way == "today" else f"actions:\n- act: {next(dice)}\na skill: a")[3] is True
    assert like("listening: Not for me: x\nactions:\n- act: lean\n- talk: hi\na skill: a") == (("act", "talk"), ("lean",), "not for me") and like("thought: x") is None
    import contextlib, io  # noqa: E401
    prints = []
    for part in ((1, 2), (2, 2)):
        with contextlib.redirect_stdout(io.StringIO()) as kept:
            count(jobs, "- a: b", part, knows)
        prints.append(kept.getvalue())
    assert summed(prints) == (True, False, True, True)
    try:
        summed(prints[:1])
        raise AssertionError("a verdict over one part")
    except SystemExit as why:
        assert "NO VERDICT" in str(why)
    # As the lamp writes it.
    day = [{"what": "asked", "id": "r-1", "at_ms": 10, "facts": {"cause": "change", "model": "m"}, "words": {"messages": one["messages"]}}, {"what": "answered", "id": "r-1", "at_ms": 90, "facts": {"ended": "whole"}, "words": {"text": "seeing: a cup\nactions: none"}},
           {"what": "asked", "id": "r-2", "at_ms": 100, "facts": {"cause": "clock"}, "words": {"messages": one["messages"]}}, {"what": "answered", "id": "r-2", "at_ms": 120, "facts": {"ended": "failed"}, "words": {}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = thoughts(folder, 0, 1_000)
    assert [(one["came"], one["seeing"], one["model"]) for one in found] == [(90, "a cup", "m")]
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="2026-12-29 08:00")
    given.add_argument("--to", default="2026-12-30 20:00")
    given.add_argument("--part")
    given.add_argument("--sum", nargs="+")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.sum:
        return summed([pathlib.Path(name).read_text(encoding="utf-8") for name in given.sum])
    ms = lambda clock: int(datetime.datetime.strptime(clock, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    questions, _ = order.asked(given.record, since, until)
    if not questions:
        sys.exit("NOTHING READ: no question on skills as it was asked until 31 December in that time")
    skills = order.all_of(questions)
    every = thoughts(given.record, since, until)
    whole = [one for one in every if ask(one, "was", skills)]
    picks, others, alone = moments(whole, own.asked(given.record, since, until), {one["at"]: one["messages"] for one in questions})
    if not whole:
        sys.exit(f"NOTHING READ: none of {len(every)} whole thoughts has an opening this knows")
    print(f"{len(whole)} of {len(every)} whole thoughts have an opening this knows; behind {len(picks)} of them a skill was picked, behind {len(others)} none.")
    print("Picked with none in the two minutes before: " + (" · ".join(f"{name} {n}" for name, n in alone.most_common()) or "none"))
    picks, others = with_me.spread(picks, PICKS), with_me.spread(others, OTHERS)
    print("Asked here: " + " · ".join(f"{name} {n}" for name, n in collections.Counter(one["pick"] for one in picks).most_common()) + f" · \"none\" {len(others)}; {len(skills.splitlines())} skills in the opening")
    if given.check:
        late = sorted(next((other["asked"] - one["at"] for other in whole if other["asked"] >= one["at"]), None) or 0 for one in picks)
        behind = sum(one["at"] - one["came"] <= 1_000 for one in picks)
        print(f"Right behind a thought: {behind} of {len(picks)} picks. The next thought was asked, s: the middle {late[len(late) // 2] / 1000:.0f}, nine in ten at most {late[len(late) * 9 // 10] / 1000:.0f}, the last {late[-1] / 1000:.0f}." if late else "No pick.")
        size = [sum(len(message["content"]) for message in ask(one, "line", skills)) for one in picks + others]
        return print(f"{sum(map(len, jobs_of(picks, others)))} calls, {sum(size) // max(1, len(size))} letters each")
    count(jobs_of(picks, others), skills, tuple(map(int, given.part.split("/"))) if given.part else None)


if __name__ == "__main__":
    main()
