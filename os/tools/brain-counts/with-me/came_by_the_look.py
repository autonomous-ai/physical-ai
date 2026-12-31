"""A look says "who: came, …". How often, when nobody is there? And how soon, when somebody sits down? (Stage's `thought/sees_somebody`, 8244181239 on #13331: the look's own word is to tell the world that somebody is here.)
No model, no picture; no word a look wrote is printed.
topics: world/state

    came_by_the_look.py --day YYYY-MM-DD --from HH:MM --to HH:MM [--nobody-there] RECORD BUS...
    came_by_the_look.py --test

RECORD: the folder of the thinking's day.*.jsonl. Today's look has no "near, at my desk" yet, so this counts what it says of anybody at all: **more than Stage's topic will say, never less by that.**
**One coming, by one picture:** a look whose `who` says "came".
**By two, as Stage has it:** the next look doesn't take it back. It takes it back if its `who` says "left" and nobody else came. None within `SOON`: not known, and told apart. The second look says so by "changed: no" as well: whoever was there still is.
**An arrival:** a coming by two pictures while the world has nobody (`here.someone` not true, no face in view), and none by this rule in the ten minutes before without a "left" since: whoever is there needs no second hello.
**A `who` it can't read** is told, and more than 1 in 20 of them give no verdict.
**Bar, Stage's, set before any run,** in a stretch where nobody was there: 0 arrivals. Fewer than `FEW` looks that compare two pictures: no verdict. Where somebody was, the times are told and no bar: whether they had really come, the readers know.
**What it can't say:** whether a "came" was a coat, a screen or a guard. And a look that was cut or never asked is no look."""
import argparse
import bisect
import collections
import datetime
import pathlib
import re
import sys

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parent.parent / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402
from head_to_whats_new import field  # noqa: E402

WORLD, SOON, STAY, FEW = "world/state", 60_000, 600_000, 100


def who(text):
    """'came', 'left', 'both', None for nobody, or 'unread': something stands there in a form this doesn't know"""
    if field(text, "changed").lower().startswith("no"):
        return None
    said = field(text, "who").lower().strip("\"' ")
    came, left = (re.search(rf"(^|[;.]|\band)\s*[\"']?{word}\b", said) for word in ("came", "left"))
    return "both" if came and left else "came" if came else "left" if left else None if not said or re.match(r"(no|none|nobody)\b", said) else "unread"


def looks(rows, since, until):
    """([(asked at, answered at, who)], how many had no older picture beside them)"""
    out, asked, alone = [], {}, 0
    for row in rows:
        name, facts = row.get("id") or "", row.get("facts") or {}
        if row.get("by") != "stream" or not name.endswith("-look"):
            continue
        if row.get("what") == "asked":
            asked[name] = row["at_ms"]
        elif row.get("what") == "answered" and facts.get("ended") == "whole" and since <= row["at_ms"] < until:
            text = with_me.of(row, "words", "text")
            if field(text, "changed"):
                out.append((asked.get(name, row["at_ms"] - (facts.get("took_ms") or 0)), row["at_ms"], who(text)))
            else:
                alone += 1
    return sorted(out), alone


def empty_now(world):
    return not (world.get("people_in_view") or 0) and (world.get("here") or {}).get("someone") is not True


def nobody(worlds, at):
    """Whether the world had nobody just then; None: it wasn't told."""
    last = bisect.bisect_right(worlds, (at, True)) - 1
    return worlds[last][1] if last >= 0 and at - worlds[last][0] <= 5_000 else None


def count(seen, worlds):
    out, held = [], None
    for n, (asked, at, what) in enumerate(seen):
        if what == "left":
            held = None
        if what not in ("came", "both"):
            continue
        second = seen[n + 1] if n + 1 < len(seen) and seen[n + 1][0] - at < SOON else None
        end = "no second look" if second is None else "taken back" if second[2] == "left" else "twice"
        empty = nobody(worlds, at)
        new = end == "twice" and empty is True and (held is None or second[1] - held > STAY)
        if end == "twice":
            held = second[1]
        out.append({"at": asked, "one": at, "two": second and second[1], "end": end, "empty": empty, "new": new})
    return out


