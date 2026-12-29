#!/usr/bin/env python3
"""What stays is no news (`quiet-2/a-face-asks-once`, `Company` in `pai-thought`'s `weigh.rs`): how often would it still be asked, by the day's own `world/state`? No model, no word, no name.

    new_once.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...
    new_once.py --test

FILE: with `world/state`. The program asks once in a visit that somebody is turned to it, once that they are near, once that they sat back. That is worth as much as a visit is steady: a visit
begun anew is new again, and somebody without one goes by their track.

Set before the run, over the time with people before it: **at most 30 asks an hour from these** (they were 276 in 39 minutes, 425 an hour). More, and the visit isn't the measure it is meant to be; the
table says whether it is visits begun anew or people without one.
"""
import argparse, collections, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

WORLD, KINDS, KEPT = "world/state", ("turned to it", "near", "sat back"), 48
STEPS = 5_000       # ms: a gap between two messages longer than this isn't counted as time


class Company:
    """As the program's own."""

    def __init__(self):
        self.seen = collections.OrderedDict()

    def came(self, world):
        new = []
        for one in world.get("people") or []:
            own = (one.get("visit") or {}).get("id")
            visit = own or one.get("track") or ""
            if not visit:
                continue
            was = self.seen.pop(visit, [False] * 3)
            now = [one.get("facing") is True, one.get("near") is True, was[1] and one.get("near") is False]
            new += [(kind, "a visit" if own else "no visit, by the track") for kind, had, has in zip(KINDS, was, now) if has and not had]
            self.seen[visit] = [had or has for had, has in zip(was, now)]
        while len(self.seen) > KEPT:
            self.seen.popitem(last=False)
        return new


def count(rows):
    company, news, asks, there, last, visits, before = Company(), collections.Counter(), 0, 0, None, set(), {}
    changes = 0
    for at, body in rows:
        people = body.get("people") or []
        if people and last is not None and at - last <= STEPS:
            there += at - last
        last = at
        new = company.came(body)
        news.update(new)
        asks += bool(new)
        for one in people:
            if (one.get("visit") or {}).get("id"):
                visits.add(one["visit"]["id"])
            how = one.get("facing"), one.get("near")
            changes += before.get(one.get("track"), how) != how
            before[one.get("track")] = how
    return news, asks, there / 3.6e6, len(visits), changes


def show(news, asks, hours, visits, changes):
    print(f"somebody before it for {hours:.2f} h · {visits} visits · they turned or moved nearer or back {changes} times\n\n| new, and asks | in a visit | by the track |\n|---|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | {news[kind, 'a visit']} | {news[kind, 'no visit, by the track']} |")
    rate = asks / hours if hours else 0
    print(f"\n- asked {asks} times, {rate:.0f} an hour · bar 30: {'too short to say' if hours < 0.25 else 'held' if rate <= 30 else '**missed**'}")


def test():
    def world(facing, near, visit="v-1", track="t-1"):
        return {"people": [{"track": track, "facing": facing, "near": near} | ({"visit": {"id": visit}} if visit else {})]}
    rows = [world(True, False), world(False, False), world(True, True), world(True, False), world(True, True), world(True, False), world(True, False, "v-2"), world(True, False, None, "t-9"), {"people": []}]
    news, asks, hours, visits, changes = count([(n * 1000, body) for n, body in enumerate(rows)])
    assert asks == 5 and visits == 2 and news["turned to it", "a visit"] == 2 and news["sat back", "a visit"] == 1 and news["turned to it", "no visit, by the track"] == 1, (news, asks, visits)
    assert round(hours * 3600) == 7 and changes == 5, (hours, changes)
    show(news, asks, hours, visits, changes)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ot.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    rows = sorted(((one[0], one[2]) for name in args.files for one in ot.messages(name, (WORLD,)) if one[1] == WORLD and ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    show(*count(rows))


if __name__ == "__main__":
    main()
