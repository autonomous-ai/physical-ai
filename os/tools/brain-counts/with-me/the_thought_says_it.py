#!/usr/bin/env python3
"""Whether a skill fits is asked 160 times an hour among people, and nearly always the answer is "none" (#13331, 31 December). The full thought has read the same a second before, and the pictures. Does it know when one could fit, so that the question goes out only then?

    KEY=… python3 -B the_thought_says_it.py RECORD --day 2026-12-30 --from 08:00 --to 20:00 [--part 1/4]        our Qwen, one call at a time; URL and MODEL as with `with_me.py`
    python3 -B the_thought_says_it.py RECORD … --check                                                           no model: how many moments there are, and behind how many picks a thought stands
    python3 -B the_thought_says_it.py --sum PRINT PRINT PRINT PRINT                                              what the parts found together, and the verdict
    python3 -B the_thought_says_it.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways:** `was`, the thought word for word as it was asked; `line`, the same with every skill's sentence in its opening, before the record, and one line more in the record: whether the moment for one of them may have come. The question itself stays as it is and does the choosing.
**The picture** isn't in the record, by design. What the thought wrote then as `seeing:` stands in for it, both ways alike. So a yes that only the picture could give is missing here, and the lamp would do better than this print, not worse.
**The moments:** at most four of each skill that was picked, spread over the day, each with the thought that the question stood behind (whole, at most five seconds before): asked twice with the line, once without. And forty-eight thoughts behind which the answer was "none", once each way.
A pick with no thought right before it is counted apart: those came as others had stopped talking, and there the question would have to stay as it is.

**Bars, set on 31 December, 13:44, before any run:**
1. a yes at 19 of 20 of the calls at a pick, and no moment where both say no;
2. a yes at no more than 1 in 5 of the others;
3. over all moments it wishes a talk of its own at most 2 times in 48 oftener than without the line, and no more answers without a whole record.
Under twenty calls at a pick: no verdict."""
import argparse, collections, datetime, json, pathlib, re, sys, tempfile, time, urllib.error  # noqa: E401

import a_shorter_skill_question as shorter
import a_skill_by_its_own as own
import what_never_changes_first as order
import why_a_skill_again as again
import with_me
from with_me import ZONE, of, rows, told

BEFORE_MS, OTHERS, EACH, FEW = 5_000, 48, 4, 20
RECORD = "At every step, answer with exactly this record and nothing else: twelve short lines, then your actions."
SKILLS = "Your skills, each with what it is for:\n{}\n\n"
LINE = "a skill: ... (yes, where the moment that one of your skills is for may just have come, by what its sentence says; else no. Which one, and whether, you are asked right after)\n"
SAID = re.compile(r"^\W*a skill\W*:\W*([a-z]+)", re.I | re.M)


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
                waits[name] = {"messages": messages, "model": of(row, "facts", "model")}
        elif what == "answered" and name in waits:
            one, text = waits.pop(name), of(row, "words", "text") or ""
            seeing = re.search(r"^seeing: *(.+)$", text, re.M)
            if of(row, "facts", "ended") == "whole" and with_me.wishes(text) is not None:
                out.append({**one, "came": row["at_ms"], "seeing": seeing[1] if seeing else "nothing new"})
    return sorted(out, key=lambda one: one["came"])


def moments(whole, asked):
    """(the thoughts behind which a skill was picked, those behind which the answer was "none", the skills picked with no thought right before)"""
    picks, others, alone, at = [], [], collections.Counter(), 0
    for then, _, how, skill in asked:
        while at < len(whole) and whole[at]["came"] <= then:
            at += 1
        one = whole[at - 1] if at and then - whole[at - 1]["came"] <= BEFORE_MS else None
        if how == again.PICK and one is None:
            alone[skill] += 1
        elif how == again.PICK:
            picks.append({**one, "pick": skill, "at": then})
        elif how == again.NONE and one is not None:
            others.append({**one, "pick": None, "at": then})
    return picks, others, alone


