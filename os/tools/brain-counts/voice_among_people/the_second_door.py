#!/usr/bin/env python3
"""A hello that `pai-mind` lets out beside the talk of others: how often does the voice hold it once more, and what would let it through?

    python3 -B -I the_second_door.py [--from HH:MM] [--to HH:MM] RUN...        the_second_door.py --test

RUN as voice_among_people.py reads it, with hearing/turn, call/verdict and call/pause. No model, no sound; it prints counts alone, no word and no name.

A remark of the lamp's own doesn't begin while somebody's line is open, or the newest isn't settled yet (`Desk::quiet`), and its words have 3 s to begin. As
Reviewer 1 counted it (31 Dec, #13331): a hello is handed over in each second in which the voice would hold it. Of those, in how many does it begin within 3 s:
  today      as the voice is
  the fact   the ask says that it may be said beside people who talk to each other: it waits for no line that is known by then to be said to others
  no call    it waits only for a line in which somebody called the lamp and that isn't settled yet
Beside both, the harm: of the hellos that begin so and wouldn't have today, how many begin into a line that turns out to be for the lamp, or that nobody settled.

The bars, written before any run, over all lists together:
  the fact is worth a field if of the hellos unsaid today at least half begin by it, and at most 1 in 20 of those it lets in begins into a line for the lamp
  no call is worth proposing only if the fact misses the first of these, and by the same two bars"""
import argparse, bisect, collections, datetime, importlib.util, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS = ("hearing/turn", "call/verdict", "call/pause")
WITHIN, LASTS = 3_000, 600      # `SAY_START_WITHIN_US`; a turn is told every 100 ms and good for 500
WAYS = ("today", "the fact", "no call")


class Desk:
    """What `Desk::quiet` goes by for a remark, as far as the record tells it."""

    def __init__(self):
        self.clear()
        self.called, self.last = [], None
        self.over = set()

    def clear(self):
        self.open = self.newest = self.before = self.wordless = self.others = None
        self.goes_on, self.unsettled = set(), set()

    def told(self, at, topic, body):
        line = body.get("line")
        if topic == "hearing/turn":
            self.last = at
            words = body.get("words")
            if words is False:
                self.wordless = line
            elif words is True and self.wordless == line:
                self.wordless = None
            if body["state"] == "ended":
                self.open = None if self.open == line else self.open
                if words is False:
                    self.unsettled.discard(line)
                return
            if self.newest != line:
                if self.newest not in self.goes_on:
                    self.before = self.newest
                self.newest = line
                self.unsettled.add(line)
            self.goes_on.discard(line)
            if body["state"] == "goes_on":
                self.goes_on.add(line)
            self.open = line
        elif topic == "call/pause":
            if body.get("to_others") is True:
                self.others = line
            elif body.get("to_others") is False and self.others == line:
                self.others = None
        elif line:
            called = bool((body.get("called") or {}).get("open"))
            if called:
                self.others = None if self.others == line else self.others
                self.wordless = None if self.wordless == line else self.wordless
            if body.get("settled"):
                self.called = [one for one in self.called if one != line]
                self.unsettled.discard(line)
                self.over.add(line)
            elif called and body.get("again") is None and line not in self.over and body.get("kind") not in ("stop", "pause") and line not in self.called:
                self.called.append(line)

    def holds(self):
        """By each way the line that holds it, or none."""
        waits = [self.newest] + ([self.before] if self.newest in self.goes_on else [])
        lines = ([self.open] if self.open else []) + [one for one in waits if one in self.unsettled]
        lines = [one for one in lines if one not in self.goes_on and one != self.wordless]
        call = self.called[0] if self.called else None
        first = lambda some: call or next(iter(some), None)
        return first(lines), first(one for one in lines if one != self.others), call


def stretches(told):
    """(from ms, the holder by each way), one behind the other; and of each line whether it was for the lamp, as it was settled."""
    desk, out, whose = Desk(), [], {}
    for at, topic, body in told:
        if desk.last is not None and desk.newest and at - desk.last > LASTS and desk.open:
            # Told no more: whoever spoke is gone, or the ears are.
            desk.clear()
            out.append((desk.last + LASTS, desk.holds()))
        if topic == "call/verdict" and body.get("settled") and body.get("line"):
            whose[body["line"]] = bool((body.get("called") or {}).get("open"))
        desk.told(at, topic, body)
        now = desk.holds()
        if not out or out[-1][1] != now:
            out.append((at, now))
    return out, whose


