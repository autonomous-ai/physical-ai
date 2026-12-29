#!/usr/bin/env python3
"""A lamp put to sleep, and a television or a caller: each time its ears opened, by how sure a sound, what was written of it, and by which door it woke.

    python3 -B -I who_woke_it.py FILE... [--piece] [--calls HH:MM:SS,HH:MM:SS,...] [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I who_woke_it.py --test

FILE as for `nobody.py`. `--calls` are the times at which somebody did call it: an end within 8 s behind one was meant. No model is asked, nothing
is started or written, and no word is printed: only whether "lamp" was among them.

The doors, by what was there before it woke:
  its name written    a reader wrote it. Whose fault: nobody's, or the reader's, or a television that says it
  its name in the piece  only with `--piece`, for builds from `c3f5b7c908` (29 Dec 2026) on: asleep the ear tells no word of a line at all unless its
                      name was read, in the line or in the piece up to it (contract 0.543). Words told without it had it in that piece
  the sound alone     it was sure (0.9), and no reader had a word of it: the gate's own, by its rule of 28 December
  words without it    words were there and none was its name, and it woke all the same: the judge's, or the gate's. Since 29 Dec the ear tells no such
                      word asleep; `hearing/turn` still says at its end that the line had some
  asked               a hand, the button, the app (`gate/mute/done`)
  a hand, then words  a touch had opened its ears, and somebody spoke
  nothing known       none of these: the gate's fault

**Bar, set before any run (29 Dec 2026):** nobody called: none by the sound alone, none by words without it, none by nothing known."""
import argparse, collections, json, os, re, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

NAME, TURN, LINE, VERDICT, SENSES, MUTES = "name/heard", "hearing/turn", "hearing/line", "call/verdict", "gate/senses", "gate/mute/done"
nobody.WANTED += (NAME, TURN, LINE, VERDICT, SENSES, MUTES)
LAMP, SURE, NEAR_S, MEANT_S = re.compile(r"\blamp\b", re.I), 0.9, 5.0, 8.0


class Sleep:
    def __init__(self, piece=False):
        self.piece = piece
        self.first = self.at = None
        self.topics, self.state, self.since = collections.Counter(), None, None
        self.sounds, self.words, self.whys, self.asked, self.opened, self.by_hand, self.out = [], [], [], None, None, False, []
        self.had_words = []
        self.asleep_s = 0.0

    def take(self, at, topic, body):
        self.first = at if self.first is None else self.first
        self.topics[topic] += 1
        if topic == NAME:
            self.sounds.append((at, body.get("score") or 0))
        elif topic == LINE and (body.get("words") or "").strip():
            self.words.append((at, bool(LAMP.search(body["words"])), body.get("again") == "better", body.get("line")))
            self.later()
        elif topic == TURN and body.get("words") and body.get("state") == "ended":  # Before its end a yes may still come to nothing.
            self.had_words.append(at)
        elif topic == VERDICT and body.get("settled") and (body.get("called") or {}).get("open"):  # One not settled is the sound's early sign.
            self.whys.append((at, body["called"].get("why") or "?"))
        elif topic == MUTES and body.get("status") == "ok":
            self.asked = at
        elif topic == SENSES:
            self.senses(at, body)
        self.at = at

    def senses(self, at, body):
        why = body.get("why")
        new = ("ears" if why in ("like_its_name", "touched") else "awake") if body["open"] else "asleep" if why == "put_to_sleep" else "shut"
        if self.state in ("asleep", "ears") and self.since:
            self.asleep_s += min(at - self.since, 1.5)
        if new == "ears" and self.state == "asleep":
            self.opened, self.by_hand = at, why == "touched"
        elif self.state in ("asleep", "ears") and new in ("asleep", "awake") and new != self.state:
            self.ends(at, new)
        self.state, self.since = new, at

    def ends(self, at, new):
        began = self.opened or at - NEAR_S
        best = max((score for when, score in self.sounds if began - NEAR_S <= when <= at), default=None)
        words = [one for one in self.words if began - 0.5 <= one[0] <= at + 0.3]
        lines = {one[3] for one in words}
        named, better = any(one[1] for one in words), any(one[1] and one[2] for one in words)
        words_at_all = words or any(began - 0.5 <= when <= at + 0.3 for when in self.had_words)
        whys = [why for when, why in self.whys if began - 0.5 <= when <= at + 0.3]
        if new == "asleep":
            door = "slept on"
        elif self.asked and at - self.asked < 1.0:
            door = "asked"
        elif self.by_hand and words_at_all:
            door = "a hand, then words"
        elif named:
            door = "its name written"
        elif words_at_all:
            door = "its name in the piece" if self.piece and words else "words without it"
        else:
            door = "the sound alone" if best is not None and best >= SURE else "nothing known"
        self.out.append({"at": at, "began": began, "best": best, "readings": len(words), "lines": lines, "named": named, "better": better, "why": whys[-1] if whys else "–", "door": door})
        self.opened, self.by_hand = None, False


    def later(self):
        """The reading that named it may be told only behind the waking: it is of the line that woke it all the same."""
        at, named, _, line = self.words[-1]
        if named and self.out and self.out[-1]["door"] in ("words without it", "its name in the piece") and line in self.out[-1]["lines"] and at - self.out[-1]["at"] <= NEAR_S:
            self.out[-1].update(door="its name written", named=True)


