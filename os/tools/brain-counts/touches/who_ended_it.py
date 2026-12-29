#!/usr/bin/env python3
"""Row `pai-gate`: nothing but a person ends a mute or a sleep. Each time the ears of a muted or sleeping lamp opened, who had asked for it?

    python3 -B -I who_ended_it.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I who_ended_it.py --test

FILE as for `nobody.py`. No model is asked, nothing is started or written. It prints counts, lengths, times of day and our own codes: no word.

`gate/senses` says every half second whether the ears are open, and why not. An end is where they are open on a lamp that was shut, and it isn't
only listening for its name or behind a hand (`like_its_name`, `touched`: it sleeps on). Behind each end stands one of these:

- **asked:** a `gate/mute` that the gate kept in the second before, by the program that asked: a button, the head, the app, a computer.
- **its name:** its ears were open for its name, or behind a hand, right before it, and a line settled as said to it (`call/verdict`). Whether that line was
  really for it is another count's; here it's that the gate had a reason it may have.
- **the slide:** it was shut by the slide, or as nobody had read it, and that is over. A person's mute under it would have kept it shut.
- **a gate begun anew:** `gate/senses` was silent for longer than it lasts. A mute has to live through that, so it's counted by itself.
- **nobody:** none of these.

**Bar, set before any run (29 Dec 2026):** none by nobody, and none by a gate begun anew."""
import argparse, collections, json, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

SENSES, ASKED, VERDICT = "gate/senses", "gate/mute/done", "call/verdict"
nobody.WANTED += (SENSES, ASKED, VERDICT)
LISTENS = ("like_its_name", "touched")
SLIDE = ("slide", "slide_fault", "slide_unsaid", "slide_elsewhere", "controls_gone", "unknown")
LASTS_S, NEAR_S = 1.5, 1.0


class Night:
    def __init__(self):
        self.shut, self.at, self.first = None, None, None
        self.why, self.asked, self.called, self.listened = None, None, None, None
        self.seconds, self.ends, self.topics = collections.Counter(), [], collections.Counter()
        self.pricks = collections.Counter()

    def take(self, at, topic, body):
        self.first = at if self.first is None else self.first
        self.topics[topic] += 1
        if topic == ASKED:
            if body.get("status") == "ok":
                self.asked = (at, str(body.get("unit", "?")).replace(".service", ""))
        elif topic == VERDICT:
            if body.get("settled") and (body.get("called") or {}).get("open"):
                self.called = at
        elif topic == SENSES:
            why, silent = body.get("why"), self.at is not None and at - self.at > LASTS_S
            shut = why in LISTENS or not body["open"]
            if self.at is not None and not silent:
                self.seconds[self.why if self.shut else "awake"] += at - self.at
            if why in LISTENS and self.why != why:
                self.pricks[why] += 1
            if self.shut and not shut:
                self.ends.append((at, self.why, self.who(at, silent)))
            if shut and why in LISTENS:
                self.listened = at
            self.shut, self.why, self.at = shut, why, at

    def who(self, at, silent):
        near = lambda then: then is not None and at - then <= NEAR_S  # noqa: E731
        if silent:
            return "a gate begun anew"
        if near(self.asked and self.asked[0]):
            return f"asked by {self.asked[1]}"
        if near(self.listened) and near(self.called):
            return "its name, or a word behind a hand"
        return "the slide" if self.why in SLIDE else "nobody"


def read(files, first=None, last=None):
    night = Night()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None:
            night.take(at, topic, body)
    return night


def show(night):
    print(f"{nobody.clock(night.first)} to {nobody.clock(night.at)}; never said in it: {', '.join(t for t in (SENSES, ASKED, VERDICT) if not night.topics[t]) or 'none'}")
    for why, seconds in night.seconds.most_common():
        print(f"    {why}: {seconds / 60:.1f} min")
    print(f"ears opened a little and it slept on or not: {dict(night.pricks)}")
    by = collections.Counter(who for _, _, who in night.ends)
    print(f"a mute or a sleep ended {len(night.ends)} times: " + (", ".join(f"{who} {n}" for who, n in by.most_common()) or "never"))
    for at, why, who in night.ends:
        if who in ("nobody", "a gate begun anew"):
            print(f"    {nobody.clock(at)} {who}, it was {why}")
    bad = by["nobody"] + by["a gate begun anew"]
    if not night.topics[ASKED] and by["nobody"]:
        print(f"bar: can't be told, {ASKED} isn't in this record")
        return 0
    print(f"bar none by nobody or a gate begun anew: {'no case' if not night.ends else 'held' if not bad else f'MISSED, {bad}'}")
    return 0


def test():
    t0, rows = 1_798_474_000.0, []
    rows.append((t0 - 1, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []}))

    def senses(at, until, is_open, why=None):
        while at < until:
            rows.append((t0 + at, SENSES, {"open": is_open, **({"why": why} if why else {})}))
            at += 0.5

    sleeps = lambda at, until: senses(at, until, False, "put_to_sleep")  # noqa: E731
    sleeps(0, 10), rows.append((t0 + 9.9, ASKED, {"status": "ok", "unit": "pai-controls.service"})), senses(10, 20, True)
    sleeps(20, 30), senses(30, 33, True, "like_its_name"), sleeps(33, 40)  # Nobody spoke to it: it sleeps on.
    senses(40, 43, True, "like_its_name"), rows.append((t0 + 42.8, VERDICT, {"settled": True, "called": {"open": True}})), senses(43, 50, True)
    sleeps(50, 60), senses(60, 70, True)  # Nobody.
    senses(70, 80, False, "muted"), senses(90, 95, True)  # The gate was away for ten seconds.
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        night = read([folder])
    assert [who for _, _, who in night.ends] == ["asked by pai-controls", "its name, or a word behind a hand", "nobody", "a gate begun anew"], night.ends
    assert night.pricks == {"like_its_name": 2}, night.pricks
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
    night = read(args.files, args.first, args.last)
    if night.first is None or night.at is None:
        sys.exit("nothing of it in these files at that time")
    return show(night)


if __name__ == "__main__":
    sys.exit(main())
