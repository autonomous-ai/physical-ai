#!/usr/bin/env python3
"""Hands on the lamp: was each one told, once, in order and at once, and did the stop it asks for follow?

    python3 -B -I hands.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--times]
    python3 -B -I hands.py FILE... --sheet A=HH:MM:SS,B=HH:MM:SS,...,end=HH:MM:SS
    python3 -B -I hands.py --test

FILE as for `nobody.py`, whose reader this uses: `bus.jsonl`, its folder, or one of `pai-bus record`; several are one stretch, as is a folder
with one file for each topic.
No model is asked, nothing is started or written. It prints counts, times of day and lengths: no word, no name, no id.

- **A contact** is what the pads or a button saw from its beginning to its end: `controls/touch_state` names it ten times a second, and
  `controls/touch` tells of it. Both carry its number, so what was seen and never told is found, and what was told twice.
- **How late** is by the clock of `pai-controls`: from the contact's beginning to the moment the first word of it was said. A button is told
  of as it is let go, so there it counts from then.
- **The stop** comes from `pai-gate` as `act/request`, and only for a hand over the lamp's words: `voice/state` was `speaking`, or held the
  rest, as the hand was told of. A head's stop carries that hand's beginning; a button's comes with `controls/state` and is found by its time.
  A hand in the tenth of a second in which the lamp began or ended its words may go either way, and is not judged. Nor is any without
  `voice/state` in the record.
- **Lost on the way:** the words on `controls/touch` are numbered. A number missing between two others was said and isn't in the record.
- What a hand *was* nobody knows from here: what it was taken for is printed and not judged. **With `--sheet` it is known,** from the sheet a person at
  the lamp went by, with the time each line of it began: A a tap on the head, B a pat, C a slow stroke, D a hand for four seconds and then one for two (a tap wakes no sleeping lamp),
  E the button for three seconds and then short, F a hand over its words, G the button over its words. In D and E which of the two it was goes by
  how long it lay there. A hand of F or G with no words under it (the story was over) is set aside and said.

**Bars, set before any run (29 Dec 2026):** 9 of 10 contacts right: told, once, within 200 ms, its stop asked within 200 ms. Not told, or told
twice: no more than 1 in 100. Fewer than 20 contacts are too few for a verdict."""
import argparse, collections, datetime, json, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

LATE_US, FEW, EDGE_S = 200_000, 20, 0.1
VOICE = "voice/state"
nobody.WANTED += (VOICE,)
MOST = nobody.MOST
SHEET = {"A": ("a tap", "head"), "B": ("a pat", "head"), "C": ("a slow stroke", "head"), "D": ("a hand that stays, and a shorter one", "head"),
         "E": ("the button, long and short", "primary"), "F": ("a hand over its words", "head"), "G": ("the button over its words", "primary")}


class Contact:
    def __init__(self, at, source):
        self.at, self.source, self.began, self.firsts, self.told_us, self.late_us, self.stops = at, source, None, 0, None, 0, []
        self.taken, self.long_us, self.told_at, self.over_words = "", 0, None, None


