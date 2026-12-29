#!/usr/bin/env python3
"""It has been quiet for a while, and one person sits there at their work. Does it stay quiet, more often than when the lamp sees nobody, or two?

    stays_quiet.py --test
    stays_quiet.py BUS.jsonl[.gz] [MORE …] [--from "2026-12-29 10:44"] [--to "2026-12-29 12:00"]     # no model, seconds; numbers alone, no word

Each of the 18 times that the lamp kept still "as others are talking" with ten seconds of silence and more it had one person in view, turned away from it in 17, at work in 13 (`what_else.py`, 29 December). A person in the room would go by that.
But is it so? By the clock alone it isn't told: after twenty seconds of silence somebody went on within five in 14 of 49 cases (`own_pauses.py`). This asks the record what came next, by what was seen.

For each second of the day in which nobody had said a word for 10 s to 5 min: who was in view, and did anybody begin to speak within the next five seconds, understood or not (`person_sure` over 50)? Seconds in a row are one silence, so beside the
seconds stands from how many silences they are.

**Bar, set before the first run, for "one person in view, not turned to the lamp":** somebody goes on in at most 1 of 10 of those seconds, from twenty silences on, and in at most half as many of 100 as where nobody is in view or more than one.
Held: it's a fact worth telling the question. Missed: what the lamp sees says no more than the clock, and I build nothing on it."""
import argparse
import bisect
import collections
import datetime
import gzip
import json
import sys
import tempfile

ZONE, SOON = datetime.timezone(datetime.timedelta(hours=7)), 5_000
FROM, TO = 10_000, 300_000


def rows_of(paths, topics):
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                if not any(topic in line for topic in topics):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic in topics and at is not None and isinstance(body, dict):
                    yield at / 1000 if at > 1e14 else at, topic, body


def seen(world):
    n, people = world.get("people_in_view") or 0, world.get("people") or []
    if n == 0:
        return "nobody in view"
    if n > 1:
        return "two or more in view"
    turned = next((one.get("turned") for one in people if isinstance(one, dict)), None)
    return "one, turned to the lamp" if turned == "to" else "one, not turned to the lamp"


def count(paths, since=0, until=float("inf")):
    spoke, worlds = [], []
    for at, topic, body in rows_of(paths, ("hearing/line", "world/state")):
        if topic == "world/state":
            worlds.append((at, seen(body), body.get("conversation_open") is True))
        elif body.get("final") and (body.get("words") or (body.get("person_sure") or 0) > 50) and isinstance((body.get("sound") or {}).get("for_ms"), (int, float)):
            spoke.append((at - body["sound"]["for_ms"], at))
    spoke.sort()
    worlds.sort()
    begins, ends = [begun for begun, _ in spoke], []
    for _, to in spoke:
        ends.append(max(to, ends[-1] if ends else 0))
    sums, silences, second = collections.Counter(), collections.defaultdict(set), None
    for at, view, talks in worlds:
        # One look a second is enough, however often the world was told.
        if not since <= at < until or second == int(at / 1000):
            continue
        second = int(at / 1000)
        n = bisect.bisect_right(begins, at) - 1
        if n < 0 or not FROM <= at - ends[n] < TO:
            continue
        goes_on = n + 1 < len(begins) and begins[n + 1] - at < SOON
        for name in (view, *((f"{view}, a talk with the lamp open",) if talks else ())):
            sums[name, "of"] += 1
            sums[name, "goes on"] += goes_on
            silences[name].add(n)
    if not sums:
        raise SystemExit("No silence of ten seconds in this time.")
    share = lambda name: 100 * sums[name, "goes on"] / sums[name, "of"] if sums[name, "of"] else None
    print("| in view, after 10 s to 5 min without a word | seconds | from silences | somebody begins within 5 s |\n|---|---:|---:|---:|")
    for name in sorted({name for name, _ in sums}):
        print(f"| {name} | {sums[name, 'of']} | {len(silences[name])} | {sums[name, 'goes on']} ({share(name):.0f} of 100) |")
    one, rest = "one, not turned to the lamp", ("nobody in view", "two or more in view")
    others = sum(sums[name, "of"] for name in rest)
    if len(silences[one]) < 20 or not others:
        print("\ntoo few: only shown")
        return None
    held = share(one) <= 10 and 2 * share(one) <= 100 * sum(sums[name, "goes on"] for name in rest) / others
    print("\n" + ("held: worth telling the question" if held else "MISSED: it says no more than the clock"))
    return held


def test():
    row = lambda at, topic, body: json.dumps({"t": topic, "at": at, "b": body}) + "\n"
    line = lambda at, **more: row(at, "hearing/line", {"final": True, "words": "x", "sound": {"for_ms": 1_000}, **more})
    away, none = {"people_in_view": 1, "people": [{"turned": "away"}]}, {"people_in_view": 0}

    def day(quiet_after):
        text, at = "", 0
        for n in range(25):
            for view, rest in ((away, quiet_after), (none, 17_000)):
                text += line(at)
                text += "".join(row(at + ms, "world/state", view) for ms in range(10_000, rest - 1_000, 1_000))
                at += rest
        return text + line(at, words=None, person_sure=90)
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        for quiet_after, says in ((90_000, True), (17_000, False)):
            file.seek(0)
            file.truncate()
            file.write(day(quiet_after))
            file.flush()
            assert count([file.name]) is says
        assert count([file.name], until=100_000) is None
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("days", nargs="*")
    parser.add_argument("--from", dest="begin")
    parser.add_argument("--to")
    args = parser.parse_args()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000
    if args.test:
        test()
    elif not args.days:
        sys.exit("which day?")
    else:
        count(args.days, ms(args.begin) if args.begin else 0, ms(args.to) if args.to else float("inf"))
