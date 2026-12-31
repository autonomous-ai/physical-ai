#!/usr/bin/env python3
"""The thought's record ends with "a skill: none", or a name, and the question whether a skill fits is asked beside it as before (`second/a-skill-in-the-thought`, #13331, 31 December). What if that question went out only behind a name?
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B only_behind_its_word.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl` of a build whose thought writes the line
    python3 -B only_behind_its_word.py --test

**The rule that is tried:** behind each whole thought with a name one question, and none else.
**Left out and new** (the PM's measure, 8247088539): each question of the stretch that was answered with a skill not picked in the ten minutes before is looked up. It is kept if the thought it stood behind had a name, or a later one within a minute; how much later stands beside it. Any name counts,
as the question behind it chooses; how often it was that very one is told apart. **The bar is 0 left out that held something new.**
**What it can't say:** whether the question asked later answers the same."""
import argparse, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

import no_skill_is_lost as lost
import why_a_skill_again as again
from a_skill_by_its_own import asked
from with_me import ZONE, of, rows

BEHIND_MS, WAIT_MS = 1_000, 60_000
SAID = re.compile(r"^\W*a skill\W*:\W*([a-z][a-z0-9_-]*)", re.I | re.M)


def words(folder, since, until):
    """[(when a whole thought had come, the name in its last line, "none", or None where the line is missing)]"""
    waits, out = set(), []
    for row in rows(folder):
        name = str(row.get("id", ""))
        if row.get("what") == "asked" and of(row, "facts", "cause") in ("change", "clock"):
            waits.add(name)
        elif row.get("what") == "answered" and name in waits:
            waits.discard(name)
            if of(row, "facts", "ended") == "whole" and since <= row["at_ms"] < until + WAIT_MS:
                hit = SAID.search(of(row, "words", "text") or "")
                out.append((row["at_ms"], hit[1].lower() if hit else None))
    return sorted(out, key=lambda one: one[0])


def held(found, said):
    """[(when, the skill, ms later or None, whether that very name)] of each new pick."""
    new = lost.new_ones(found)
    out = []
    for at, _, how, skill in found:
        if how != again.PICK or at not in new:
            continue
        near = next(((then, word) for then, word in said if at - BEHIND_MS <= then <= at + WAIT_MS and word not in (None, "none")), None)
        out.append((at, skill, max(0, near[0] - at) if near else None, bool(near) and near[1] == skill))
    return out


def show(found, said, hours):
    named = [word for _, word in said if word not in (None, "none")]
    missing = sum(word is None for _, word in said)
    print(f"{len(said)} whole thoughts in {60 * hours:.0f} min; without the line {missing}, \"none\" {len(said) - missing - len(named)}, a name {len(named)}.")
    if not said or 10 * missing > len(said):
        print("\nNO VERDICT: the line is missing in more than one of ten; is it a build that writes it?")
        return None
    each = held(found, said)
    gone, later = [one for one in each if one[2] is None], sorted(one[2] for one in each if one[2])
    print(f"\n| | an hour |\n|---|---:|\n| questions, as asked | {len(found) / hours:.0f} |\n| only behind a name | {len(named) / hours:.0f} |")
    print(f"\nNew skills {len(each)}: at once {len(each) - len(gone) - len(later)}, later {len(later)}" + (f" (the middle {later[len(later) // 2] / 1000:.0f} s, the longest {later[-1] / 1000:.0f} s)" if later else "") + f"; the word named that very one {sum(one[3] for one in each)} times. **Left out that held something new: {len(gone)}**")
    for at, skill, _, _ in gone:
        print(f"- {skill} at {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S}")
    verdict = not gone if each else None
    print("\n" + {None: "NO VERDICT: no new skill in that time", True: "HELD", False: "MISSED"}[verdict])
    return verdict


def test():
    two, N, P = (frozenset({"sip", "stand-up"}), frozenset(), None), again.NONE, again.PICK
    found = [(1_000, two, P, "sip"), (100_000, two, N, None), (200_000, two, P, "stand-up"), (300_000, two, P, "sip"), (900_000, two, P, "sip")]
    said = [(900, "sip"), (150_000, "none"), (205_000, "sip"), (890_000, "sip"), (900_500, "none"), (970_000, "sip")]
    # At once, five seconds later by another name, and lost: a name ten seconds before or seventy behind is none of its own. The third is the same thing again.
    assert held(found, said) == [(1_000, "sip", 0, True), (200_000, "stand-up", 5_000, False), (900_000, "sip", None, False)], held(found, said)
    assert show(found, said, 1) is False and show(found[:3], said, 1) is True and show(found[1:2], said, 1) is None and show(found, [(1, None)], 1) is None
    day = [{"what": "asked", "id": "r-1", "at_ms": 10, "facts": {"cause": "change"}}, {"what": "answered", "id": "r-1", "at_ms": 90, "facts": {"ended": "whole"}, "words": {"text": "thought: a skill\nactions:\n- act: nod\n**a skill:** Stand-up"}},
           {"what": "asked", "id": "r-2", "at_ms": 100, "facts": {"cause": "clock"}}, {"what": "answered", "id": "r-2", "at_ms": 190, "facts": {"ended": "whole"}, "words": {"text": "actions: none"}},
           {"what": "asked", "id": "r-2-fits", "at_ms": 200, "facts": {"cause": "skills"}}, {"what": "answered", "id": "r-2-fits", "at_ms": 290, "facts": {"ended": "whole"}, "words": {"text": "none"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        assert words(folder, 0, 1_000) == [(90, "stand-up"), (190, None)]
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
    since, until = ms(given.begin), ms(given.to)
    found = asked(given.record, since, until)
    if not found:
        sys.exit("NOTHING READ: no question on skills in that time")
    show(found, words(given.record, since, until), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