class Hands:
    def __init__(self):
        self.contacts, self.sequences, self.asks, self.topics = {}, collections.defaultdict(list), [], collections.Counter()
        self.first = self.last = None
        self.voice = []

    def of(self, at, body, source, contact):
        return self.contacts.setdefault((body["session_id"], source, contact), Contact(at, source))

    def take(self, at, topic, body):
        self.topics[topic] += 1
        self.first, self.last = at if self.first is None else self.first, at
        if topic == nobody.STATE:
            for one in body["sources"]:
                if one.get("active_mask") and one.get("contact_id") is not None:
                    hand = self.of(at, body, one["source"], one["contact_id"])
                    hand.began = hand.began or one.get("began_us")
        elif topic == nobody.TOUCH:
            hand = self.of(at, body, body["source"], body["contact_id"])
            self.sequences[body["session_id"]].append(body["stamp"]["sequence"])
            hand.began = body["began_us"]
            button = body["source"] == "primary"
            hand.firsts += body["gesture"] == ("tap" if button else "touch")
            if hand.told_us is None:
                hand.told_us, hand.told_at = body["stamp"]["at_us"], at
                hand.late_us = hand.told_us - ((body.get("released_us") if button else None) or body["began_us"])
            hand.taken = "pet" if hand.taken == "pet" else max(hand.taken or "touch", body["gesture"], key=lambda g: MOST.index(g) if g in MOST else len(MOST))
            hand.long_us = max(hand.long_us, (body.get("released_us") or body["observed_us"]) - body["began_us"])
        elif topic == nobody.PET:
            self.of(at, body, "head", body["contact_id"]).taken = "pet"
        elif topic == nobody.ASK and (body["action"]["kind"], body["action"].get("what")) == ("stop", "touch"):
            self.asks.append((body.get("said_us"), body["at_us"]))
        elif topic == VOICE:
            speaks = body["state"] == "speaking" or bool(body.get("holds"))
            if not self.voice or self.voice[-1][1] != speaks:
                self.voice.append((at, speaks))

    def speaks(self, at, stopped):
        """Whether the lamp was in its words at `at`; None: not known, or it was just beginning or ending them, and no stop of this hand's ended them."""
        before = [row for row in self.voice if row[0] <= at]
        if not before or len(before) > 1 and at - before[-1][0] < EDGE_S:
            return None
        ends = before[-1][1] and any(0 < changed - at < EDGE_S for changed, _ in self.voice)
        return None if ends and not stopped else before[-1][1]

    def judged(self):
        """Each contact with what is wrong with it."""
        by_begin = {hand.began: hand for hand in self.contacts.values() if hand.began}
        buttons = [hand for hand in self.contacts.values() if hand.source == "primary" and hand.told_us]
        self.strays = []
        for hand in self.contacts.values():
            hand.stops = []
        for said, at in self.asks:
            near = [hand for hand in buttons if abs(at - hand.told_us) <= 1_000_000]
            hand = by_begin.get(said) or min(near, key=lambda h: abs(at - h.told_us), default=None)
            if hand:
                hand.stops.append(at - (hand.told_us - hand.late_us if hand.told_us else hand.began))
            else:
                self.strays.append(at)
        for hand in sorted(self.contacts.values(), key=lambda h: h.at):
            wrong = []
            if hand.told_us is None:
                wrong.append("not told")
            elif hand.firsts > 1:
                wrong.append("told twice")
            elif hand.late_us > LATE_US:
                wrong.append("told late")
            hand.over_words = None if hand.told_at is None else self.speaks(hand.told_at, bool(hand.stops))
            if hand.over_words and not hand.stops:
                wrong.append("no stop asked")
            if hand.stops and min(hand.stops) > LATE_US:
                wrong.append("stop asked late")
            if len(hand.stops) > 1:
                wrong.append("stopped twice")
            yield hand, wrong

    def lost(self):
        """Numbers missing between two that are there, and words out of their order."""
        gaps = sum(max(row) - min(row) + 1 - len(set(row)) for row in self.sequences.values())
        return gaps, sum(b <= a for row in self.sequences.values() for a, b in zip(row, row[1:]))


def read(files, first=None, last=None):
    hands = Hands()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None:
            hands.take(at, topic, body)
    return hands


def spread(times):
    if not times:
        return "none"
    times = sorted(times)
    at = lambda share: times[min(len(times) - 1, int(share * len(times)))] / 1e3  # noqa: E731
    return f"middle {at(.5):.0f} ms, nine in ten {at(.9):.0f} ms, longest {times[-1] / 1e3:.0f} ms"


def meant(line, hand):
    """What the sheet says this hand was; None: anything, as only the stop is asked."""
    long = hand.long_us >= {"D": 3_000_000, "E": 2_000_000}.get(line, float("inf"))
    return {"A": "tap", "B": "pet", "C": "stroke", "D": "hold" if long else "stroke", "E": "hold" if long else "tap"}.get(line)


