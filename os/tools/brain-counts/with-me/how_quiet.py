#!/usr/bin/env python3
"""A remark of the lamp's own is kept until there is room for it. How long a quiet does it wait for, and does that ever come? (Reviewer 5, 8198885886 on #13165: 124 of 178 were never put to its voice a second time.)
No model is asked, no word is printed.

    how_quiet.py --record FOLDER --bus BUS... --day 2026-12-29 --span 08:02-12:38 --span 12:58-17:49 [--gave-way]     # act/request mind/decision act/progress hearing/line world/state thought/step call/verdict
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
- *asked again:* its voice was asked, and said no for another reason, by its code, or the record has no more of it (Reviewer 5, 8199469488: up to eight of the 15)
- *nothing that can be seen here*
Each place goes to what stood there in most of its looks. **Set before the second run:** one of them is the cause if it has at least half of these places, from ten on.

**Second run (print 3580): "nothing that can be seen here", 12 of 15,** nobody was waited for. So three things are counted better now, before the third:
- *when it was over.* A line to the lamp ends what it kept the moment it is judged one (`Fresh::is_over`), and so does any word of the lamp's own; its page tells so later, and till then a quiet was counted that could win nothing. Of builds before 0f42062cd4, `--ends-by-a-line`
- *by how much.* The program takes its number as the end reaches it, some tenths of a second behind the no: a quiet that was longer by less than a second is as good as its number, and goes to *too short*
- *a line that nobody spoke* sets no quiet back since `bdf4432363` (`voices.rs`): `--nobody-spoke` for that build and later ones
Set before the third run: the same bars.
- *its voice had another of its own to weigh* (Reviewer 5, 8199765246): `kept_for_room` asks nothing as long as `Stream::saying` has one in it, any talk a step wrote, from its `act/request` until it is settled or said. A place goes there if more of its looks with room fall into one than under any other row (Arena, 8200639464: one of six had been enough); where two are even it stands as that, and is nobody's (8201380620). The parts of a day are read as one, or a talk asked for in one and settled in the next was never busy.
**Read:** half or more busy so, that is the cause, and what goes first is the question. Half or more still "nothing": a red test, and a line in the journal. Under ten: too few to say."""
import argparse
import bisect
import collections
import datetime
import gzip
import json
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import what_ended_it as kept  # noqa: E402
import with_me  # noqa: E402

ENOUGH, LOOK, AS_GOOD = 3_000, 2_000, 1_000
SHORT, OTHER = "too short for its number", "something else holds it"
TIED, BUSY, WAITS, WHO, AGAIN, NOTHING = "two of these as often", "its voice had another of its own to weigh", "it waits for somebody", "it can't tell who is there", "asked again", "nothing that can be seen here"


def verdicts(name, asked=None):
    """Of the bus: the lines judged as nobody's or the lamp's own; when a line was judged to be the lamp's, and when a stop or a wait; when the lamp began to speak, and when with a remark; and from when to when its voice had a talk of the thinking's."""
    nobodys, theirs, stops, own, remarks, busy = set(), [], [], [], [], []
    asked = {} if asked is None else asked
    answers = asked.setdefault("answers", set())
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if not any(topic in text for topic in ('"call/verdict"', '"act/progress"', '"act/request"', '"mind/decision"')):
                continue
            try:
                one = json.loads(text)
                at, topic, body = one["at"], one["t"], one["b"]
            except (ValueError, KeyError, TypeError):
                continue
            if topic == "call/verdict":
                if body.get("said_to") in ("nobody", "own"):
                    nobodys.add(body.get("line"))
                if with_me.of(body, "called", "open") is True or body.get("kind") in ("stop", "pause"):
                    theirs.append(at)
                if body.get("kind") in ("stop", "pause"):
                    stops.append(at)
            elif topic == "act/request" and body.get("from") == "thought" and with_me.of(body, "action", "kind") == "talk":
                asked[body["id"]] = at
            elif topic == "mind/decision":
                if body.get("cause") == "line":
                    answers.update(body.get("says") or [])
                elif body.get("quiet"):
                    busy += [(asked.pop(name), at) for name in [body.get("cause_id")] if name in asked]
                else:
                    asked.update({said: asked[body["cause_id"]] for said in body.get("says") or [] if body.get("cause_id") in asked})
            elif topic == "act/progress" and body.get("kind") == "speech":
                if body.get("status") == "started":
                    own.append(at)
                    if body.get("id") not in answers:
                        remarks.append(at)
                elif body.get("status") in ("done", "failed", "stopped"):
                    # The talk and each line of it have an end; the last one told ends it.
                    for name in (body.get("id"), body.get("cause")):
                        if name in asked:
                            busy.append((asked[name], at))
    return {"nobodys": nobodys, "theirs": theirs, "stops": stops, "own": own, "remarks": remarks, "busy": sorted(busy)}


