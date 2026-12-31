#!/usr/bin/env python3
"""Which fact is the lamp missing when it does the same again within seconds? (the PM, 8249929906 on #13331.) In the hour of 13:30 it listened 16 times by itself and looked round 12 times, nearly always needless, and by the print `it-lives-by-thought` thought behind thought.
**The guess this holds up to the record:** its own act turns its head, there it sees a place it has no picture of, that begins a thought ("a place"), the thought is told "you see this place for the first time, look at all of it" and not that its own act has just turned it there, and does the same act again.
No model is asked, nothing is written. It prints counts and the names of acts that stand in this repository.

    python3 -B its_own_tail.py RECORD BUS... --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`; BUS: with act/request and act/progress
    python3 -B its_own_tail.py --test

**The same again:** a whole thought wishes an act (`act: listening`) that the one it wished before had been too, asked at most `AGAIN_S` behind that one. For each: what had begun it, how long before it was asked the first one's move had ended (or that it still went on), and whether its text has that act at all.
**Bars, set on 31 December, 16:22, before any run:** it chases its own tail if at least half of "the same again" were begun by a place or a look *and* asked while that move went on or within `BEHIND_S` of its end. Under ten: no verdict. Does the text name the act each time, it isn't
missing *that* it did it; then what's missing is that its head stands there by it."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

import what_moves_it as moved
from with_me import ZONE, of, rows, told

AGAIN_S, BEHIND_S, FEW = 60, 10, 10
SEEN = ("a place", "a look", "looked")
BEFORE = "\n--- its time so far ---\n"
PLACES = ("doing it now", "asked for, waiting for its turn", "in what has happened", "in its time so far", "somewhere else")
restless = moved.restless


def thoughts(folder, since, until):
    """[(ms, id, what began it, its text, the act it wished or None)] of the whole ones, by when they were asked."""
    parts, asked, out = {}, {}, []
    for row in rows(folder):
        what, facts = row.get("what"), row.get("facts") or {}
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            each = [told(one.get("content"), parts) or "" for one in of(row, "words", "messages") or []]
            # The moment, and before it what stands between it and the opening: its time so far, and the newest entry of that with its last notes.
            asked[row["id"]] = (row["at_ms"], facts.get("new") or "not said", (each[-1] if each else "") + BEFORE + "\n".join(each[1:-1]))
        elif what == "answered" and row["id"] in asked:
            at, why, text = asked.pop(row["id"])
            if facts.get("ended") == "whole":
                act = re.search(r"^\s*- act: \W*([a-z_]+)", of(row, "words", "text") or "", re.M)
                out.append((at, row["id"], why, text, act and act[1]))
    return sorted(out)


def moves(found):
    """{thought: [s its act began, s it ended or None]}, by the ids of `act/progress`."""
    out = {}
    names = {str(body.get("id")): re.sub(r"-\d+$", "", str(body.get("id"))) for _, topic, body in found if topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") == "act"}
    causes = {body["id"]: body["cause"] for _, topic, body in found if topic == "act/progress" and body.get("cause")}
    for at, topic, body in found:
        if topic != "act/progress" or body.get("kind") != "move":
            continue
        ask = body["id"]
        for _ in range(5):
            if ask in names or ask not in causes:
                break
            ask = causes[ask]
        if ask in names:
            its = out.setdefault(names[ask], [at / 1000, None])
            if body.get("status") in ("done", "stopped", "failed"):
                its[1] = at / 1000
    return out


def told_where(text, act):
    """Where a thought's text has that act, the plainest first; None if nowhere. *In the first print, 16:30 on 31 December, only the list of what had happened was looked at, not what it does now nor its time so far, a message before that: 12 of 24 and 7 of 13 there are too few.*"""
    text, _, earlier = text.partition(BEFORE)
    has = lambda begins: any(line.strip().startswith(begins) and re.search(rf"\b{act}\b", line) for line in text.split("\n"))  # noqa: E731
    if has("What you are doing now:"):
        return PLACES[0]
    if has("Asked for and still waiting for its turn:"):
        return PLACES[1]
    if re.search(rf"\b{act}\b", text.split("What has happened", 1)[1] if "What has happened" in text else ""):
        return PLACES[2]
    return PLACES[3] if re.search(rf"\b{act}\b", earlier) else PLACES[4] if re.search(rf"\b{act}\b", text) else None


def again(found, ran):
    """[(act, what began it, s since the first one's move had ended: 0 while it goes on, None if nobody told, where the text names the act)]"""
    out, last = [], None
    for at, name, why, text, act in found:
        if act and last and last[2] == act and at - last[0] <= AGAIN_S * 1000:
            its = ran.get(last[1])
            behind = None if not its else 0 if its[1] is None or its[1] > at / 1000 else at / 1000 - its[1]
            out.append((act, why, behind, told_where(text, act)))
        if act:
            last = (at, name, act)
    return out