def count(told):
    told = sorted(told, key=lambda one: one[0])
    out, whose = stretches(told)
    got = collections.Counter()
    if not out:
        return got
    starts = [at for at, _ in out]
    for second in range(-(-starts[0] // 1000), told[-1][0] // 1000 + 1):
        at = second * 1000
        here = bisect.bisect_right(starts, at) - 1
        if out[here][1][0] is None:
            continue
        got["held"] += 1
        begins = []
        for way in range(3):
            some = here
            while some < len(out) and starts[some] <= at + WITHIN and out[some][1][way] is not None:
                some += 1
            begins.append(some if some < len(out) and starts[some] <= at + WITHIN else None)
        got["today"] += begins[0] is not None
        for way in (1, 2):
            if begins[0] is None and begins[way] is not None:
                got[WAYS[way]] += 1
            if begins[way] is not None and begins[way] != begins[0]:
                # Sooner than today, or only so: into which line?
                into = out[begins[way]][1][0]
                if into is not None:
                    got[WAYS[way] + " into a line"] += 1
                    got[WAYS[way] + (" for the lamp" if whose.get(into) else " that nobody settled" if into not in whose else " for others")] += 1
    return got


def shown(name, got):
    unsaid = got["held"] - got["today"]
    part = lambda some, of: f"{some} of {of}" + (f" ({100 * some / of:.0f} %)" if of else "")
    print(f"{name}: held in {got['held']} seconds; within 3 s it begins today in {part(got['today'], got['held'])}, unsaid {unsaid}")
    for way in WAYS[1:]:
        into = got[way + " into a line"]
        print(f"  {way}: of the unsaid it lets in {part(got[way], unsaid)}; begun into a line that is still open or not settled {into}: "
              f"for the lamp {part(got[way + ' for the lamp'], into)}, nobody settled {got[way + ' that nobody settled']}, for others {got[way + ' for others']}")


def verdict(got):
    unsaid = got["held"] - got["today"]
    held = {}
    for way in WAYS[1:]:
        into = got[way + " into a line"]
        gains, harms = 2 * got[way] >= unsaid > 0, 20 * got[way + " for the lamp"] <= into
        held[way] = gains and harms
        print(f"{way}: half of the unsaid: {'held' if gains else 'MISSED'} · at most 1 in 20 into a line for the lamp: {'held' if harms else 'MISSED'}")
    return held


def test():
    def turn(at, line, state="speaking", words=None):
        return at, "hearing/turn", {"line": line, "state": state, **({"words": words} if words is not None else {})}

    def talk(start, end, line, to_lamp, others=None, call=None, settled=900):
        rows = [turn(at, line, words=True) for at in range(start, end, 100)] + [turn(end, line, "ended", True)]
        rows += [(others, "call/pause", {"line": line, "to_others": True})] if others else []
        rows += [(call, "call/verdict", {"line": line, "called": {"open": True}, "settled": False})] if call else []
        return rows + [(end + settled, "call/verdict", {"line": line, "called": {"open": to_lamp}, "settled": True})]

    # Eight seconds to somebody else, known as that after five: from 5 s on the fact lets it in, and with no call it's let in at once.
    got = count(talk(10_000, 18_000, "a", False, others=15_000))
    assert (got["held"], got["today"]) == (9, 3), got           # 10 to 18 s; from 16 s on the end is near
    assert got["the fact"] == 4 and got["no call"] == 6, got    # from 12 s; from 10 s
    assert got["the fact for the lamp"] == 0 and got["no call for others"] == 9, got
    # Said to the lamp with no name: only the last way begins into it.
    got = count(talk(10_000, 18_000, "a", True))
    assert got["the fact"] == 0 and got["no call for the lamp"] == 9, got
    # Somebody called in it: from there on nothing begins.
    got = count(talk(10_000, 18_000, "a", True, call=10_000))
    assert got["no call"] == 0 and got["the fact"] == 0, got
    # Told as open once more behind its end, as the record has it at times: its answer ends that on the lamp, and here it holds nobody.
    late = [(20_000, "call/verdict", {"line": "a", "called": {"open": True}, "kind": "start"}), (60_000, "call/pause", {"line": "b"})]
    assert count(talk(10_000, 18_000, "a", True) + late)["held"] == 9
    # A noise and a radio hold nobody today either.
    assert not count([turn(at, "a", words=False) for at in range(10_000, 14_000, 100)])["held"]
    assert not count([turn(at, "a", "goes_on") for at in range(10_000, 14_000, 100)])["held"]
    # Told no more, it's over.
    assert count([turn(at, "a") for at in range(10_000, 12_000, 100)] + [turn(30_000, "b")])["held"] <= 4
    print("test: green")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--from", dest="since"), parser.add_argument("--to", dest="until"), parser.add_argument("runs", nargs="+")
    asked = parser.parse_args()
    all_ = collections.Counter()
    for run in asked.runs:
        clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
        told = [one for one in V.rows(run) if (not asked.since or clock(one[0]) >= asked.since) and (not asked.until or clock(one[0]) < asked.until)]
        topics = collections.Counter(topic for _, topic, _ in told)
        name = os.path.basename(run.rstrip("/"))
        if missing := [topic for topic in V.TOPICS if not topics[topic]]:
            print(f"{name}: NOT COUNTED, it has no {', '.join(missing)}")
            continue
        got = count(told)
        shown(name, got)
        all_ += got
    if all_:
        shown("all", all_)
        verdict(all_)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
