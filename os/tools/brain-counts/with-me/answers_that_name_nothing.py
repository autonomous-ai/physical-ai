#!/usr/bin/env python3
"""In the hour of 13:30, 31 December, 94 answers to "does a skill fit?" began with "none" and 22 named a skill on offer, of some 180 whole ones (#13331, prints h1330-calls and h1330-once). What did the others say? The program takes them for no skill.
No model is asked. **It prints numbers and the names of the lamp's own skills and kinds, and no other word of an answer.**

    python3 -B answers_that_name_nothing.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B answers_that_name_nothing.py --test

An answer is sorted by what the program reads, its first word, and then by what stands in it further on. A skill with several kinds is asked about twice under one id, and the record keeps the last answer: that is told apart."""
import argparse, collections, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

import why_a_skill_again as again
from a_skill_by_its_own import second
from with_me import ZONE, of, rows, told

NAMED, NONE, INSIDE, NONE_INSIDE, OFF, ELSE, EMPTY = ("a skill on offer first", "\"none\" first", "**a skill on offer, but not first**", "\"none\", but not first", "**a skill or kind that wasn't on offer, first**", "neither anywhere", "nothing at all")


def sort(text, names, all_names):
    """(which of them it is, the skill it is about)"""
    words = re.findall(r"[A-Za-z0-9][A-Za-z0-9_-]*", text or "")
    if not words:
        return EMPTY, None
    low = [word.lower() for word in words]
    if words[0] in names:
        return NAMED, words[0]
    if low[0] == "none":
        return NONE, None
    if inside := next((word for word in low if word in names), None):
        return INSIDE, inside
    if low[0] in all_names:
        return OFF, low[0]
    return (NONE_INSIDE if "none" in low else ELSE), None


def read(folder, since, until):
    """[(whether it is the question about the kind, the answer's words, what was on offer to it)]"""
    parts, waits, kinds, out = {}, {}, {}, []
    for row in rows(folder):
        what, facts, name = row.get("what"), row.get("facts") or {}, str(row.get("id", ""))
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked" and (facts.get("cause") == "skills" and since <= row["at_ms"] < until or name in waits):
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if facts.get("round") == 2:
                kinds[name] = second(each)
            elif len(each) >= 2 and None not in each:
                waits[name] = again.on_offer(each)[0]
        elif what == "answered" and name in waits:
            offered, kind = waits.pop(name), kinds.pop(name, None)
            if facts.get("ended") == "whole":
                out.append((kind[0] if kind else None, of(row, "words", "text") or "", frozenset(kind[1] or ()) if kind else offered))
    return out


def show(found):
    skills = frozenset().union(*(names for kind, _, names in found if kind is None))
    kinds = frozenset().union(*(names for kind, _, names in found if kind is not None))
    print(f"{len(found)} whole answers\n\n| what it says | does one fit | which kind | which |\n|---|---:|---:|---|")
    sums, which = collections.Counter(), collections.defaultdict(collections.Counter)
    for kind, text, names in found:
        how, skill = sort(text, names, skills | kinds)
        sums[how, kind is not None] += 1
        if skill or kind:
            which[how][f"{kind}: {skill}" if kind and skill else skill or kind] += 1
    for how in (NAMED, NONE, INSIDE, OFF, NONE_INSIDE, ELSE, EMPTY):
        print(f"| {how} | {sums[how, False]} | {sums[how, True]} | " + " · ".join(f"{name} {n}" for name, n in which[how].most_common(12)) + " |")
    return sums


def test():
    offer, every = frozenset({"sip", "stuffy-air"}), frozenset({"sip", "stuffy-air", "stand-up", "stuffy"})
    for text, how in (("**sip**: dry", NAMED), ("None. x", NONE), ("The air: stuffy-air", INSIDE), ("Sip: dry", INSIDE), ("stand-up: long", OFF), ("Most likely none", NONE_INSIDE), ("They read", ELSE), (" ** ", EMPTY)):
        assert sort(text, offer, every)[0] == how, (text, sort(text, offer, every))
    skills = {"role": "system", "content": "- sip: a sip\n- stuffy-air: the air"}
    kind = {"role": "system", "content": "You are about to use one of your skills, stuffy-air: the air\n\nIt comes in these kinds: stuffy, very_stuffy. You are told"}
    moment, day = {"role": "user", "content": "Now:\n"}, []
    for name, rounds, text in (("a-1-fits", 1, "none"), ("a-2-fits", 2, "stuffy"), ("a-3-fits", 2, "a secret"), ("a-4-fits", 1, "sip: secret")):
        for n in range(rounds):
            day.append({"what": "asked", "id": name, "at_ms": 10, "facts": {"cause": "skills", "round": n + 1}, "words": {"messages": [kind if n else skills, moment]}})
        day.append({"what": "answered", "id": name, "at_ms": 20, "facts": {"ended": "whole"}, "words": {"text": text}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = read(folder, 0, 99)
    import contextlib, io  # noqa: E401
    with contextlib.redirect_stdout(io.StringIO()) as kept:
        sums = show(found)
    assert sums == {(NONE, False): 1, (NAMED, True): 1, (ELSE, True): 1, (NAMED, False): 1} and "secret" not in kept.getvalue(), (sums, kept.getvalue())
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = read(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no question on skills in that time")
    show(found)


if __name__ == "__main__":
    main()
