#!/usr/bin/env python3
"""A remark of the lamp's own is kept until there is room for it. How long a quiet does it wait for, and does that ever come? (Reviewer 5, 8198885886 on #13165: 124 of 178 were never put to its voice a second time.)
No model is asked, no word is printed.

    how_quiet.py --record FOLDER --bus BUS... --day 2026-12-29 --span 08:02-12:38 --span 12:58-17:49 [--gave-way]     # act/request mind/decision act/progress hearing/line world/state thought/step
    how_quiet.py --test

By `kept_for_room` (`stream.rs`): its voice is asked again once a step has ended and it has been quiet for *longer* than in the longest quiet in which it had said "they are still talking". That number, `not_in_us`, only grows while something is kept,
and a newer remark that takes the place takes it over. *Quiet* is counted as the program does: since the last line heard, whatever it was, the lamp's own last word, or somebody speaking just now. From `world/state`, once a second, and `hearing/line`.
Right behind a no the quiet only goes on, and is longer than it was; so what counts is the quiet there was *once a step had ended since*.
What was kept, and where one place goes over to the next, is `what_ended_it.py`'s.
**Set before the run (Reviewer 5's),** over the places with a quiet of 3 s and more behind the last no, from twenty on: in half or more it never got longer than its number, *too short for its number*, and then who says "still talking" after so long a quiet is looked at, and not the number. In half or more it was long enough and there was no try,
*something else holds it*. Neither: no one cause.

**First run, 29 Dec (print 3570): something else holds it, 15 of 24,** heard 3, too short 6. So for those, of the looks at the world in which it had been quiet for longer than its number and a step had ended, *what stood in the way* by `kept_for_room`:
- *it waits for somebody:* one it knows was in view as it wished, and isn't now, while all who are there are known (`Who::misses_somebody`)
- *it can't tell who is there:* it was for somebody it knows, and the eyes haven't said who this is (`is_theirs`)
- *asked again:* its voice was asked, and the record has no no and no sound of it
- *nothing that can be seen here*
Each place goes to what stood there in most of its looks. **Set before the second run:** one of them is the cause if it has at least half of these places, from ten on."""
import argparse
import bisect
import collections
import datetime
import gzip
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import what_ended_it as kept  # noqa: E402
import with_me  # noqa: E402

ENOUGH, LOOK = 3_000, 2_000
SHORT, OTHER = "too short for its number", "something else holds it"
WAITS, WHO, AGAIN, NOTHING = "it waits for somebody", "it can't tell who is there", "asked again, and no more on the record", "nothing that can be seen here"


def noise(name):
    """When there was a word or somebody spoke, and every look at the world: (ms, when the last word was, who is in view or None)."""
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if '"hearing/line"' not in text and '"world/state"' not in text:
                continue
            try:
                one = json.loads(text)
                at, topic, body = one["at"], one["t"], one["b"]
            except (ValueError, KeyError, TypeError):
                continue
            if topic == "hearing/line" and body.get("final"):
                yield at, at, None
            elif topic == "world/state":
                turn = with_me.of(body, "signals", "turn") or body.get("turn") or {}
                doing = with_me.of(body, "self", "doing") or []
                voice = any(isinstance(act, dict) and act.get("who") == "voice" and act.get("what") == "speaking" for act in doing)
                who = tuple((with_me.of(one, "face", "n"), one.get("person")) for one in body.get("people") or [] if with_me.of(one, "face", "n") is not None or one.get("person"))
                if turn.get("state") not in (None, "ended") or voice:
                    yield at, at, who
                else:
                    ago = body.get("lamp_last_spoke_ms_ago")
                    yield at, at - ago if isinstance(ago, (int, float)) else None, who


class Quiet:
    def __init__(self, seen):
        self.at, self.last, self.who = [], [], []
        for at, word, who in sorted(seen, key=lambda one: one[0]):
            self.at.append(at)
            self.who.append(who if who is not None else self.who[-1] if self.who else ())
            self.last.append(max(word or 0, self.last[-1] if self.last else 0))

    def of(self, at):
        """For how long it had been quiet, in ms. None where nobody had looked at the world for a while."""
        n = bisect.bisect_right(self.at, at) - 1
        return at - self.last[n] if n >= 0 and self.last[n] and at - self.at[n] <= LOOK else None

    def longest(self, since, until):
        looks = self.at[bisect.bisect_right(self.at, since):bisect.bisect_right(self.at, until)]
        return max((self.of(at) or 0 for at in looks), default=0)


