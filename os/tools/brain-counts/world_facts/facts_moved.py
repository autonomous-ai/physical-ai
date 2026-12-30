#!/usr/bin/env python3
"""Each time a fact of the world changed: which, and when. To lay beside a list of what really changed in the room: what was real and no fact saw, and which fact moved where nothing was.

    facts_moved.py BUS*.jsonl.gz --day 2026-12-30 --from 15:50 --to 16:50            how often each, and how often it swayed
    facts_moved.py ... --times                                                        a line for each change: clock, fact, and "back" when it turned back within ten seconds
    facts_moved.py --test

The facts are those of `ToldWorld` (`world_differs.rs`), word for word; `world_changes --moves` gives the same from the Rust itself. Behind them, marked with a star, what is no fact there today:
two that say a sense is silent, and the events of faces. Reads `world/state` and `world/events`, whole. No value is printed, no name, no word: only which fact, and the clock.
"""
import argparse, base64, collections, datetime, glob, gzip, json, sys

ICT = datetime.timezone(datetime.timedelta(hours=7))
BACK = 10_000  # ms
whole = lambda value: isinstance(value, int) and not isinstance(value, bool) and value >= 0


def at(value, *path):
    for name in path:
        value = value.get(name) if isinstance(value, dict) else None
    return value


def each(some, fact):
    return sorted((fact(one) for one in some or []), key=lambda one: json.dumps(one, separators=(",", ":"), ensure_ascii=False, sort_keys=True))


def the_light(w):
    light = at(w, "self", "light")
    if not light or light.get("whose") == "mood" or light.get("whose") == "lamp" and light.get("asked_by") is None:
        return None
    if light.get("whose") == "skill":
        return ["skill", light.get("skill")]
    return [light.get(name) for name in ("whose", "on", "colour", "level", "pattern")]


def what_they_do(w):
    seen, more = at(w, "signals", "desk", "last_seen"), at(w, "signals", "desk", "seen_more")
    return [at(more, "drank_times"), at(more, "ate_times"), whole(at(seen, "break_us")), at(more, "yawned_us"), at(more, "stretched_us"), at(more, "celebrated_us"), at(more, "work", "what")]


MET = ("began_ms", "ended_ms", "greeted_ms", "seen_ms", "face_ms", "petted_ms", "called_ms")
WORK = ("id", "status", "waits_for", "blocked_by", "stop_requested", "untold", "asks")
FACTS = {
    "somebody is here": lambda w: at(w, "here", "someone"),
    "a photo to ask about": lambda w: [one for one in each(w.get("people"), lambda one: one.get("photo")) if one is not None],
    "a talk": lambda w: w.get("conversation_open"),
    "what the talk waits for": lambda w: at(w, "signals", "waits_for", "what"),
    "somebody in need": lambda w: at(w, "signals", "in_need_us"),
    "how they are at the desk": lambda w: at(w, "signals", "desk", "state"),
    "since when they sit": lambda w: at(w, "signals", "desk", "sitting_since_us"),
    "what they do": what_they_do,
    "music": lambda w: whole(at(w, "heard", "music_playing_s")),
    "the room": lambda w: w.get("room"),
    "the air": lambda w: [at(w, "air", "feel"), at(w, "air", "dust"), w.get("air_unavailable")],
    "dark or light": lambda w: at(w, "seen", "light", "dark"),
    "the light": the_light,
    "a hand": lambda w: [at(w, "self", "hand", "pushed"), at(w, "signals", "head", "hand"), len(at(w, "signals", "held") or [])],
    "where somebody had it stand": lambda w: [at(w, "self", "posture", "by_hand"), at(w, "self", "posture", "waits_for_hand"), at(w, "self", "posture", "asked", "share")],
    "what isn't well": lambda w: [at(w, "self", "health"), each(at(w, "self", "unwell"), lambda one: [one.get("part"), one.get("level")])],
    "timers": lambda w: [each(at(w, "self", "timers", "items"), lambda one: [one.get(name) for name in ("id", "due_unix_ms", "text", "person", "yours")]),
                         at(w, "self", "timers", "more"), at(w, "signals", "due", "id")],
    "work": lambda w: each(at(w, "self", "tasks"), lambda one: [one.get(name) for name in WORK]),
    "what may not be": lambda w: [w.get("muted"), w.get("privacy"), w.get("quiet_hours"), at(w, "signals", "eyes_shut", "why"), at(w, "signals", "told_to_wait", "line"),
                                  each(w.get("hold"), lambda one: one.get("scope"))],
    "signing in": lambda w: [at(w, "self", "sign_in", "stands"), whole(at(w, "self", "signed_out_since_us"))],
    "its first day": lambda w: [[whole(at(w, "self", "meeting", name)) for name in MET], at(w, "self", "meeting", "updating"), at(w, "self", "first_start"), at(w, "self", "ready")],
    "why its arm is down": lambda w: at(w, "signals", "arm_seat", "since_us"),
    "where it is": lambda w: w.get("zone"),
}
MORE = {
    "* its ears can't make out sounds": lambda w: at(w, "signals", "listening", "cannot") if at(w, "signals", "listening") else "nobody says",
    "* its eyes say nothing": lambda w: w.get("watching_s") is None,
}
EVENTS = {kind: f"* event: {kind}" for kind in ("face_came", "face_gone", "facing", "facing_away", "near", "moved_back", "arrived", "left", "known", "sudden_sound", "laughed", "called")}