def tell(seen, alone, comings, empty):
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, with_me.ZONE).strftime("%H:%M:%S")  # noqa: E731
    ends = collections.Counter(one["end"] for one in comings)
    unread = sum(one[2] == "unread" for one in seen)
    print(f"{len(seen)} looks over two pictures, {alone} over one alone; **{unread} with a `who` in a form this doesn't know**\n\n| | |\n|---|---:|\n| \"who: came\", by one picture | {len(comings)} |")
    for name in ("twice", "taken back", "no second look"):
        print(f"| of them {name} | {ends[name]} |")
    print(f"| of them while the world had nobody | {sum(one['empty'] is True for one in comings)} |\n| the world's word is missing there | {sum(one['empty'] is None for one in comings)} |")
    new = [one for one in comings if one["new"]]
    print(f"| **arrivals: twice, and nobody was there** | **{len(new)}** |\n")
    if new:
        print("| the picture was taken | first word after, s | second word after, s |\n|---|---:|---:|")
        for one in new:
            print(f"| {clock(one['at'])} | {(one['one'] - one['at']) / 1000:.1f} | {(one['two'] - one['at']) / 1000:.1f} |")
    if not empty:
        return None
    held = None if len(seen) < FEW or 20 * unread > len(seen) else not new
    print(f"\n**Nobody was there, so 0 arrivals wanted: {'too few looks, or too many unread, to say' if held is None else 'held' if held else 'MISSED'}**")
    return held


def test():
    def look(name, at, text, ended="whole"):
        return [{"by": "stream", "what": "asked", "id": f"{name}-look", "at_ms": at}, {"by": "stream", "what": "answered", "id": f"{name}-look", "at_ms": at + 1_000, "facts": {"ended": ended}, "words": {"text": text}}]
    came, left, same, moved = "changed: yes\nwho: came, somebody in blue", "changed: yes\nwho: left, somebody", "changed: no\nwho:", "changed: yes\nthing: moved, a cup\nwho: no"
    assert [who(text) for text in (came, left, same, moved, "changed: yes\nwho: left, one; came, another", "changed: no\nwho: came, somebody")] == ["came", "left", None, None, "both", None]
    assert [who("changed: yes\nwho: " + said) for said in ("no, somebody who came earlier is in both", "", "nobody", '"came", a hand', "Came. An arm", "a person in a red coat", "left, one, and came, another")] == [None, None, None, "came", "came", "unread", "both"]
    empty = [(at, empty_now({"people_in_view": 0, "here": {"someone": False}})) for at in range(0, 2_000_000, 1_000)]

    def play(*texts, world=empty, step=10_000):
        rows = [row for n, text in enumerate(texts) for row in look(f"s{n}", n * step, text)]
        seen, alone = looks(rows, 0, 10**9)
        return count(seen, world), alone
    news = lambda *texts, **more: sum(one["new"] for one in play(*texts, **more)[0])  # noqa: E731
    assert news(came, same) == news(came, moved) == news(came, came) == 1
    assert news(came, left) == 0 and play(came, left)[0][0]["end"] == "taken back"
    assert news(came) == 0 and play(came)[0][0]["end"] == "no second look" and news(came, same, step=70_000) == 0
    # Still there: no second hello. Gone and back: one more.
    assert news(came, same, came, same) == 1 and news(came, same, left, came, same) == 2
    # The world had them already, or said nothing at all.
    assert news(came, same, world=[(at, empty_now({"people_in_view": 1})) for at in range(0, 100_000, 1_000)]) == 0 and news(came, same, world=[]) == 0 and play(came, same, world=[])[0][0]["empty"] is None
    # A first look has nothing beside it, a cut one is none.
    assert looks(look("a", 0, "seen: a desk\nnext: nothing"), 0, 10**9) == ([], 1) and looks(look("a", 0, came, "cut"), 0, 10**9) == ([], 0)
    seen = [(n, n, None) for n in range(FEW)]
    assert tell(seen, 0, [], True) is True and tell([(n, n, "unread") for n in range(FEW)], 0, [], True) is None and tell(seen[1:], 0, [], True) is None and tell(seen, 0, play(came, same)[0], True) is False and tell(seen, 0, [], False) is None
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("bus", nargs="*")
    for name in ("--day", "--to"):
        given.add_argument(name)
    given.add_argument("--from", dest="begin")
    given.add_argument("--nobody-there", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    worlds = ot.need(sorted((one[0], one[1], empty_now(one[2])) for name in given.bus for one in ot.messages(name, (WORLD,)) if one[1] == WORLD and since - 5_000 <= one[0] <= until), WORLD)
    seen, alone = looks(with_me.rows(given.record), since, until)
    if not seen and not alone:
        sys.exit("**This record has no look in that stretch: nothing can be said, neither held nor missed.**")
    tell(seen, alone, count(seen, [(at, was) for at, _, was in worlds]), given.nobody_there)


if __name__ == "__main__":
    main()
