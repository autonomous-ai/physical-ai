#!/usr/bin/env python3
"""603 of 1,009 questions to our Qwen went out with nobody at the lamp, by the faces beside the record (the PM, 8248548415 on #13331, 31 December). A rule for "nobody there" can only go by what the lamp itself knew then. What did it?
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B who_was_there.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B who_was_there.py --test

Each thought and each question whether a skill fits has the `world/state` it was worded from beside it. By that, one of four, the first that is so:
- **in view:** `people_in_view` is over 0;
- **there, out of view:** nobody in view, and `here.someone` is true: *somebody who sits there and shows no face, or who has just gone;* by how long nobody was seen (`here.unseen_since_us`);
- **nobody, but a voice:** `here.someone` is false, and somebody was heard in the last minute (`heard.spoke_ms_ago`);
- **nobody:** false, and no voice for a minute.
`Stream` goes by `here.someone` with nobody in view (`View::nobody_here`), so a rule on that fact reaches the last two rows and no other.
Beside each: the picks of a skill, the new ones (not picked in the ten minutes before) by name, and how many thoughts had an action."""
import argparse, collections, datetime, json, pathlib, sys, tempfile  # noqa: E401

import no_skill_is_lost as lost
import why_a_skill_again as again
from a_skill_by_its_own import asked
from with_me import ZONE, of, rows, wishes

VIEW, UNSEEN, VOICE, NOBODY, UNKNOWN = "in view", "there, out of view", "nobody, but a voice in the last minute", "nobody", "not in the record"
ALL = (VIEW, UNSEEN, VOICE, NOBODY, UNKNOWN)
MINUTE_MS = 60_000


def whole(value, parts):
    """A piece of the world that is kept as a part of its own, read back."""
    return json.loads(parts.get(value["part"]) or "null") if isinstance(value, dict) and set(value) == {"part"} else value


def there(world, parts, now_us=None):
    """(which of the four, s since somebody was seen or None)"""
    world = whole(world, parts)
    if not isinstance(world, dict):
        return UNKNOWN, None
    here, heard = whole(world.get("here"), parts) or {}, whole(world.get("heard"), parts) or {}
    if (whole(world.get("people_in_view"), parts) or 0) > 0:
        return VIEW, None
    if "someone" not in here:
        return UNKNOWN, None
    if here["someone"]:
        since, now = here.get("unseen_since_us"), now_us
        return UNSEEN, (now - since) / 1e6 if since and now else None
    ago = heard.get("spoke_ms_ago")
    return (VOICE if ago is not None and ago < MINUTE_MS else NOBODY), None


def read(folder, since, until):
    """[(ms, "a skill" or "a thought", which of the four, s unseen, whether a thought had an action)]"""
    parts, worlds, out, waits = {}, {}, [], {}
    for row in rows(folder):
        what, name = row.get("what"), str(row.get("id", ""))
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "facts":
            worlds[name] = of(row, "words", "world"), parts, row.get("at_us")
        elif what == "asked" and of(row, "facts", "round") in (None, 1) and since <= row["at_ms"] < until:
            cause = of(row, "facts", "cause")
            if cause in ("skills", "change", "clock"):
                waits[name] = [row["at_ms"], "a skill" if cause == "skills" else "a thought", *there(*worlds.get(name, (None, parts))), False]
                out.append(waits[name])
        elif what == "answered" and name in waits:
            waits.pop(name)[4] = bool(wishes(of(row, "words", "text") or ""))
    return out


def show(calls, found, hours):
    new, how = lost.new_ones(found), {at: (how, skill) for at, _, how, skill in found}
    print(f"{len(calls)} questions in {60 * hours:.0f} min\n\n| by the lamp's own facts | a skill | of these a pick | new ones | a thought | of these with an action |\n|---|---:|---:|---|---:|---:|")
    sums = {}
    for which in ALL:
        skills, thoughts = [one for one in calls if one[1:3] == ["a skill", which]], [one for one in calls if one[1:3] == ["a thought", which]]
        picks = [how[one[0]][1] for one in skills if how.get(one[0], (None,))[0] == again.PICK]
        names = collections.Counter(how[one[0]][1] for one in skills if one[0] in new)
        sums[which] = len(skills), len(picks), sum(names.values()), len(thoughts), sum(one[4] for one in thoughts)
        print(f"| {which} | {sums[which][0]} | {sums[which][1]} | " + (" · ".join(f"{name} {n}" for name, n in names.most_common()) or "0") + f" | {sums[which][3]} | {sums[which][4]} |")
    gone = [one[3] for one in calls if one[2] == UNSEEN and one[3] is not None]
    if gone:
        steps = (10, 60, 300, float("inf"))
        print("\nOut of view, nobody was seen for: " + " · ".join(f"{name} {sum(low <= s < high for s in gone)}" for name, low, high in zip(("under 10 s", "10 s to a minute", "1 to 5 min", "longer"), (0, *steps), steps)))
    print(f"\n**A rule by \"nobody is here\" reaches {sums[VOICE][0] + sums[NOBODY][0]} of {sum(one[0] for one in sums.values())} questions on skills and {sums[VOICE][3] + sums[NOBODY][3]} of {sum(one[3] for one in sums.values())} thoughts.**")
    return sums


def test():
    parts = {"h": '{"someone": true, "unseen_since_us": 5000000}'}
    assert there({"people_in_view": 1, "here": {"someone": False}}, {}) == (VIEW, None)
    assert there({"people_in_view": 0, "here": {"part": "h"}}, parts, 65_000_000) == (UNSEEN, 60.0)
    assert there({"here": {"someone": False}, "heard": {"spoke_ms_ago": 100}}, {})[0] == VOICE and there({"here": {"someone": False}, "heard": {"spoke_ms_ago": 99_000}}, {})[0] == NOBODY
    assert there(None, {})[0] == there({"here": None}, {})[0] == UNKNOWN
    day = []
    def one(name, at, cause, world, text):
        day.extend([{"what": "facts", "id": name, "at_ms": at, "at_us": 65_000_000, "words": {"world": world}},
                    {"what": "asked", "id": name, "at_ms": at, "facts": {"cause": cause, "round": 1}, "words": {"messages": [{"role": "system", "content": "- sip: a sip"}, {"role": "user", "content": "Now:\n"}]}},
                    {"what": "answered", "id": name, "at_ms": at + 5, "facts": {"ended": "whole"}, "words": {"text": text}}])
    one("1", 10, "skills", {"people_in_view": 1, "here": {"someone": True}}, "sip: dry"), one("2", 20, "skills", {"here": {"someone": False}}, "none")
    one("3", 30, "change", {"here": {"someone": False}}, "actions:\n- act: nod"), one("4", 40, "clock", {"here": {"someone": True, "unseen_since_us": 5_000_000}}, "actions: none")
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        sums = show(read(folder, 0, 99), asked(folder, 0, 99), 1)
    assert sums == {VIEW: (1, 1, 1, 0, 0), UNSEEN: (0, 0, 0, 1, 0), VOICE: (0, 0, 0, 0, 0), NOBODY: (1, 0, 0, 1, 1), UNKNOWN: (0, 0, 0, 0, 0)}, sums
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
    calls = read(given.record, since, until)
    if not calls:
        sys.exit("NOTHING READ: no question in that time")
    show(calls, asked(given.record, since, until), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