def begins(name):
    """When the first row of a part was, so that they're read in turn."""
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            try:
                return json.loads(text)["at"]
            except (ValueError, KeyError, TypeError):
                continue
    return 0


def noise(name, nobodys=frozenset()):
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
            if topic == "hearing/line" and body.get("final") and body.get("line") not in nobodys:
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


def in_the_way(row, quiet, number, since, until, busy=()):
    """What stood in the way in most looks that had room by the quiet."""
    root = row[-1]
    if any(at > root["noes"][-1] for at in root["asked"]):
        return f"{AGAIN}: {root['last']}" if root["last"] else f"{AGAIN}, and no more on the record"
    n = max(bisect.bisect_right(quiet.at, root["asked"][0]) - 1, 0)
    to, way = quiet.who[n] if quiet.who else (), collections.Counter()
    has = lambda some, one: any(a is not None and a == b for other in some for a, b in zip(other, one))  # noqa: E731
    for n in range(bisect.bisect_right(quiet.at, since), bisect.bisect_right(quiet.at, until)):
        if (quiet.of(quiet.at[n]) or 0) <= number:
            continue
        there = quiet.who[n]
        # Not the one that is kept: it is asked for after this, or not at all.
        if any(begins <= quiet.at[n] < ends for begins, ends in busy if begins not in root["asked"]):
            way[BUSY] += 1
            continue
        all_known = all(person for _, person in there)
        if there and all_known and any(person and not has(there, (face, person)) for face, person in to):
            way[WAITS] += 1
        elif there and not all_known and any(person for _, person in to) and not any(has(to, one) for one in there):
            way[WHO] += 1
        else:
            way[NOTHING] += 1
    if not way:
        return NOTHING
    (first, most), *others = way.most_common()
    return TIED if others and others[0][1] == most else first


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