def in_the_way(row, quiet, number, since, until):
    """What stood in the way in most looks that had room by the quiet."""
    root = row[-1]
    if any(at > root["noes"][-1] for at in root["asked"]):
        return AGAIN
    n = max(bisect.bisect_right(quiet.at, root["asked"][0]) - 1, 0)
    to, way = quiet.who[n] if quiet.who else (), collections.Counter()
    has = lambda some, one: any(a is not None and a == b for other in some for a, b in zip(other, one))  # noqa: E731
    for n in range(bisect.bisect_right(quiet.at, since), bisect.bisect_right(quiet.at, until)):
        if (quiet.of(quiet.at[n]) or 0) <= number:
            continue
        there = quiet.who[n]
        all_known = all(person for _, person in there)
        if there and all_known and any(person and not has(there, (face, person)) for face, person in to):
            way[WAITS] += 1
        elif there and not all_known and any(person for _, person in to) and not any(has(to, one) for one in there):
            way[WHO] += 1
        else:
            way[NOTHING] += 1
    return way.most_common(1)[0][0] if way else NOTHING


def steps(name):
    """When each step ended."""
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if '"thought/step"' in text:
                try:
                    one = json.loads(text)
                    if one["t"] == "thought/step":
                        yield one["at"]
                except (ValueError, KeyError, TypeError):
                    continue


def count(rows, quiet, ended):
    """[(the number it waited for, the longest quiet behind the last no, whether another remark's no had set it, heard, thrown)] of each place."""
    out = []
    for row in rows:
        noes = [(quiet.of(at), one["root"], at) for one in row for at in one["noes"]]
        known = [no for no in noes if no[0] is not None]
        if not known:
            continue
        number, root, _ = max(known)
        last, end = max(at for *_, at in noes), row[-1]["at"] + row[-1]["s"] * 1000
        stepped = next(iter(ended[bisect.bisect_right(ended, last):]), end)
        longest = quiet.longest(stepped, end)
        out.append((number, longest, root != row[-1]["root"], row[-1]["how"] == "heard", in_the_way(row, quiet, number, stepped, end) if longest > number else None))
    return out


