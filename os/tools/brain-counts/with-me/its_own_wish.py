"""At the end of each thought the lamp says when it will look up by itself ("waits for: their call; again in 10"). What does it say, does it get to it, and is it sooner when it's curious? (The PM's question, 8249251965 on #13331.)
No model; no word it thought is printed, only numbers, and the first word of its mood where it is one of `MOODS`.

    its_own_wish.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30"
    its_own_wish.py --test

RECORD: the folder of the thinking's day.*.jsonl. By the program's code each whole thought sets the time anew, whatever had begun it (`waits.rs`, `told`), so it gets to its own time only if nothing begins a thought before. So, for each whole thought:
- **what it says:** so many minutes · none said · said, and not read by this
- **what came of it:** *it got to it*, the next thought was begun by it (`new`: "looks up") · *something else came first*, and after what share of the time · *the record ends*
- of those it got to: did it do anything (an action, whichever), and how many of all in which it did were they
**How it's read, set before any run:** where one number stands in more than half of all, it's a habit and no wish. Where the middle of the lively moods is no sooner than that of the calm ones, how it feels makes nothing of it. Under 20 thoughts in either: not said."""
import argparse
import bisect
import collections
import datetime
import pathlib
import re
import statistics
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import with_me  # noqa: E402

FIELD = r"^[\s\-*]*\**{}\**\s*:\s*\**\s*(.*)$"


def field(text, name):
    """What one line of a thought says, the last one of that name: what it says while it works it out isn't the answer."""
    for line in reversed((text or "").splitlines()):
        found = re.match(FIELD.replace("{}", name), line, re.I)
        if found:
            return found[1].strip().strip("*").strip()
    return ""


LIVELY = ("curious", "excited", "playful", "happy", "amused", "surprised", "proud", "delighted", "eager", "interested")
CALM = ("still", "calm", "comfortable", "content", "sleepy", "relaxed", "bored", "tired", "peaceful", "quiet", "neutral")
MOODS = LIVELY + CALM
AGAIN = re.compile(r"again (?:in|after)\s+(?:about |around |some )?(half an|an?|\d+(?:\.\d+)?)(?:\s*(?:-|to)\s*\d+)?\s*([a-z]*)", re.I)


def minutes(line):
    """The minutes it says; None for none said, "unread" for one this doesn't know"""
    if not re.search(r"\bagain\b", line, re.I):
        return None
    found = AGAIN.search(line)
    if not found:
        return "unread"
    word, unit = found[1].lower(), found[2].lower()
    number = 0.5 if word == "half an" else 1.0 if word in ("a", "an") else float(word)
    each = 60 if unit.startswith(("h", "hour")) else 1 / 60 if unit.startswith("s") else 1 if unit.startswith("m") or word[0].isdigit() else None
    return "unread" if each is None else number * each


def read(rows):
    """[{at, ended, why, there, says, mood, did}] of the whole thoughts, in order"""
    asked, there, out = {}, {}, []
    for row in rows:
        name, facts = row.get("id"), row.get("facts") or {}
        if row.get("by") != "stream" or (name or "").endswith("-look"):
            continue
        if row.get("what") == "facts":
            world = with_me.of(row, "words", "world") or {}
            there[name] = (world.get("people_in_view") or 0) > 0 or (world.get("here") or {}).get("someone") is True
        elif row.get("what") == "asked" and facts.get("round", 1) == 1 and facts.get("cause") in ("clock", "change"):
            asked[name] = (row["at_ms"], facts.get("new") or "not said")
        elif row.get("what") == "answered" and name in asked and facts.get("ended") == "whole":
            text, (at, why) = with_me.of(row, "words", "text") or "", asked.pop(name)
            mood = re.split(r"[\s,;(]", field(text, "the mood").lower(), maxsplit=1)[0]
            out.append({"at": at, "ended": row["at_ms"], "why": why, "there": there.pop(name, None), "says": minutes(field(text, "waits for")), "mood": mood if mood in MOODS else "another", "did": bool(with_me.wishes(text))})
    return sorted(out, key=lambda one: one["at"])