def show(twice, found, known):
    plain = lambda act: act if act in known else "one of its own"  # noqa: E731
    wished = collections.Counter(plain(act) for *_, act in found if act)
    print(f"{len(found)} whole thoughts, {sum(wished.values())} with an act; the same again within {AGAIN_S} s: {len(twice)}\n")
    print("| the act | wished | the same again |\n|---|---:|---:|")
    same = collections.Counter(plain(act) for act, *_ in twice)
    for act, n in wished.most_common():
        print(f"| {act} | {n} | {same[act]} |")
    print("\n| the same again, begun by | how many | while the first went on, or up to 10 s behind it | later | not told |\n|---|---:|---:|---:|---:|")
    by = collections.defaultdict(list)
    for _, why, behind, _ in twice:
        by[why].append(behind)
    for why, some in sorted(by.items(), key=lambda one: -len(one[1])):
        near = sum(one is not None and one <= BEHIND_S for one in some)
        print(f"| {why} | {len(some)} | {near} | {sum(one is not None and one > BEHIND_S for one in some)} | {some.count(None)} |")
    names = collections.Counter(one[3] or "**nowhere**" for one in twice)
    tail = sum(why in SEEN and behind is not None and behind <= BEHIND_S for _, why, behind, _ in twice)
    print(f"\nits text names that act, of {len(twice)}: " + " · ".join(f"{where} {n}" for where, n in names.most_common()))
    said = "no verdict, too few" if len(twice) < FEW else "IT CHASES ITS OWN TAIL" if 2 * tail >= len(twice) else "it doesn't"
    print(f"begun by what it saw, by its own act or right behind it: {tail} of {len(twice)}: **{said}**")
    return said


def test():
    text = "What has happened since, oldest first:\n  - 3 s ago, act listening: did, your ask\n"
    now = "What you are doing now: act listening (your own idea, for 2 s).\n"
    assert [told_where(one, "listening") for one in (now + text, "Asked for and still waiting for its turn: act listening (your own idea, for 1 s).", text, "nothing" + BEFORE + "At 14:02: you did act listening", "Your last move: listening", "What has happened since:\n  - 1 s ago, act curious: did")] == [*PLACES, None]
    found = [(1_000, "r-1", "event", "", "listening"), (5_000, "r-2", "a place", text, "listening"), (12_000, "r-3", "a place", "What has happened since:\n", None), (14_000, "r-4", "looked", text, "listening"), (90_000, "r-5", "a place", text, "listening"), (95_000, "r-6", "event", text, "curious")]
    bus = [(1_100, "act/request", {"id": "r-1-0", "from": "thought", "action": {"kind": "act", "what": "listening"}}), (1_200, "act/progress", {"id": "b-1", "kind": "move", "status": "started", "cause": "r-1-0"}), (4_000, "act/progress", {"id": "b-1", "kind": "move", "status": "done", "cause": "r-1-0"}),
           (5_100, "act/request", {"id": "r-2-0", "from": "thought", "action": {"kind": "act", "what": "listening"}}), (5_200, "act/progress", {"id": "r-2-0", "kind": "move", "status": "started"}), (15_000, "act/progress", {"id": "r-2-0", "kind": "move", "status": "done"})]
    twice = again(found, moves(bus))
    # A thought without an act between them ends nothing; a minute does, and so does another act.
    assert twice == [("listening", "a place", 1.0, PLACES[2]), ("listening", "looked", 0, PLACES[2])], twice
    assert show(twice, found, {"listening"}) == "no verdict, too few"
    assert show([("listening", "a place", 2.0, PLACES[2])] * 6 + [("listening", "event", 2.0, None)] * 6, found, {"listening"}) == "IT CHASES ITS OWN TAIL"
    assert show([("listening", "a place", 30.0, None)] * 12, found, set()) == "it doesn't"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    if len(given.files) < 2:
        sys.exit(__doc__)
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    since, until = ms(given.begin), ms(given.to)
    paths = [path for name in given.files[1:] for path in (sorted(p for p in pathlib.Path(name).iterdir() if ".jsonl" in p.name) if pathlib.Path(name).is_dir() else [pathlib.Path(name)])]
    found = [one for path in paths for one in restless.rows(path) if since <= one[0] < until]
    whole = thoughts(given.files[0], since, until)
    if not whole or not any(topic == "act/progress" for _, topic, _ in found):
        sys.exit("NO COUNT: thoughts or act/progress are missing in that time")
    show(again(whole, moves(sorted(found, key=lambda one: one[0]))), whole, restless.ours())


if __name__ == "__main__":
    main()