def by_sheet(hands, begins):
    """For each line of the sheet: its hands with what was wrong, and how many had no words under them. `begins`: [(line, second of the day)]."""
    out = {}
    for (line, since), (_, until) in zip(begins, begins[1:]):
        rows, aside = [], 0
        for hand, wrong in hands.judged():
            if not since <= (hand.at + 7 * 3600) % 86400 < until:
                continue
            if line in "FG" and not hand.over_words:
                aside += 1
                continue
            want = meant(line, hand)
            more = ["the other source"] if hand.source != SHEET[line][1] else [f"taken for {hand.taken or 'nothing'}, not {want}"] if want and hand.taken != want else []
            rows.append((hand, wrong + more))
        out[line] = rows, aside
    return out


def show_sheet(hands, text):
    begins = [(name.strip(), nobody.seconds(at)) for name, at in (one.split("=") for one in text.split(","))]
    if begins[-1][0] != "end" or [at for _, at in begins] != sorted(at for _, at in begins) or any(name not in SHEET for name, _ in begins[:-1]):
        sys.exit("--sheet: lines A to G in the order they were done, and last end=HH:MM:SS")
    print("| | what the hand did | right | wrong | told after, ms, middle and most |\n|---|---|---:|---|---|")
    for line, (rows, aside) in by_sheet(hands, begins).items():
        wrong = collections.Counter(w for _, all_wrong in rows for w in all_wrong)
        late = sorted(hand.late_us / 1e3 for hand, _ in rows if hand.told_us is not None)
        print(f"| {line} | {SHEET[line][0]} | {sum(not w for _, w in rows)} of {len(rows)}{f', {aside} set aside' if aside else ''} | "
              f"{', '.join(f'{k} {v}' for k, v in wrong.most_common()) or 'none'} | {f'{late[len(late) // 2]:.0f}, {late[-1]:.0f}' if late else '–'} |")
    return 0


def show(hands, times):
    rows = list(hands.judged())
    n, right = len(rows), sum(not wrong for _, wrong in rows)
    print(f"{nobody.clock(hands.first)} to {nobody.clock(hands.last)}, {(hands.last - hands.first) / 60:.1f} min")
    print(f"never said in it: {', '.join(t for t in (nobody.STATE, nobody.TOUCH, nobody.ASK, VOICE) if not hands.topics[t]) or 'none'}")
    print(f"contacts: {n} ({', '.join(f'{k} {v}' for k, v in collections.Counter(h.source for h, _ in rows).items()) or 'none'})")
    print(f"taken for: {', '.join(f'{k} {v}' for k, v in collections.Counter(h.taken or 'nothing' for h, _ in rows).most_common()) or 'none'}")
    print("wrong:", ", ".join(f"{k} {v}" for k, v in collections.Counter(w for _, wrong in rows for w in wrong).most_common()) or "none")
    print("told after:", spread([h.late_us for h, _ in rows if h.told_us is not None]))
    over = [h for h, _ in rows if h.over_words]
    print(f"over its words: {len(over)}, of these a stop asked {sum(bool(h.stops) for h in over)}; "
          f"not known: {sum(h.over_words is None for h, _ in rows)}; in the quiet: {sum(h.over_words is False for h, _ in rows)}")
    print("stop asked after:", spread([min(h.stops) for h, _ in rows if h.stops]))
    print(f"stops by a touch with no hand to them: {len(hands.strays)}")
    gaps, back = hands.lost()
    print(f"words said and not in the record: {gaps}; out of their order: {back}")
    for hand, wrong in rows:
        if wrong or times:
            print(f"    {nobody.clock(hand.at)} {hand.source}: {hand.taken or 'nothing'}, {hand.long_us / 1e3:.0f} ms{' | ' if wrong else ''}{', '.join(wrong)}")
    bad = sum(bool({"not told", "told twice"} & set(wrong)) for _, wrong in rows)
    if n < FEW:
        print(f"{n} contacts: too few for a verdict, {FEW} are needed")
    else:
        print(f"right, bar 9 of 10: {'held' if right >= .9 * n else 'MISSED'}; not told or told twice, bar 1 in 100: {'held' if bad <= n / 100 else 'MISSED'}")
    print(f"ROW | hands told, once, at once, with their stop | {right} of {n} | virtual 0, lamp {n}")
    return 0