def ask(one, way, skills):
    """The messages in that way; None where the opening isn't one we know."""
    messages = [dict(message) for message in one["messages"]]
    first = messages[0]["content"]
    if first.count(RECORD) != 1 or first.count("\nactions:\n- act: ...") != 1:
        return None
    if way == "line":
        first = first.replace(RECORD, SKILLS.format(skills) + RECORD.replace("twelve", "thirteen"))
        first = first.replace("\nactions:\n- act: ...", "\n" + LINE + "actions:\n- act: ...")
        # Its examples have the line too, else it leaves it out as they do.
        first = first.replace("\nactions:\n- act: happy_wiggle", "\na skill: no\nactions:\n- act: happy_wiggle").replace("\nactions:\n- act: lean", "\na skill: no\nactions:\n- act: lean").replace("\nactions: none", "\na skill: no\nactions: none")
    messages[0]["content"] = first
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def add(sums, moments_, n, one, way, text):
    wishes, says = with_me.wishes(text), SAID.search(text or "")
    kind = "pick" if one["pick"] else "other"
    sums[way, "of"] += 1
    sums[way, "talks"] += "talk" in (wishes or [])
    sums[way, "no record"] += wishes is None
    if way == "line":
        yes = bool(says) and says[1].lower() == "yes"
        sums[kind, "of"] += 1
        sums[kind, "yes"] += yes
        sums[kind, "no line"] += not says
        if one["pick"]:
            moments_[f"{one['pick']} {n}"] += yes


def verdict(sums, moments_):
    print("\n| `line` | calls | yes | no such line |\n|---|---:|---:|---:|")
    for kind, name in (("pick", "at a pick"), ("other", "at a \"none\"")):
        print(f"| {name} | {sums[kind, 'of']} | {sums[kind, 'yes']} | {sums[kind, 'no line']} |")
    print("\n| | calls | wishes a talk | no whole record |\n|---|---:|---:|---:|")
    for way in ("was", "line"):
        print(f"| `{way}` | {sums[way, 'of']} | {sums[way, 'talks']} | {sums[way, 'no record']} |")
    print("\nyes at a pick, moment by moment: " + " · ".join(f"{name.rsplit(' ', 1)[0]} {n}" for name, n in sorted(moments_.items())))
    if sums["pick", "of"] < FEW or not sums["other", "of"]:
        print(f"\nNO VERDICT: {sums['pick', 'of']} calls at a pick, {FEW} are wanted")
        return None
    share = lambda way, what: sums[way, what] / max(1, sums[way, "of"])
    held = (20 * sums["pick", "yes"] >= 19 * sums["pick", "of"] and all(moments_.values()), 5 * sums["other", "yes"] <= sums["other", "of"],
            share("line", "talks") - share("was", "talks") <= 2 / 48 + 1e-9 and share("line", "no record") <= share("was", "no record") + 1e-9)
    for what, it in zip(("1. it knows the moment", "2. seldom else", "3. no more talk of its own, and whole records"), held):
        print(f"- {what}: {'HELD' if it else 'MISSED'}")
    return held


def jobs_of(picks, others):
    out = []
    for n, one in enumerate(picks):
        out += [(n, one, "line"), (n, one, "was"), (n, one, "line")]
    for n, one in enumerate(others):
        out += [(n, one, "line"), (n, one, "was")]
    return out


def summed(prints):
    each = [json.loads(line[5:]) for text in prints for line in text.split("\n") if line.startswith("PART ")]
    of_ = {one["part"][1] for one in each}
    if len(of_) != 1 or sorted(one["part"][0] for one in each) != list(range(1, max(of_, default=0) + 1)) or not all(one["done"] for one in each):
        sys.exit(f"NO VERDICT: a part is missing, twice there or ended early: {[(one['part'], one['done']) for one in each]}")
    sums, moments_ = collections.Counter(), collections.Counter()
    for one in each:
        for key, much in one["sums"]:
            sums[tuple(key)] += much
        for name, much in one["moments"]:
            moments_[name] += much
    return verdict(sums, moments_)


def count(jobs, skills, part, call=None):
    call = call or with_me.call
    sums, moments_, late = collections.Counter(), collections.Counter(), 0
    mine = [job for at, job in enumerate(jobs) if part is None or at % part[1] == part[0] - 1]
    print(f"{len(mine)} calls", flush=True)
    done = lambda whole: print("PART " + json.dumps({"part": part, "done": whole, "sums": [[key, much] for key, much in sums.items()], "moments": list(moments_.items())})) if part else verdict(sums, moments_)
    for at, (n, one, way) in enumerate(mine):
        try:
            text, late = call(ask(one, way, skills), one["model"]), 0
        except order.FAILS as why:
            late += 1
            if order.refused(why, late):
                done(False)
                sys.exit("ended: it was refused, or two failed in a row")
            continue
        add(sums, moments_, n, one, way, text)
        if at % 40 == 39:
            print(f"{at + 1} of {len(mine)}", flush=True)
    return done(True)