def read(files, first=None, last=None, piece=False):
    sleep = Sleep(piece)
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None and isinstance(body, dict):
            sleep.take(at, topic, body)
    return sleep


def show(sleep, calls):
    print(f"{nobody.clock(sleep.first)} to {nobody.clock(sleep.at)}, asleep {sleep.asleep_s / 60:.1f} min; never said in it: "
          f"{', '.join(t for t in (NAME, TURN, LINE, VERDICT, SENSES, MUTES) if not sleep.topics[t]) or 'none'}")
    print("| ears opened | open for | how sure | readings | \"lamp\" in one | in the better one | the call's why | door | meant |\n|---|---:|---:|---:|---|---|---|---|---|")
    yes, day = lambda is_so: "yes" if is_so else "no", lambda at: (at + 7 * 3600) % 86400  # noqa: E731
    doors = collections.Counter()
    for one in sleep.out:
        meant = any(0 <= day(one["began"]) - call + 2 <= MEANT_S + 2 for call in calls) if calls else None
        doors[one["door"], meant] += 1
        print(f"| {nobody.clock(one['began'])} | {one['at'] - one['began']:.1f} s | {'–' if one['best'] is None else format(one['best'], '.2f')} | {one['readings']} | {yes(one['named'])} | {yes(one['better'])} | "
              f"{one['why']} | {one['door']} | {'?' if meant is None else yes(meant)} |")
    print("\n" + ", ".join(f"{door}{'' if meant is None else ', meant' if meant else ', nobody called'}: {n}" for (door, meant), n in doors.most_common()))
    bad = sum(n for (door, meant), n in doors.items() if not meant and door in ("the sound alone", "words without it", "nothing known"))
    print(f"bar none of these where nobody called: {'held' if not bad else f'MISSED, {bad}'}")
    return 0


def test():
    t0, rows = 1_798_474_000.0, [(-1, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})]
    say = lambda at, topic, body: rows.append((at, topic, body))  # noqa: E731
    want = []
    for n, (score, words, wakes, asks, door) in enumerate([(0.95, "Hey Lamp.", True, False, "its name written"), (0.95, None, True, False, "the sound alone"), (0.95, "good evening", True, False, "words without it"),
                                                           (0.7, "good evening", False, False, "slept on"), (None, None, True, True, "asked"), (0.7, None, True, False, "nothing known"), (0.95, "", True, False, "words without it"), (0.7, "late", True, False, "its name written")]):
        at = n * 30
        want.append(door)
        for half in range(20):
            say(at + half / 2, SENSES, {"open": False, "why": "put_to_sleep"})
        if score:
            say(at + 10, NAME, {"score": score}), say(at + 10.1, SENSES, {"open": True, "why": "like_its_name"})
        if words == "":
            say(at + 11, TURN, {"line": "l", "state": "ended", "words": True})  # Read, and not told.
        if words:
            say(at + 11, LINE, {"line": "l", "words": words})
        if words == "late":
            say(at + 13, LINE, {"line": "l", "words": "Hey Lamp, late"})  # Told a second behind the waking.
        if door == "the sound alone":
            say(at + 11, TURN, {"line": "l", "state": "speaking", "words": True})  # Heard as it was said, and lost at its end.
        if asks:
            say(at + 11.9, MUTES, {"status": "ok"})
        say(at + 12, SENSES, {"open": True} if wakes else {"open": False, "why": "put_to_sleep"})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round((t0 + at) * 1000), "b": body}), file=out)
        sleep = read([folder])
    assert [one["door"] for one in sleep.out] == want, [one["door"] for one in sleep.out]
    with tempfile.TemporaryDirectory() as folder:  # A list's record: other lines, and nobody kept the pads.
        name = os.path.join(folder, "asleep24.jsonl")
        with open(name, "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                if topic != nobody.STATE:
                    print(round((t0 + at) * 1000), json.dumps({"topic": topic, "at_us": 5}) + json.dumps(body), file=out)
        again = read([name])
    assert [one["door"] for one in again.out] == want, [one["door"] for one in again.out]
    # The same on a build that tells words asleep only with its name: told without it, they had it in the piece. Words it kept to itself did not.
    for piece, told in ((False, "words without it"), (True, "its name in the piece")):
        one = Sleep(piece)
        for at, topic, body in ((0, SENSES, {"open": False, "why": "put_to_sleep"}), (1, NAME, {"score": 0.8}), (1.1, SENSES, {"open": True, "why": "like_its_name"}), (2, LINE, {"line": "l", "words": "What time is it?"}),
                                (2.5, SENSES, {"open": True})):
            one.take(at, topic, body)
        assert one.out[0]["door"] == told, one.out
    print("ok")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--calls", default="")
    args.add_argument("--piece", action="store_true", help="a build from c3f5b7c908 on: words told asleep had its name in the piece up to it")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    sleep = read(args.files, args.first, args.last, args.piece)
    if sleep.first is None:
        sys.exit("nothing of it in these files at that time")
    return show(sleep, [nobody.seconds(call) for call in args.calls.split(",") if call])


if __name__ == "__main__":
    sys.exit(main())