def test():
    """Made hands, one for each thing that can go wrong, beside two right ones."""
    rows, sequence = [], iter(range(1, 99))
    t0 = 1_798_474_000
    rows.append((t0, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []}))

    def voice(at, state, **more):
        rows.append((t0 + at, VOICE, {"state": state, **more}))

    voice(1, "speaking")

    def hand(n, told=(20_000,), stop=25_000, seen=True, long_us=250_000):
        began = n * 10_000_000
        at = t0 + n * 10
        if seen:
            rows.append((at + .05, nobody.STATE, {"session_id": "s", "enabled": True, "sources": [
                {"source": "head", "ready": True, "active_mask": 1, "contact_id": n, "began_us": began}]}))
        for late in told:
            rows.append((at + late / 1e6, nobody.TOUCH, {
                "stamp": {"at_us": began + late, "sequence": next(sequence)}, "session_id": "s", "source": "head", "contact_id": n, "gesture": "touch",
                "when_speaking": "stop", "began_us": began, "observed_us": began + late, "released_us": None}))
        if told:
            rows.append((at + .4, nobody.TOUCH, {
                "stamp": {"at_us": began + 400_000, "sequence": next(sequence)}, "session_id": "s", "source": "head", "contact_id": n, "gesture": "tap",
                "when_speaking": "attend", "began_us": began, "observed_us": began + 400_000, "released_us": began + long_us}))
        if stop:
            rows.append((at + stop / 1e6, nobody.ASK, {"at_us": began + stop, "said_us": began, "action": {"kind": "stop", "what": "touch"}}))

    hand(1)
    hand(2, seen=False)
    hand(3, told=())
    hand(4, told=(20_000, 60_000))
    hand(5, told=(300_000,), stop=None)
    hand(6, stop=300_000)
    next(sequence)
    hand(7, stop=None)
    voice(75, "resting")
    hand(8, stop=None)
    voice(89.95, "speaking")
    hand(9, stop=None)
    voice(95, "listening", holds=True)
    hand(10)
    voice(100.05, "resting")
    voice(101, "speaking")
    # The button: told as it is let go, its stop with the time it was asked.
    for n, late in (11, 30_000), (12, None):
        began = n * 10_000_000
        body = {"stamp": {"at_us": began + 210_000, "sequence": next(sequence)}, "session_id": "s", "source": "primary", "contact_id": n, "gesture": "tap",
                "when_speaking": "stop", "began_us": began, "observed_us": began + 205_000, "released_us": began + 200_000}
        rows.append((t0 + n * 10 + .21, nobody.TOUCH, body))
        if late:
            stop = {"at_us": began + 200_000 + late, "said_us": began + 200_000 + late, "action": {"kind": "stop", "what": "touch"}}
            rows.append((t0 + n * 10 + .23, nobody.ASK, stop))
    rows.append((t0 + 90, nobody.ASK, {"at_us": 95_000_000, "said_us": 94_900_000, "action": {"kind": "stop", "what": "touch"}}))
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        # The same with one file for each topic, in a folder and one by one.
        apart = os.path.join(folder, "apart")
        os.mkdir(apart)
        for topic in {row[1] for row in rows}:
            with open(os.path.join(apart, topic.replace("/", "-") + ".jsonl"), "w") as out:
                for at, _, body in sorted((r for r in rows if r[1] == topic), key=lambda r: r[0]):
                    print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        judged = lambda files: [(h.began, w) for h, w in read(files).judged()]  # noqa: E731
        whole = judged([name])
        assert len(whole) == 12 and whole == judged([apart]) == judged([os.path.join(apart, one) for one in sorted(os.listdir(apart))])
        hands = read([name])
        got = {round(h.began / 1e7): wrong for h, wrong in hands.judged()}
    want = {1: [], 2: [], 3: ["not told"], 4: ["told twice"], 5: ["told late", "no stop asked"], 6: ["stop asked late"], 7: ["no stop asked"],
            8: [], 9: [], 10: [], 11: [], 12: ["no stop asked"]}
    assert got == want, got
    assert hands.lost() == (1, 0) and len(hands.strays) == 1
    assert {h.long_us for h, w in hands.judged() if not w} == {250_000, 200_000}
    test_sheet()
    print("ok")
    return 0


