#!/usr/bin/env python3
"""A hand on its head ends what the lamp was told to do (`touch/a-hand-ends-what-it-was-asked-for`). What does that take, and what does it give?

    python3 -B -I behind_words.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I behind_words.py --test

FILE as for `nobody.py`. No model is asked, nothing is started or written. It prints counts, lengths and times of day: no word, no name, no id.

An act it was *told* to do is one that the talk, an app, a skill, a computer or an agent began (`act/now`, the head's turn), as `pai-gate`
reads it there. While it speaks, a hand stops it today already. In the quiet such an act is one of two things:

- **A tail:** it goes on behind the lamp's last word, no more than 2 s behind it. A nod to "good night", say. Who pats it then meant the lamp,
  and by the mend stops the nod: that is what it takes.
- **In the middle of it:** any later. A dance. A hand there is what the mend is for: that is what it gives.

Every hand on the pads is laid to one of these, to its words, or to the quiet. Since hands are few, it also says how long the lamp is in each:
by that one can reckon where a hand would fall that came at any time.

**Bar, set before any run (29 Dec 2026):** at least as many hands, or with fewer than 20 hands at least as many seconds, in the middle as in tails."""
import argparse, collections, json, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402
import hands  # noqa: E402

ACT, BEHIND_S, LASTS_S, FEW = "act/now", 2.0, 3.0, 20
nobody.WANTED += (ACT,)
TOLD = ("talk", "app", "computer", "skill", "agent")
# The body's own moves, stands and looks are no acts (`BodyMoveRequest::is_own`): they bear these names there.
OWN = ("stand", "fold", "shift", "look_left", "look_right", "look_up", "look_down", "look_at_face", "aim_desk", "aim_user", "aim_wall",
       "aim_left", "aim_right", "aim_up", "aim_down", "turn away", "glance", "look")


def told(body):
    now = (body.get("head") or {}).get("now") or {}
    what = now.get("what")
    return bool(what) and now.get("from") in TOLD and what not in OWN


class Day:
    def __init__(self):
        self.at = self.speaks = self.told_at = None
        self.told, self.ended, self.first = False, None, None
        self.seconds, self.tails, self.tail, self.answers = collections.Counter(), [], 0.0, 0
        self.fell = collections.Counter()
        self.hands, self.times = hands.Hands(), []

    def where(self, at):
        if self.speaks is None:
            return "not known"
        if self.speaks:
            return "over its words"
        if not self.told or at - self.told_at > LASTS_S:
            return "in the quiet"
        return "a tail" if self.ended is not None and at - self.ended <= BEHIND_S else "in the middle"

    def passes(self, until):
        """The time up to `until` goes to where the lamp was in it."""
        while self.at is not None and self.at < until:
            place = self.where(self.at + 1e-6)
            edges = [until] + ([self.ended + BEHIND_S] if place == "a tail" else []) + ([self.told_at + LASTS_S + 1e-3] if place in ("a tail", "in the middle") else [])
            to = min(edge for edge in edges if edge > self.at)
            self.seconds[place] += to - self.at
            if place == "a tail":
                self.tail += to - self.at
            self.at = to
        self.at = until

    def take(self, at, topic, body):
        self.first = at if self.first is None else self.first
        self.passes(at)
        if topic == hands.VOICE:
            speaks = body["state"] == "speaking" or bool(body.get("holds"))
            if self.speaks and not speaks:
                self.ended, self.answers, self.tail = at, self.answers + 1, 0.0
            elif speaks and not self.speaks and self.tail:
                self.tails.append(self.tail)
                self.tail = 0.0
            self.speaks = speaks
        elif topic == ACT:
            self.told, self.told_at = told(body), at
        elif topic == nobody.TOUCH and body["source"] == "head" and body["gesture"] == "touch":
            place = self.where(at)
            self.fell[place] += 1
            self.times.append((at, place))

    def over(self):
        if self.tail:
            self.tails.append(self.tail)


def read(files, first=None, last=None):
    day, topics = Day(), collections.Counter()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None:
            topics[topic] += 1
            day.take(at, topic, body)
    day.over()
    day.topics = topics
    return day


def show(day):
    whole = day.at - day.first
    print(f"{nobody.clock(day.first)} to {nobody.clock(day.at)}, {whole / 60:.1f} min; never said in it: "
          f"{', '.join(t for t in (nobody.STATE, nobody.TOUCH, hands.VOICE, ACT) if not day.topics[t]) or 'none'}")
    print(f"it stopped speaking {day.answers} times; behind {len(day.tails)} of these an act it was told to do went on: {hands.spread([1e6 * t for t in day.tails])}")
    for place in ("over its words", "a tail", "in the middle", "in the quiet", "not known"):
        print(f"    {place}: {day.seconds[place]:.0f} s, {100 * day.seconds[place] / whole:.2f} of 100; hands on its head {day.fell[place]}")
    for at, place in day.times:
        print(f"    {nobody.clock(at)} {place}")
    takes, gives, by = day.fell["a tail"], day.fell["in the middle"], "hands"
    if sum(day.fell.values()) < FEW:
        takes, gives, by = day.seconds["a tail"], day.seconds["in the middle"], "seconds, as there are fewer than 20 hands"
    print(f"gives {gives:.0f}, takes {takes:.0f}, by {by}; bar gives at least as much: {'held' if gives >= takes and gives else 'MISSED' if takes else 'nothing of either'}")
    return 0


def test():
    """Words of 3 s with an act that goes on 1.5 s behind them; a dance of 10 s of which 2 s are a tail; an act of its own; and hands in each."""
    t0, rows = 1_798_474_000.0, []

    def say(at, topic, body):
        rows.append((t0 + at, topic, body))

    def act(at, until, sender, what="nod"):
        for n in range(int(until - at) + 1):
            say(at + n, ACT, {"head": {"now": {"from": sender, "kind": "act", "what": what}, "waiting": []}})
        say(until, ACT, {"head": {"now": None, "waiting": []}})

    def hand(at, contact):
        say(at, nobody.TOUCH, {"source": "head", "gesture": "touch", "contact_id": contact})

    say(0, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})
    voice = lambda at, state: say(at, hands.VOICE, {"state": state})  # noqa: E731
    voice(0, "resting"), voice(10, "speaking"), voice(13, "resting"), act(12.5, 14.5, "talk")
    voice(30, "speaking"), voice(32, "resting"), act(31, 42, "talk", "dance_529"), act(50, 55, "thought", "dance_529"), act(60, 63, "attention", "look")
    for contact, at in enumerate((11, 14, 33, 38, 52, 61, 70)):
        hand(at, contact)
    say(80, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        day = read([folder])
    assert dict(day.fell) == {"over its words": 1, "a tail": 2, "in the middle": 1, "in the quiet": 3}, day.fell
    assert [round(t, 1) for t in day.tails] == [1.5, 2.0], day.tails
    got = {k: round(v, 1) for k, v in day.seconds.items()}
    assert got == {"in the quiet": 63.5, "over its words": 5.0, "a tail": 3.5, "in the middle": 8.0}, got
    print("ok")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    day = read(args.files, args.first, args.last)
    if day.first is None:
        sys.exit("nothing of it in these files at that time")
    return show(day)


if __name__ == "__main__":
    sys.exit(main())