def test():
    opening = (with_me.LAMP / "thought/record.md").read_text(encoding="utf-8").strip()
    assert opening.startswith(RECORD), "the record's first line has changed"
    one = {"messages": [{"role": "system", "content": "You are a lamp.\n" + opening}, {"role": "user", "content": "Now: quiet."}], "seeing": "a mug", "model": "m", "pick": None}
    was, line = ask(one, "was", "- a: b"), ask(one, "line", "- a: b")
    assert was[0] == one["messages"][0] and was[1]["content"].endswith('"a mug".') and was[1] == line[1]
    words = line[0]["content"]
    assert words.index("- a: b") < words.index("thirteen short lines") < words.index(LINE) and words.count("\na skill: no\nactions") == 3 and "twelve short lines" not in words, words.count("\na skill: no\nactions")
    assert ask({**one, "messages": [{"role": "system", "content": "Else."}]}, "was", "") is None
    N, P = again.NONE, again.PICK
    whole = [{"came": at, "name": at} for at in (1_000, 9_000, 30_000)]
    picks, others, alone = moments(whole, [(1_100, None, N, None), (9_500, None, P, "sip"), (20_000, None, P, "stand-up"), (30_100, None, again.LET_GO, None)])
    assert [one["name"] for one in picks] == [9_000] and [one["name"] for one in others] == [1_000] and alone == {"stand-up": 1}
    assert SAID.search("thought: x\n**a skill:** Yes\nactions: none")[1] == "Yes" and SAID.search("a skill: ... no") and not SAID.search("seeing: a skill")
    # One that knows it, and one that always says yes; in parts the same as whole.
    many = [{**one, "pick": f"s{n % 3}"} for n in range(12)]
    none = [one] * 48
    knows = lambda messages, model: "a skill: yes\nactions: none"
    jobs = jobs_of(many, none)
    assert len(jobs) == 12 * 3 + 48 * 2
    assert count(jobs, "- a: b", None, knows) == (True, False, True)
    right = {"n": 0}
    def by_kind(messages, model):
        right["n"] += 1
        return "a skill: yes\nactions: none" if right["n"] <= 36 else "a skill: no\nactions: none"
    assert count(jobs, "- a: b", None, by_kind) == (True, True, True)
    assert count(jobs[:6], "- a: b", None, knows) is None
    import contextlib, io  # noqa: E401
    prints = []
    for part in ((1, 2), (2, 2)):
        with contextlib.redirect_stdout(io.StringIO()) as kept:
            count(jobs, "- a: b", part, knows)
        prints.append(kept.getvalue())
    assert summed(prints) == (True, False, True)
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
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--part")
    given.add_argument("--sum", nargs="+")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.sum:
        return summed([pathlib.Path(name).read_text(encoding="utf-8") for name in given.sum])
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    questions, _ = order.asked(given.record, since, until)
    if not questions:
        sys.exit("NOTHING READ: no question on skills as it was asked until 31 December in that time")
    skills = order.all_of(questions)
    whole = [one for one in thoughts(given.record, since, until) if ask(one, "was", skills)]
    picks, others, alone = moments(whole, own.asked(given.record, since, until))
    print(f"{len(whole)} whole thoughts whose opening is known; behind {len(picks)} of them a skill was picked, behind {len(others)} none.")
    print("Picked with no thought right before: " + (" · ".join(f"{name} {n}" for name, n in alone.most_common()) or "none"))
    picks, others = order.few(picks, EACH), with_me.spread(others, OTHERS)
    print("Asked here: " + " · ".join(f"{name} {n}" for name, n in collections.Counter(one["pick"] for one in picks).most_common()) + f" · \"none\" {len(others)}; {len(skills.splitlines())} skills in the opening")
    if given.check:
        size = [sum(len(message["content"]) for message in ask(one, "line", skills)) for one in picks + others]
        return print(f"{len(jobs_of(picks, others))} calls, {sum(size) // max(1, len(size))} letters each")
    count(jobs_of(picks, others), skills, tuple(map(int, given.part.split("/"))) if given.part else None)


if __name__ == "__main__":
    main()