def test_sheet():
    """One right and one wrong hand on every line of the sheet."""
    day = 1_798_474_000 - (1_798_474_000 + 7 * 3600) % 86400
    hands, n, sequence = Hands(), 0, iter(range(1, 99))

    def hand(at, source, gesture, long_s, stop=False, pet=False):
        nonlocal n
        n, began = n + 1, at * 1_000_000
        told = began + round(long_s * 1e6 if source == "primary" else 20_000)
        body = {"session_id": "s", "source": source, "contact_id": n, "began_us": began}
        if source == "head":
            hands.take(day + at, nobody.TOUCH, {**body, "stamp": {"at_us": told, "sequence": next(sequence)}, "gesture": "touch", "observed_us": told, "released_us": None})
        if pet:
            hands.take(day + at + .5, nobody.PET, {"session_id": "s", "contact_id": n})
        hands.take(day + at + .6, nobody.TOUCH, {**body, "stamp": {"at_us": began + round(long_s * 1e6), "sequence": next(sequence)}, "gesture": gesture,
                                                "observed_us": began + round(long_s * 1e6), "released_us": began + round(long_s * 1e6)})
        if stop:
            hands.take(day + at + .7, nobody.ASK, {"at_us": told + 9_000, "said_us": began, "action": {"kind": "stop", "what": "touch"}})

    hands.take(day, VOICE, {"state": "resting"})
    for at, *rest in ((110, "head", "tap", .3), (120, "head", "stroke", 1.5), (210, "head", "stroke", 1.6, False, True), (220, "head", "tap", .4), (310, "head", "stroke", 2.0),
                      (320, "head", "tap", .8), (410, "head", "hold", 4.0), (420, "head", "stroke", 2.0), (430, "head", "tap", .3), (510, "primary", "hold", 3.0), (520, "primary", "tap", .2),
                      (530, "head", "tap", .2)):
        hand(at, *rest)
    hands.take(day + 600, VOICE, {"state": "speaking"})
    hand(610, "head", "hold", 3.0, True), hand(620, "head", "stroke", 3.0), hand(710, "primary", "tap", .2, True), hand(720, "primary", "tap", .2)
    hands.take(day + 730, VOICE, {"state": "resting"})
    hand(740, "primary", "tap", .2)
    begins = [(line, (k + 1) * 100) for k, line in enumerate("ABCDEFG")] + [("end", 800)]
    got = {line: (sum(not w for _, w in rows), len(rows), aside) for line, (rows, aside) in by_sheet(hands, begins).items()}
    assert got == {"A": (1, 2, 0), "B": (1, 2, 0), "C": (1, 2, 0), "D": (2, 3, 0), "E": (2, 3, 0), "F": (1, 2, 0), "G": (1, 2, 1)}, got


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--times", action="store_true", help="each contact with its time, not only the wrong ones")
    args.add_argument("--sheet", help="A=HH:MM:SS,...,end=HH:MM:SS: judge by what the person at the lamp was asked to do")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    hands = read(args.files, args.first, args.last)
    if hands.first is None:
        sys.exit("nothing of it in these files at that time")
    return show_sheet(hands, args.sheet) if args.sheet else show(hands, args.times)


if __name__ == "__main__":
    sys.exit(main())
