#!/usr/bin/env python3
"""A sound may have been "stop", and `pai-gate` holds the arm still until that is known (`gate/hold`, why `maybe_stop`). How long, and what for?

    python3 -B -I how_long_maybe.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--all]
    python3 -B -I how_long_maybe.py --test

FILE as for `nobody.py`. No model is asked, nothing is started or written, and no word is printed.
A hold is one stretch of `maybe_stop`. For each: how long, whether a stop came of it, and what the lamp was at (`stop/heard`'s `over`: its words, a move).
Every sound that may be a stop is followed by itself: from `stop/heard` until `stop/settled` says that all up to it is known. So a long hold is one of these:

  one after another   each of its sounds was known within 2 s, and the next came before that: they hand the hold on
  in an open line     one sound alone took longer, and a line was open as it was heard: it's told by that line's words, at a pause or its end
  no line             one sound alone took longer, and no line was open: it was read by itself, and that took so long
  not known           `stop/settled` isn't in the record

**Bars, set before any run (30 Dec 2026):** nobody would notice half a second; a person sees a lamp stand still from 2 s on. Of the holds over a move, 9 of 10
are over within 2 s, and none lasts longer than 5. Missed by one cause in half of the long ones or more, and that cause is worth a piece."""
import argparse, collections, json, os, statistics, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

HOLD, HEARD, SETTLED, TURN = "gate/hold", "stop/heard", "stop/settled", "hearing/turn"
nobody.WANTED += (HOLD, HEARD, SETTLED, TURN)
LONG_S, NEVER_S = 2.0, 5.0


class Maybes:
    def __init__(self):
        self.holds, self.words, self.topics = [], [], collections.Counter()
        self.first = self.last = self.line = None
        self.held = False

    def take(self, at, topic, body):
        self.topics[topic] += 1
        self.first, self.last = at if self.first is None else self.first, at
        if topic == TURN:
            self.line = None if body.get("state") == "ended" else at
        elif topic == HEARD:
            over = body.get("over") or {}
            if any(over.get(k) for k in ("words", "move")):
                self.words.append({"at": at, "us": body["word_us"], "known": None, "line": self.line is not None and at - self.line < 0.5, "over": over, "score": body.get("score")})
        elif topic == SETTLED:
            for word in self.words[-40:]:
                if word["known"] is None and body["until_us"] >= word["us"]:
                    word["known"] = at
        elif topic == HOLD:
            maybe = body.get("why") == "maybe_stop"
            if maybe and not self.held:
                self.holds.append({"at": at, "to": None, "stop": False})
            elif not maybe and self.held:
                self.holds[-1].update(to=at, stop=body.get("why") == "stop")
            self.held = maybe

    def told(self):
        for hold in self.holds:
            if hold["to"] is None:
                continue
            mine = [w for w in self.words if hold["at"] - 0.5 <= w["at"] <= hold["to"] + 0.05]
            took = [(w["known"] - w["at"], w) for w in mine if w["known"] is not None]
            s = hold["to"] - hold["at"]
            longest, word = max(took, key=lambda one: one[0], default=(None, None))
            why = "short" if s <= LONG_S else "not known" if longest is None else "one after another" if longest <= LONG_S and len(mine) > 1 else "in an open line" if word["line"] else "no line"
            yield {**hold, "s": s, "words": len(mine), "longest": longest, "why": why, "move": any(w["over"].get("move") for w in mine), "speech": any(w["over"].get("words") for w in mine)}