class Moves:
    def __init__(self, facts):
        self.facts, self.was, self.before, self.moves, self.last = facts, None, {}, [], None

    def take(self, w):
        ms = w.get("at_ms")
        if not ms:
            return []
        if self.last is not None and ms < self.last:
            self.was, self.before = None, {}  # another boot's clock
        self.last = ms
        now, moved = {name: fact(w) for name, fact in self.facts.items()}, []
        for name in self.facts if self.was else ():
            if now[name] != self.was[name]:
                value, since = self.before.get(name, (None, None))
                moved.append((name, since is not None and ms - since <= BACK and value == now[name]))
                self.before[name] = self.was[name], ms
        self.was = now
        return moved


def read(paths, start, end):
    for path in paths:
        with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) as lines:
            try:
                for line in lines:
                    if '"world/state"' not in line and '"world/events"' not in line:
                        continue
                    try:
                        one = json.loads(line)
                    except ValueError:
                        continue
                    coded = "payload_b64" in one
                    topic = one["header"].get("topic") if coded else one.get("t")
                    ms = one["header"].get("at_unix_ms") if coded else one.get("at")
                    if topic not in ("world/state", "world/events") or not ms or start and not start <= ms < end:
                        continue
                    yield topic, ms, json.loads(base64.b64decode(one["payload_b64"])) if coded else one.get("b") or {}
            except EOFError:
                pass  # still being written


def run(rows, times):
    moves, count, back, span = Moves({**FACTS, **MORE}), collections.Counter(), collections.Counter(), [None, None]
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ICT).strftime("%H:%M:%S.%f")[:-5]
    out = []
    for topic, ms, body in rows:
        span = [span[0] or ms, ms]
        moved = [(EVENTS[body["kind"]], False)] if topic == "world/events" and body.get("kind") in EVENTS else moves.take(body) if topic == "world/state" else []
        for name, turned in moved:
            count[name] += 1
            back[name] += turned
            out.append(f"{clock(ms)} | {name}{' | back' if turned else ''}")
    if not span[0]:
        sys.exit("NOTHING READ: no world/state in that stretch")
    if times:
        return "\n".join(out)
    hours = max((span[1] - span[0]) / 3_600_000, 1e-9)
    table = [f"{hours:.2f} h", "", "| the fact | changes | an hour | of these back within 10 s |", "|---|---:|---:|---:|"]
    for name in sorted({*FACTS, *MORE, *count}, key=lambda name: (name.startswith("*"), -count[name], name)):
        table.append(f"| {name} | {count[name]} | {count[name] / hours:.1f} | {back[name]} |")
    return "\n".join(table)


def test():
    world = lambda s, **more: ("world/state", 1_798_600_000_000 + s * 1000, {"at_ms": 50_000 + s * 1000, "here": {"someone": True}, "watching_s": s, "signals": {"listening": {"since_us": 1}}, **more})
    rows = [world(s, air={"feel": "stuffy" if s in (10, 11, 12) else "fine"}) for s in range(20)]
    rows.append(world(20, air={"feel": "fine"}, here={"someone": False}, signals={"listening": {"since_us": 1, "cannot": "no_sound"}}))
    rows.append(("world/events", 1_798_600_021_000, {"kind": "face_came"}))
    told = run(rows, False)
    assert "| the air | 2 |" in told and "| the air | 2 | 342.9 | 1 |" in told, told
    assert "| somebody is here | 1 |" in told and "| * its ears can't make out sounds | 1 |" in told and "| * event: face_came | 1 |" in told, told
    lines = run(rows, True).split("\n")
    assert len(lines) == 5 and lines[1].endswith("| the air | back"), lines
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("bus", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--times", action="store_true")
    parser.add_argument("--moves", action="store_true", help="the facts of ToldWorld alone, by the lamp's clock, as `world_changes --moves` prints them")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    start = end = None
    if args.day_:
        start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    rows = read(sorted(p for path in args.bus for p in (glob.glob(path) or [path])), start, end)
    if args.moves:
        moves = Moves(FACTS)
        for topic, _, body in rows:
            for name, _ in moves.take(body) if topic == "world/state" else []:
                print(body["at_ms"], name)
        return None
    print(run(rows, args.times))


if __name__ == "__main__":
    main()
