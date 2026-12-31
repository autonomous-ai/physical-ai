#!/usr/bin/env python3
"""In the hour of 13:30, 31 December, 64 of 182 whole answers to "does a skill fit?" named the stuffy air, which wasn't on offer: it was picked already and waited for room (#13331, print h1330-namenothing). The question tells of the bad air and of the tries that weren't said, and not that this one is picked. A thought is told so. If the question were told as well, would it still name it, or say "none", or another skill that this answer had hidden? (Quiet's idea, 8248504749.)

    KEY=… python3 -B told_that_it_waits.py RECORD --day 2026-12-31 --from 13:30 --to 14:30        our Qwen, one call at a time, 80 at most; URL and MODEL as with `with_me.py`
    python3 -B told_that_it_waits.py RECORD … --check                                             no model: how many such moments there are
    python3 -B told_that_it_waits.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that hour, and nowhere else: this prints numbers and the names of skills.**

**The moments:** each question whose answer began with one of the lamp's skills that wasn't on offer to it, at most forty, spread over the time.
**The ways:** `today`, word for word as it was asked · `told`, the same with one line at the very end, in the words a thought has it in.
**Bars, set before any run:**
1. `today` names what isn't on offer in at least half, else the moments don't show the fault: no verdict;
2. `told` does so in at most 1 in 10.
Beside them, and no bar: which skill on offer each way names. One that `told` names and `today` doesn't is what the wrong answer had hidden.
**What it can't say:** that the skill was waiting at each of these moments is taken from its not being on offer; and it saves no question."""
import argparse, collections, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

import a_shorter_skill_question as shorter
import what_never_changes_first as order
import why_a_skill_again as again
from with_me import ZONE, of, rows, spread, told

MOST, FEW = 40, 20
LINE = "You keep this until there is room for it, and it begins then by itself: skill {}.\n"


def first(text):
    hit = re.match(r"[^A-Za-z0-9]*([A-Za-z0-9_-]+)", text or "")
    return hit[1] if hit else ""


def moments(folder, since, until):
    """[(the messages, what was on offer, the skill named that wasn't)], in order."""
    parts, waits, found, every = {}, {}, [], set()
    for row in rows(folder):
        what, facts, name = row.get("what"), row.get("facts") or {}, row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked" and facts.get("cause") == "skills" and since <= row["at_ms"] < until:
            if facts.get("round") == 2:
                # A skill was picked, and this asks for its kind: no such moment.
                waits.pop(name, None)
                continue
            messages = [{"role": one.get("role"), "content": told(one.get("content"), parts)} for one in of(row, "words", "messages") or []]
            if len(messages) >= 2 and None not in [one["content"] for one in messages]:
                offered = again.on_offer([one["content"] for one in messages])[0]
                every |= offered
                waits[name] = messages, offered
        elif what == "answered" and name in waits:
            messages, offered = waits.pop(name)
            if facts.get("ended") == "whole":
                found.append((messages, offered, first(of(row, "words", "text"))))
    return [one for one in found if one[2] in every - one[1]]


def ask(messages, way, skill):
    if way == "today":
        return messages
    last = messages[-1]
    return [*messages[:-1], {**last, "content": last["content"].rstrip("\n") + "\n" + LINE.format(skill)}]


def count(found, call=None):
    call = call or (lambda messages: shorter.call(messages)[0])
    sums, which, late = collections.Counter(), collections.defaultdict(collections.Counter), 0
    for messages, offered, skill in found:
        for way in ("today", "told"):
            try:
                text, late = call(ask(messages, way, skill)), 0
            except order.FAILS as why:
                late += 1
                if order.refused(why, late):
                    sys.exit("NO VERDICT: it was refused, or two failed in a row")
                continue
            word = first(text)
            how = "again" if word == skill else "offered" if word in offered else "none" if word.lower() == "none" else "else"
            sums[way, how] += 1
            sums[way, "of"] += 1
            if how == "offered":
                which[way][word] += 1
    print("| | asked | names the one that waits | none | a skill on offer | neither | which on offer |\n|---|---:|---:|---:|---:|---:|---|")
    for way in ("today", "told"):
        print(f"| `{way}` | " + " | ".join(str(sums[way, how]) for how in ("of", "again", "none", "offered", "else")) + " | " + " · ".join(f"{name} {n}" for name, n in which[way].most_common()) + " |")
    if min(sums["today", "of"], sums["told", "of"]) < FEW or 2 * sums["today", "again"] < sums["today", "of"]:
        held = None
    else:
        held = 10 * sums["told", "again"] <= sums["told", "of"]
    print("\n" + {None: f"NO VERDICT: fewer than {FEW} moments, or `today` doesn't show the fault", True: "HELD", False: "MISSED"}[held])
    return held


def test():
    skills = {"role": "system", "content": "- sip: a sip\n- stuffy-air: the air"}
    less, now = {"role": "system", "content": "- sip: a sip"}, {"role": "user", "content": "Now:\nIt is stuffy.\n"}
    day = []
    for name, opening, rounds, text in (("1", skills, 1, "none"), ("2", less, 1, "**stuffy-air**: bad"), ("3", less, 1, "sip: dry"), ("4", less, 1, "They sit"), ("5", less, 2, "stuffy-air")):
        day += [{"what": "asked", "id": name, "at_ms": 10, "facts": {"cause": "skills", "round": n + 1}, "words": {"messages": [opening, now]}} for n in range(rounds)]
        day.append({"what": "answered", "id": name, "at_ms": 20, "facts": {"ended": "whole"}, "words": {"text": text}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = moments(folder, 0, 99)
    assert found == [([less, now], frozenset({"sip"}), "stuffy-air")], found
    assert ask(*[found[0][0], "today", "x"]) == [less, now] and ask(found[0][0], "told", "stuffy-air")[1]["content"] == "Now:\nIt is stuffy.\n" + LINE.format("stuffy-air") and now["content"].endswith("stuffy.\n")
    many = found * 24
    knows = lambda messages: "none" if "until there is room" in messages[1]["content"] else "stuffy-air: bad"
    assert count(many, knows) is True and count(many, lambda messages: "stuffy-air") is False
    assert count(many, lambda messages: "none") is None and count(found, knows) is None
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = moments(given.record, ms(given.begin), ms(given.to))
    print(f"{len(found)} answers named a skill that wasn't on offer: " + " · ".join(f"{name} {n}" for name, n in collections.Counter(one[2] for one in found).most_common()))
    found = spread(found, MOST)
    print(f"{2 * len(found)} calls", flush=True)
    if not given.check and found:
        count(found)


if __name__ == "__main__":
    main()