def tell(every, since, until):
    begins = [one["at"] for one in every]
    some = [one for one in every if since <= one["at"] < until]
    said = [one for one in some if isinstance(one["says"], float)]
    print(f"{len(some)} whole thoughts: {len(said)} say when they look up again, {sum(one['says'] is None for one in some)} say none, {sum(one['says'] == 'unread' for one in some)} not read by this\n")
    print("| again in, minutes | " + " | ".join(f"{n:g}" for n in sorted({one['says'] for one in said})) + " |\n|---|" + "---:|" * len({one["says"] for one in said}))
    for name, fits in (("alone", False), ("somebody there", True)):
        counted = collections.Counter(one["says"] for one in said if (one["there"] is True) is fits)
        print(f"| {name} | " + " | ".join(str(counted[n]) for n in sorted({one["says"] for one in said})) + " |")
    ends, shares = collections.Counter(), []
    for one in said:
        n = bisect.bisect_right(begins, one["at"])
        if n == len(every):
            ends["the record ends"] += 1
        elif every[n]["why"] == "looks up":
            ends["it got to it"] += 1
        else:
            ends["something else came first"] += 1
            shares.append(min(1.0, max(0.0, (every[n]["at"] - one["ended"]) / 60_000 / one["says"])))
    print("\n" + " · ".join(f"**{name} {n}**" for name, n in ends.most_common()) + (f"; came first after {100 * statistics.median(shares):.0f} of 100 of the time it had said, in the middle" if shares else ""))
    own, did = [one for one in some if one["why"] == "looks up"], [one for one in some if one["did"]]
    print(f"\nbegun by its own wish: {len(own)} of {len(some)}; it did something in {sum(one['did'] for one in own)} of them, and in {len(did)} of all")
    print("\n| mood | thoughts | again in, the middle |\n|---|---:|---:|")
    middle = {}
    for name, moods in (("lively", LIVELY), ("calm", CALM), ("another", ("another",))):
        its = [one["says"] for one in said if one["mood"] in moods]
        middle[name] = statistics.median(its) if len(its) >= 20 else None
        print(f"| {name} | {len(its)} | " + (f"{statistics.median(its):g}" if its else "–") + " |")
    top, most = (collections.Counter(one["says"] for one in said).most_common(1) or [(0, 0)])[0]
    habit = None if len(said) < 20 else 2 * most > len(said)
    sooner = None if None in (middle["lively"], middle["calm"]) else middle["lively"] < middle["calm"]
    print(f"\n- a wish or a habit: {'too few to say' if habit is None else f'**a habit**, {top:g} in {most} of {len(said)}' if habit else f'no one number rules, {top:g} in {most} of {len(said)}'}")
    print(f"- sooner when it is lively: {'too few to say' if sooner is None else '**yes**' if sooner else '**no**'}")
    return dict(ends), habit, sooner


def test():
    assert [minutes(line) for line in ("their call, the air; again in 10", "again in 5 min", "again in 2 hours", "again in half an hour", "again in an hour", "again in 30 s", "again in 5-10", "again after about 3 minutes")] == [10, 5, 120, 30, 60, 0.5, 5, 3]
    assert minutes("their call") is None and minutes("again soon") == "unread" and minutes("again in a while") == "unread"

    def play(steps):
        rows = []
        for n, (at, why, says, mood, there) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}"}
            rows += [{**base, "what": "facts", "at_ms": at * 1000, "words": {"world": {"people_in_view": int(there)}}}, {**base, "what": "asked", "at_ms": at * 1000, "facts": {"cause": "change", "round": 1, "new": why}},
                     {**base, "what": "answered", "at_ms": at * 1000 + 1000, "facts": {"ended": "whole"}, "words": {"text": f"seeing: x\nthe mood: {mood}, low\nwaits for: their call; {says}\nactions: none"}}]
        return read(rows)
    found = play([(0, "looked", "again in 10", "calm", False), (301, "a place", "again in 1", "curious", True), (362, "looks up", "again in 5", "calm", False)])
    ends, habit, sooner = tell(found, 0, 10**12)
    assert ends == {"something else came first": 1, "it got to it": 1, "the record ends": 1} and habit is None and sooner is None
    assert [one["says"] for one in found] == [10, 1, 5] and found[1]["there"] and found[1]["mood"] == "curious"
    many = [(n * 10, "looked", f"again in {2 if n % 2 else 10}", "curious" if n % 2 else "calm", False) for n in range(60)]
    assert tell(play(many), 0, 10**12)[1:] == (False, True)
    assert tell(play([(at, why, "again in 10", mood, there) for at, why, _, mood, there in many]), 0, 10**12)[1:] == (True, False)
    # What lies outside the window is known, and not counted.
    assert tell(found, 100_000, 10**12)[0] == {"it got to it": 1, "the record ends": 1}
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(clock).replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    every = read(with_me.rows(given.record))
    if not any(since <= one["at"] < until for one in every):
        sys.exit("**This record has no whole thought in that time: nothing can be said.**")
    tell(every, since, until)


if __name__ == "__main__":
    main()
