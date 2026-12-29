#!/usr/bin/env python3
"""It wishes to say something by itself. Does it get a word in, and if not, what became of the wish?

    word_in.py --test
    word_in.py DAY.jsonl[.gz] [MORE …] [--from "2026-12-29 08:02"] [--to "2026-12-29 10:02"]     # no model; prints counts, clocks and codes, no word

In the first hour of 29 December the thinking wished to speak 27 times and was heard once. This follows each wish, by the bus: `act/request` with a `talk` from the thinking, its end on `act/progress` by the same id
(done, failed, stopped, with `why` and `by`), and whether the voice began (`began`). By where people were as it wished, from the newest `world/state` before it, as with-me/with_me.py has it:

- *with it*   a talk is open, somebody is turned to it, or its name or a hand was there in the last minute
- *in the room*   somebody in view, or a voice in the last 2 minutes
- *nobody*   neither

and whether somebody was speaking just then. A wish while nobody is there should end unsaid; one in the middle of others' talk mostly too. **What this can't say: whether a word was wanted.** So no bar: it tells where the
wishes go, and the largest place is looked at first. A wish with no end in the record is told as that, never as unsaid."""
import argparse
import collections
import datetime
import gzip
import json
import sys
import tempfile

ZONE, MINUTE = datetime.timezone(datetime.timedelta(hours=7)), 60_000
TOPICS = ("act/request", "act/progress", "world/state")


def of(value, *path):
    for name in path:
        value = value.get(name) if isinstance(value, dict) else None
    return value


def rows_of(paths):
    out, unread = [], 0
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                # Most of a day is of other topics: they aren't read as JSON.
                if not any(topic in line for topic in TOPICS):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    unread += 1
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic in TOPICS and at is not None and isinstance(body, dict):
                    out.append((at / 1000 if at > 1e14 else at, topic, body))
    if unread:
        print(f"{unread} lines couldn't be read.")
    return sorted(out, key=lambda one: one[0])


def where(world):
    lately = lambda ms, most: isinstance(ms, (int, float)) and ms < most
    if world is None:
        return "not known"
    if world.get("conversation_open") or (world.get("facing_lamp") or 0) > 0 or lately(of(world, "heard", "called_ms_ago"), MINUTE) or lately(of(world, "touch", "ms_ago"), MINUTE):
        return "with it"
    return "in the room" if (world.get("people_in_view") or 0) > 0 or lately(of(world, "heard", "spoke_ms_ago"), 2 * MINUTE) else "nobody"


def count(paths, since=0, until=float("inf")):
    rows = rows_of(paths)
    there = {topic for _, topic, _ in rows}
    if missing := [topic for topic in TOPICS if topic not in there]:
        print("NOT IN THE RECORD: " + ", ".join(missing))
    if "act/request" not in there or "act/progress" not in there:
        raise SystemExit("Nothing can be counted.")
    world, wishes, asked = None, {}, set()
    for ms, topic, body in rows:
        if topic == "world/state":
            world = (ms, body)
        elif topic == "act/request":
            if body.get("from") == "thought" and of(body, "action", "kind") == "talk" and body.get("id") not in wishes and since <= ms < until:
                fresh = world[1] if world and ms - world[0] < 5_000 else None
                spoke = of(fresh, "heard", "spoke_ms_ago")
                wishes[body["id"]] = {"at": ms, "where": where(fresh), "speaking": isinstance(spoke, (int, float)) and spoke < 1_500, "end": None, "began": None}
        elif body.get("id") in wishes:
            wish = wishes[body["id"]]
            if body.get("began") or body.get("status") == "started":
                wish["began"] = wish["began"] or ms
            if body.get("status") in ("done", "failed", "stopped"):
                wish["end"] = (ms, body["status"], str(body.get("why") or "no code"), str(body.get("by") or ""))
    if not wishes:
        raise SystemExit("The thinking wished to say nothing in this time.")
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M:%S")
    by, places = collections.Counter(), collections.Counter()
    for name, wish in wishes.items():
        end = wish["end"]
        its = "no end in the record" if end is None else "said" if end[1] == "done" else f"{'broken off' if wish['began'] else 'unsaid'}, {end[1]}: {end[2]}" + (f", by {end[3]}" if end[3] else "")
        by[its, wish["where"]] += 1
        places[wish["where"]] += 1
        print(f"{clock(wish['at'])} {wish['where']:11} {'somebody speaking' if wish['speaking'] else '':17} {its}" + (f" after {(end[0] - wish['at']) / 1000:.1f} s" if end else ""))
    order = [place for place in ("with it", "in the room", "nobody", "not known") if places[place]]
    print(f"\n| what became of {len(wishes)} wishes to speak | " + " | ".join(order) + " | all |\n|---|" + "---:|" * (len(order) + 1))
    for its in sorted({its for its, _ in by}, key=lambda its: -sum(by[its, place] for place in order)):
        print(f"| {its} | " + " | ".join(str(by[its, place]) for place in order) + f" | {sum(by[its, place] for place in order)} |")
    print("| *all* | " + " | ".join(str(places[place]) for place in order) + f" | {len(wishes)} |")
    return by


def test():
    line = lambda ms, topic, body: json.dumps({"t": topic, "at": ms, "b": body}) + "\n"
    ask = lambda ms, name, kind="talk", by="thought": line(ms, "act/request", {"id": name, "from": by, "action": {"kind": kind, "what": "x"}})
    end = lambda ms, name, status, **more: line(ms, "act/progress", {"id": name, "status": status, "kind": "speech", **more})
    text = [line(1_000, "world/state", {"conversation_open": True}), ask(1_500, "a"), end(2_000, "a", "started", began=True), end(4_000, "a", "done"),
            line(60_000, "world/state", {"people_in_view": 2, "heard": {"spoke_ms_ago": 300}}), ask(60_100, "b"), end(61_000, "b", "stopped", why="stale"), ask(60_200, "l", kind="light"), ask(60_300, "t", by="talk"),
            line(900_000, "world/state", {}), ask(900_100, "c"), end(901_000, "c", "started", began=True), end(902_000, "c", "stopped", why="cut", by="person"), ask(990_000, "d")]
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write("".join(reversed(text)) + '{"t": "act/request", broken\n')
        file.flush()
        by = count([file.name])
    assert by == {("said", "with it"): 1, ("unsaid, stopped: stale", "in the room"): 1, ("broken off, stopped: cut, by person", "nobody"): 1, ("no end in the record", "not known"): 1}, by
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