def tell(out):
    some = [one for one in out if one[1] >= ENOUGH]
    print(f"{len(out)} places in which something was kept, {len(some)} with a quiet of {ENOUGH // 1000} s and more behind the last no\n")
    if not some:
        return None
    at = lambda values, n: sorted(values)[min(len(values) * n // 10, len(values) - 1)] / 1000  # noqa: E731
    print("| seconds | a tenth under | the middle | nine in ten under |\n|---|---:|---:|---:|")
    for name, n in (("the quiet it waited for", 0), ("the longest there was behind the last no", 1)):
        values = [one[n] for one in some]
        print(f"| {name} | " + " | ".join(f"{at(values, tenth):.1f}" for tenth in (1, 5, 9)) + " |")
    sums = collections.Counter("heard" if heard else SHORT if longest <= number else OTHER for number, longest, _, heard, _ in some)
    print(f"\n| of the {len(some)} | |\n|---|---:|\n" + "\n".join(f"| {what} | {sums[what]} |" for what in ("heard", SHORT, OTHER)))
    others = [one for one in some if one[0] >= one[1] and not one[3]]
    print(f"\n- of the {len(others)} it was too short for, the number came from an earlier remark's no in {sum(one[2] for one in others)}")
    ways = collections.Counter(one[4] for one in some if one[1] > one[0] and not one[3])
    print("\n| what stood in the way of the others | places |\n|---|---:|\n" + "\n".join(f"| {way} | {ways[way]} |" for way in (WAITS, WHO, AGAIN, NOTHING)))
    held = sum(ways.values())
    print(f"\n- of these {held}: " + ("fewer than ten, too few to say" if held < 10 else f"**{next((way for way in (WAITS, WHO, AGAIN, NOTHING) if 2 * ways[way] >= held), 'no one of them')}**"))
    if len(some) < 20:
        print("- fewer than twenty: too few to say")
        return None
    said = next((what for what in (SHORT, OTHER) if 2 * sums[what] >= len(some)), "no one cause")
    print(f"- **{said}**")
    return said


def test():
    ask = lambda at, name, words: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": words}})  # noqa: E731
    no = lambda at, name: (at, "mind/decision", {"id": f"d-{at}", "cause": "moment", "cause_id": name, "quiet": "others_are_talking"})  # noqa: E731

    ana, ben, new = (1, "p-ana"), (2, "p-ben"), (9, None)

    def day(waits, comes, taken=False, before=(ana,), behind=(ana,), again=False):
        """Places an hour apart: its voice says no after `waits` ms of quiet; behind it somebody speaks, and then it is quiet for `comes` ms until they go."""
        told, gone, seen = [], [], []
        for n in range(24):
            at = (n + 1) * 3_600_000
            told += [ask(at - 100, f"r{n}", f"thing {n}"), no(at, f"r{n}")]
            end = at + 1_000 + comes
            if taken:
                told += [ask(at + 200, f"q{n}", f"other {n}"), no(at + 500, f"q{n}")]
            if again:
                told.append(ask(at + 4_000, f"r{n}-again-1", f"thing {n}"))
            gone.append((end, f"{'other' if taken else 'thing'} {n}", "they went before there was room for it"))
            seen += [(t, at - waits, before) for t in range(at - waits, at + 300, 100)] + ([(at + 300, at + 300, before)] if taken else []) + [(at + 1_000, at + 1_000, None)] + [(t, at + 1_000, behind) for t in range(at + 1_100, end + 1, 100)]
        return count(kept.places(kept.kept(told, gone)), Quiet(seen), [(n + 1) * 3_600_000 + 1_500 for n in range(24)])
    assert tell(day(8_000, 6_000)) == SHORT and tell(day(2_000, 6_000)) == OTHER
    out = day(8_000, 6_000, taken=True)
    assert len(out) == 24 and all(number == 8_000 and other for number, _, other, *_ in out), out[:2]
    assert tell(day(8_000, 2_000)) is None
    way = lambda **more: {one[4] for one in day(2_000, 6_000, **more)}  # noqa: E731
    assert way(before=(ana, ben)) == {WAITS} and way(before=(ana, ben), behind=(ana, new)) == {NOTHING} and way(behind=(new,)) == {WHO} and way() == {NOTHING} and way(again=True) == {AGAIN}
    assert way(before=(ana, ben), behind=()) == {NOTHING}, "turned away, with no face to see, nobody has left"
    # A gap in the looks at the world is no quiet.
    assert Quiet([(1, 1, ()), (10_000, None, ())]).of(9_000) is None and Quiet([(1, 1, ()), (1_000, None, ())]).of(2_501) == 2_500
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--record")
    given.add_argument("--bus", nargs="+")
    given.add_argument("--day", default="2026-12-29")
    given.add_argument("--span", action="append", default=[], help="HH:MM-HH:MM; added up")
    given.add_argument("--gave-way", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000  # noqa: E731
    bus, gone = [one for name in given.bus for one in kept.of_the_bus(name)], kept.pages(given.record)
    quiet, out = Quiet(one for name in given.bus for one in noise(name)), []
    ended = sorted(at for name in given.bus for at in steps(name))
    if not quiet.at or not ended:
        sys.exit("no world/state, or no thought/step in it: nothing can be said")
    for since, until in ([ms(clock) for clock in span.split("-")] for span in given.span or ["00:00-23:59"]):
        found = kept.kept([one for one in bus if since <= one[0] <= until], [one for one in gone if since <= one[0] <= until + kept.LATER], kept.NO_ROOM | kept.GAVE_WAY if given.gave_way else kept.NO_ROOM)
        out += count(kept.places(found), quiet, ended)
    return tell(out) and None


if __name__ == "__main__":
    main()
