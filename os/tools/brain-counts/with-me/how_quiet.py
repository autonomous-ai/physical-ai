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
*something else holds it*. Neither: no one cause."""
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


def noise(name):
    """When there was a word or somebody spoke, and every look at the world: (ms, whether it was then)."""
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
                yield at, at
            elif topic == "world/state":
                turn = with_me.of(body, "signals", "turn") or body.get("turn") or {}
                doing = with_me.of(body, "self", "doing") or []
                voice = any(isinstance(act, dict) and act.get("who") == "voice" and act.get("what") == "speaking" for act in doing)
                if turn.get("state") not in (None, "ended") or voice:
                    yield at, at
                else:
                    ago = body.get("lamp_last_spoke_ms_ago")
                    yield at, at - ago if isinstance(ago, (int, float)) else None


class Quiet:
    def __init__(self, seen):
        self.at, self.last = [], []
        for at, word in sorted(seen, key=lambda one: one[0]):
            self.at.append(at)
            self.last.append(max(word or 0, self.last[-1] if self.last else 0))

    def of(self, at):
        """For how long it had been quiet, in ms. None where nobody had looked at the world for a while."""
        n = bisect.bisect_right(self.at, at) - 1
        return at - self.last[n] if n >= 0 and self.last[n] and at - self.at[n] <= LOOK else None

    def longest(self, since, until):
        looks = self.at[bisect.bisect_right(self.at, since):bisect.bisect_right(self.at, until)]
        return max((self.of(at) or 0 for at in looks), default=0)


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
        out.append((number, quiet.longest(stepped, end), root != row[-1]["root"], row[-1]["how"] == "heard"))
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
    sums = collections.Counter("heard" if heard else SHORT if longest <= number else OTHER for number, longest, _, heard in some)
    print(f"\n| of the {len(some)} | |\n|---|---:|\n" + "\n".join(f"| {what} | {sums[what]} |" for what in ("heard", SHORT, OTHER)))
    others = [one for one in some if one[0] >= one[1] and not one[3]]
    print(f"\n- of the {len(others)} it was too short for, the number came from an earlier remark's no in {sum(one[2] for one in others)}")
    if len(some) < 20:
        print("- fewer than twenty: too few to say")
        return None
    said = next((what for what in (SHORT, OTHER) if 2 * sums[what] >= len(some)), "no one cause")
    print(f"- **{said}**")
    return said


def test():
    ask = lambda at, name, words: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": words}})  # noqa: E731
    no = lambda at, name: (at, "mind/decision", {"id": f"d-{at}", "cause": "moment", "cause_id": name, "quiet": "others_are_talking"})  # noqa: E731

    def day(waits, comes, taken=False):
        """Places an hour apart: its voice says no after `waits` ms of quiet; behind it somebody speaks, and then it is quiet for `comes` ms until they go."""
        told, gone, seen = [], [], []
        for n in range(24):
            at = (n + 1) * 3_600_000
            told += [ask(at - 100, f"r{n}", f"thing {n}"), no(at, f"r{n}")]
            end = at + 1_000 + comes
            if taken:
                told += [ask(at + 200, f"q{n}", f"other {n}"), no(at + 500, f"q{n}")]
            gone.append((end, f"{'other' if taken else 'thing'} {n}", "they went before there was room for it"))
            seen += [(t, at - waits) for t in range(at - waits, at + 300, 100)] + ([(at + 300, at + 300)] if taken else []) + [(at + 1_000, at + 1_000)] + [(t, at + 1_000) for t in range(at + 1_100, end + 1, 100)]
        return count(kept.places(kept.kept(told, gone)), Quiet(seen), [(n + 1) * 3_600_000 + 1_500 for n in range(24)])
    assert tell(day(8_000, 6_000)) == SHORT and tell(day(2_000, 6_000)) == OTHER
    out = day(8_000, 6_000, taken=True)
    assert len(out) == 24 and all(number == 8_000 and other for number, _, other, _ in out), out[:2]
    assert tell(day(8_000, 2_000)) is None
    # A gap in the looks at the world is no quiet.
    assert Quiet([(1, 1), (10_000, None)]).of(9_000) is None and Quiet([(1, 1), (1_000, None)]).of(2_501) == 2_500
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