def count(rows, quiet, ended, over=(), hushed=(), busy=()):
    """[(the number it waited for, the longest quiet behind the last no, whether another remark's no had set it, heard, thrown)] of each place."""
    out = []
    for row in rows:
        noes = [(quiet.of(at), one["root"], at) for one in row for at in one["noes"]]
        known = [no for no in noes if no[0] is not None]
        if not known:
            continue
        number, root, _ = max(known)
        last, end = max(at for *_, at in noes), row[-1]["at"] + row[-1]["s"] * 1000
        # What gave way to somebody's words is ended by a stop or another remark of its own alone (`hushed_since`).
        ends = hushed if row[-1]["gave way"] else over
        end = min([end, *ends[bisect.bisect_right(ends, last):][:1]])
        stepped = next(iter(ended[bisect.bisect_right(ended, last):]), end)
        longest = quiet.longest(stepped, end)
        out.append((number, longest, root != row[-1]["root"], row[-1]["how"] == "heard", in_the_way(row, quiet, number, stepped, end, busy) if longest > number + AS_GOOD else None))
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
    sums = collections.Counter("heard" if heard else SHORT if longest <= number + AS_GOOD else OTHER for number, longest, _, heard, _ in some)
    print(f"\n| of the {len(some)} | |\n|---|---:|\n" + "\n".join(f"| {what} | {sums[what]} |" for what in ("heard", SHORT, OTHER)))
    others = [one for one in some if one[0] + AS_GOOD >= one[1] and not one[3]]
    print(f"\n- of the {len(others)} it was too short for, the number came from an earlier remark's no in {sum(one[2] for one in others)}")
    ways = collections.Counter(one[4] for one in some if one[1] > one[0] + AS_GOOD and not one[3])
    more = [one[1] - one[0] for one in some if one[1] > one[0] + AS_GOOD and not one[3]]
    if more:
        print("\nit was longer than its number by, s: " + " · ".join(f"{value / 1000:.0f}" for value in sorted(more)))
    print("\n| what stood in the way of the others | places |\n|---|---:|\n" + "\n".join(f"| {way} | {ways[way]} |" for way in sorted(ways, key=ways.get, reverse=True)))
    held = sum(ways.values())
    print(f"\n- of these {held}: " + ("fewer than ten, too few to say" if held < 10 else f"**{next((way for way in ways if 2 * ways[way] >= held), 'no one of them')}**"))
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

    def day(waits, comes, taken=False, before=(ana,), behind=(ana,), again=False, over=(), busy=()):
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
            if again == "late":
                told.append((at + 7_000, "mind/decision", {"id": f"d-{at}-2", "cause": "moment", "cause_id": f"r{n}-again-1", "quiet": "late"}))
            gone.append((end, f"{'other' if taken else 'thing'} {n}", "they went before there was room for it"))
            seen += [(t, at - waits, before) for t in range(at - waits, at + 300, 100)] + ([(at + 300, at + 300, before)] if taken else []) + [(at + 1_000, at + 1_000, None)] + [(t, at + 1_000, behind) for t in range(at + 1_100, end + 1, 100)]
        return count(kept.places(kept.kept(told, gone)), Quiet(seen), [(n + 1) * 3_600_000 + 1_500 for n in range(24)], [(n + 1) * 3_600_000 + at for n in range(24) for at in over], busy=[((n + 1) * 3_600_000 + since, (n + 1) * 3_600_000 + until) for n in range(24) for since, until in busy])
    # Longer by less than a second is as good as its number; and once they spoke to the lamp nothing was to be won.
    assert tell(day(5_500, 6_000)) == SHORT and tell(day(2_000, 6_000, over=[2_000])) is None
    assert tell(day(8_000, 6_000)) == SHORT and tell(day(2_000, 6_000)) == OTHER
    out = day(8_000, 6_000, taken=True)
    assert len(out) == 24 and all(number == 8_000 and other for number, _, other, *_ in out), out[:2]
    assert tell(day(8_000, 2_000)) is None
    way = lambda **more: {one[4] for one in day(2_000, 6_000, **more)}  # noqa: E731
    assert way(before=(ana, ben)) == {WAITS} and way(before=(ana, ben), behind=(ana, new)) == {NOTHING} and way(behind=(new,)) == {WHO} and way() == {NOTHING} and way(again=True) == {AGAIN + ", and no more on the record"}
    assert way(busy=[(1_200, 3_000), (3_000, 5_000), (5_000, 9_000)]) == {BUSY} and way(busy=[(1_200, 1_900)]) == {NOTHING} and way(behind=(new,), busy=[(1_200, 1_900)]) == {WHO}
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder, "bus.jsonl")
        name.write_text("\n".join(json.dumps({"at": at, "t": topic, "b": body}) for at, topic, body in [
            ask(1_000, "a", "x"), no(3_000, "a"), ask(5_000, "b", "y"), (6_000, "mind/decision", {"cause": "moment", "cause_id": "b", "says": ["b-s1"]}),
            (6_500, "act/progress", {"id": "b-s1", "kind": "speech", "status": "started"}), (8_000, "act/progress", {"id": "b-s1", "kind": "speech", "status": "done"}),
            (9_000, "mind/decision", {"cause": "line", "cause_id": "l-1", "says": ["c-s1"]}), (9_500, "act/progress", {"id": "c-s1", "kind": "speech", "status": "started"}),
            (9_900, "call/verdict", {"line": "l-2", "called": {"open": False}, "said_to": "nobody"}), (9_950, "call/verdict", {"line": "l-3", "called": {"open": False}, "kind": "stop"})]))
        got = verdicts(str(name))
        # The same in two parts.
        rows = name.read_text().split("\n")
        for part, some in (("1", rows[:1]), ("2", rows[1:])):
            pathlib.Path(folder, part).write_text("\n".join(some))
        held = {}
        assert begins(str(pathlib.Path(folder, "1"))) < begins(str(pathlib.Path(folder, "2")))
        assert [one for part in "12" for one in verdicts(str(pathlib.Path(folder, part)), held)["busy"]] == got["busy"]
        assert got == {"nobodys": {"l-2"}, "theirs": [9_950], "stops": [9_950], "own": [6_500, 9_500], "remarks": [6_500], "busy": [(1_000, 3_000), (5_000, 8_000)]}, got
    # Forty-six looks with room behind the wait: half of them busy.
    ties = {tuple(way(behind=(new,), busy=[(1_000, until)])) for until in range(1_100, 9_000, 100)}
    assert ties == {(WHO,), (TIED,), (BUSY,)}, ties
    assert way(again="late") == {AGAIN + ": late"}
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
    given.add_argument("--nobody-spoke", action="store_true")
    given.add_argument("--ends-by-a-line", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000  # noqa: E731
    bus, gone = [one for name in given.bus for one in kept.of_the_bus(name)], kept.pages(given.record)
    asked = {}
    heard, out = [verdicts(name, asked) for name in sorted(given.bus, key=begins)], []
    every = lambda what: [one for some in heard for one in some[what]]  # noqa: E731
    nobodys = set(every("nobodys")) if given.nobody_spoke else set()
    over, hushed = sorted([*(every("theirs") if given.ends_by_a_line else ()), *every("own")]), sorted([*every("stops"), *every("remarks")])
    if given.ends_by_a_line and not every("theirs"):
        sys.exit("no call/verdict in it: when it was over can't be said")
    quiet = Quiet(one for name in given.bus for one in noise(name, nobodys))
    ended = sorted(at for name in given.bus for at in steps(name))
    if not quiet.at or not ended:
        sys.exit("no world/state, or no thought/step in it: nothing can be said")
    for since, until in ([ms(clock) for clock in span.split("-")] for span in given.span or ["00:00-23:59"]):
        found = kept.kept([one for one in bus if since <= one[0] <= until], [one for one in gone if since <= one[0] <= until + kept.LATER], kept.NO_ROOM | kept.GAVE_WAY if given.gave_way else kept.NO_ROOM)
        out += count(kept.places(found), quiet, ended, over, hushed, every("busy"))
    return tell(out) and None


if __name__ == "__main__":
    main()