def show(maybes, everything=False):
    told, hours = list(maybes.told()), (maybes.last - maybes.first) / 3600
    print(f"{nobody.clock(maybes.first)} to {nobody.clock(maybes.last)}, {hours:.1f} h; rows: " + ", ".join(f"{t} {maybes.topics[t]}" for t in (HOLD, HEARD, SETTLED, TURN)))
    if not maybes.topics[HOLD] or not maybes.topics[HEARD]:
        print("without gate/hold and stop/heard nothing below says anything")
    print("| it was at | holds | in the middle | nine in ten | the longest | over 2 s | a stop came of it |\n|---|---:|---:|---:|---:|---:|---:|")
    for name, some in (("a move, words or not", [h for h in told if h["move"]]), ("its words alone", [h for h in told if not h["move"]])):
        if some:
            by = sorted(h["s"] for h in some)
            print(f"| {name} | {len(some)} | {statistics.median(by):.2f} s | {by[int(0.9 * (len(by) - 1))]:.2f} s | {by[-1]:.1f} s | {sum(s > LONG_S for s in by)} | {sum(h['stop'] for h in some)} |")
    long = [h for h in told if h["s"] > LONG_S]
    print("\nwhy the long ones lasted: " + (", ".join(f"{why} {n}" for why, n in collections.Counter(h["why"] for h in long).most_common()) or "none") +
          "; over a move: " + (", ".join(f"{why} {n}" for why, n in collections.Counter(h["why"] for h in long if h["move"]).most_common()) or "none"))
    print("| long hold | lasted | sounds in it | the longest took | why | over a move | a stop |\n|---|---:|---:|---:|---|---|---|")
    for h in sorted(long, key=lambda h: -h["s"])[:None if everything else 30]:
        print(f"| {nobody.clock(h['at'])} | {h['s']:.1f} s | {h['words']} | {'–' if h['longest'] is None else format(h['longest'], '.1f') + ' s'} | {h['why']} | {'yes' if h['move'] else 'no'} | {'yes' if h['stop'] else 'no'} |")
    moves = [h["s"] for h in told if h["move"]]
    if len(moves) >= 10:
        held = sum(s <= LONG_S for s in moves) >= 0.9 * len(moves) and max(moves) <= NEVER_S
        print(f"\nbar over a move, 9 of 10 within 2 s and none over 5: {'held' if held else 'MISSED'}, {sum(s <= LONG_S for s in moves)} of {len(moves)}, the longest {max(moves):.1f} s")
    else:
        print(f"\n{len(moves)} over a move: too few for a verdict")
    return 0


def read(files, first=None, last=None):
    maybes = Maybes()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None and isinstance(body, dict):
            maybes.take(at, topic, body)
    return maybes


def test():
    base, rows = 1_798_474_000.0, []
    say = lambda s, topic, body: rows.append((base + s, topic, body))  # noqa: E731
    say(-1, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})

    def hold(since, to, words, stop=False, line=False, move=True):
        for s in range(int(since * 10), int(to * 10)):
            say(s / 10, HOLD, {"scopes": ["move"], "why": "maybe_stop"})
            if line:
                say(s / 10, TURN, {"state": "speaking"})
        say(to, HOLD, {"scopes": ["all"] if stop else [], "why": "stop" if stop else None})
        for at, known in words:
            say(at, HEARD, {"score": 0.8, "word_us": round(at * 1e6), "over": {"move": move, "words": not move}})
            say(known, SETTLED, {"until_us": round(at * 1e6)})
        say(to + 0.1, TURN, {"state": "ended"})
    hold(10, 11, [(10, 11)])
    hold(20, 26, [(20, 21.5), (21.4, 23), (22.8, 24.5), (24.4, 26)])
    hold(40, 53, [(40.01, 53)], line=True)
    hold(60, 64, [(60, 64)], stop=True)
    hold(70, 73, [(70, 73)], move=False)
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        maybes = read([folder])
    got = [(round(h["s"]), h["why"], h["stop"], h["move"], h["words"]) for h in maybes.told()]
    assert got == [(1, "short", False, True, 1), (6, "one after another", False, True, 4), (13, "in an open line", False, True, 1), (4, "no line", True, True, 1), (3, "no line", False, False, 1)], got
    show(maybes)
    print("ok")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--all", action="store_true", help="every long hold, not the thirty longest")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    maybes = read(args.files, args.first, args.last)
    if maybes.first is None:
        sys.exit("nothing of it in these files at that time")
    return show(maybes, args.all)


if __name__ == "__main__":
    sys.exit(main())
