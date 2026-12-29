#!/usr/bin/env python3
"""The moves of 5 cm and more that nobody asked for and that aren't the thinking's either: what was each for, and which would nobody miss? (Brain Loop on #13122, 29 Dec, 20:40.) No model, no word, no name.

    python3 -B -I whose_head.py --from HH:MM --to HH:MM [--day YYYY-MM-DD] FILE_OR_FOLDER...
    python3 -B -I whose_head.py --test

FILE: as for `how_big.py`, which says what a move is, how large, and whose. This takes those of `attention` and of *nobody told*, and asks of each:
- *`pai-attention` asked for it*: by its own reason and its line, and whom that line was for once it was settled (`call/verdict`)
- *nobody told, and the head followed a face*: did the focus go over to another number in it, or is it the same one, who moved? And was a talk with it open?
- *nobody told, else*: what the body said meanwhile (`meanwhile`)

**Which nobody would miss, set before any run,** by asking what a person at a desk would do:
- they'd look at who speaks to them, at who comes, and at who they talk with. *Missed.*
- not at somebody who talks to somebody else, nor each time at a sound like their name that was none, nor after everyone who shifts in their chair while nobody talks with them. *Not missed.*
- a line that was never settled, a face that is new in the focus with no line, a thing, and what the body does on its own: *shown apart*, as this says nothing about them
**Bar: those nobody would miss are at least half of these moves.** Held: that half has a name, and its owner gets it. Missed: what's largest is said, and no more.
"""
import argparse, bisect, collections, datetime, importlib.util, os, pathlib, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent


def load(path):
    found = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(found)
    found.loader.exec_module(module)
    return module


big = load(HERE / "how_big.py")
restless = big.restless
ASK, FOCUS, VERDICT, WORLD = "act/request", "attention/focus", "call/verdict", "world/state"
EARLY_S = 1.5       # `how_big.py` begins a move up to so much before the joints clearly go, so the ask can come after that beginning
MISSED, NOT, APART = "missed", "nobody would miss it", "shown apart"
CLASS = {
    "somebody spoke to it": MISSED, "somebody came": MISSED, "whom it talks with, who moved": MISSED,
    "somebody spoke to somebody else": NOT, "a sound like its name, and no call": NOT, "the same face moved, and no talk is open": NOT,
    "a line that was never settled": APART, 
}


class Place(str):
    """Where people are, and whether a talk is open."""
    open = False


def where(text, plain=restless.where):
    place = Place(plain(text))
    place.open = bool(restless.STATE["open"].search(text))
    return place


def why(found, moves):
    """[(what it was for, size in cm, way in cm)] of each move of `SEEN_CM` and more that `attention` asked for or nobody told."""
    asks = [(at / 1000, body["action"].get("args") or {}) for at, topic, body in found if topic == ASK and body.get("from") == "attention"]
    settled = {body["line"]: bool((body.get("called") or {}).get("open")) for _, topic, body in found if topic == VERDICT and body.get("settled")}
    focus = [(at / 1000, body.get("track")) for at, topic, body in found if topic == FOCUS]
    reasons = [(at / 1000, body.get("why") or "none") for at, topic, body in found if topic == FOCUS]
    talks = [(at / 1000, getattr(body, "open", False)) for at, topic, body in found if topic == WORLD]
    said, out = {at: what for at, what, _ in big.meanwhile(found, moves)}, []

    def last(rows, at):
        """The last of `rows` at or before `at`; each begins with its time."""
        n = bisect.bisect_right([one[0] for one in rows], at)
        return rows[n - 1] if n else None
    for at, by, _, size, way, _, took in moves:
        if size < big.SEEN_CM or by not in ("attention", big.UNTOLD):
            continue
        if by == "attention":
            ask = last(asks, at + EARLY_S)
            args = ask[1] if ask and at - ask[0] <= 4 else {}
            line, reason = args.get("line"), args.get("why")
            to_it = settled.get(line)
            what = ("somebody came" if reason == "arrived" else f"asked for without a line: {reason or 'no reason found'}" if line is None and reason != "called" else "somebody spoke to it" if to_it
                    else "a sound like its name, and no call" if reason == "called" else "a line that was never settled" if to_it is None else "somebody spoke to somebody else")
        elif said[at] == big.SAID[5]:
            before = last(focus, at - 1)
            tracks = {track for when, track in [before or (0, None), *(one for one in focus if at - 1 < one[0] <= at + took)] if track}
            talk = last(talks, at)
            talk = bool(talk and talk[1])
            # Which reason the focus had for whom it went over to: `attention/focus`'s own.
            new = last(reasons, at + took)
            what = ("another face in the focus, " + ("a talk is open" if talk else "no talk") + f": {new[1]}") if len(tracks) > 1 else "whom it talks with, who moved" if talk else "the same face moved, and no talk is open"
        else:
            what = "nobody told: " + said[at]
        out.append((what, size, way))
    return out


def show(whys, hours):
    print("| what it was for | moves | an hour | size, the middle | |\n|---|---:|---:|---:|---|")
    by = collections.defaultdict(list)
    for what, size, _ in whys:
        by[what].append(size)
    for what, sizes in sorted(by.items(), key=lambda one: -len(one[1])):
        print(f"| {what} | {len(sizes)} | {len(sizes) / hours:.0f} | {big.share(sizes, .5):.0f} cm | {CLASS.get(what, APART)} |")
    of = collections.Counter(CLASS.get(what, APART) for what, *_ in whys)
    print(f"\n- in {hours:.2f} h {len(whys)} moves, {len(whys) / hours:.0f} an hour: " + " · ".join(f"{name} {of[name]}, {of[name] / hours:.0f} an hour" for name in (NOT, MISSED, APART)))
    print(f"- nobody would miss at least half: " + ("too few to say" if len(whys) < 20 else "held" if of[NOT] * 2 >= len(whys) else "**missed**"))


def test():
    s = 1000
    face = {"face": {"x": 0, "y": 0, "size": 0.2, "turned": 0}}
    ask = lambda at, **args: (at * s, ASK, {"id": f"a-{at}", "from": "attention", "action": {"kind": "body", "what": "look", "args": args}})  # noqa: E731
    settled = lambda line, to_it: (1, VERDICT, {"line": line, "settled": True, "called": {"open": to_it}})  # noqa: E731
    now = lambda at, **more: (at * s, big.BODY, {"ask": None, "reflex": None, "other": False, "stand_motion": "still", **more})  # noqa: E731

    def place(at, open_):
        one = Place("with it")
        one.open = open_
        return at * s, WORLD, one
    found = [settled("l-1", True), settled("l-2", False), ask(10, why="heard", line="l-1"), ask(20, why="speaking", line="l-2"), ask(30, why="called", line="l-2"), ask(40, why="heard", line="l-3"), ask(50, why="arrived"),
             (0, FOCUS, {"track": "a"}), place(0, False), now(60), (60 * s, big.GAZE, face), place(69, True), now(70), (70 * s, big.GAZE, face), now(80), (80 * s, big.GAZE, face), (80 * s + 200, FOCUS, {"track": "b", "why": "facing"}), ask(97, why="speaking"), now(90, stand_motion="rising")]
    moves = [(at - 0.7, "attention", "", 6, 7, 9, 1) for at in (10, 20, 30, 40, 50)] + [(at, big.UNTOLD, "", 6, 7, 9, 1) for at in (60, 70, 80, 90)] + [(95, "thought", "", 9, 9, 9, 1), (96, "attention", "", 3, 3, 3, 1), (97, "attention", "", 6, 7, 9, 1)]
    got = [what for what, *_ in why(sorted(found, key=lambda row: row[0]), moves)]
    assert got == ["somebody spoke to it", "somebody spoke to somebody else", "a sound like its name, and no call", "a line that was never settled", "somebody came", "the same face moved, and no talk is open", "whom it talks with, who moved",
                   "another face in the focus, a talk is open: facing", "nobody told: stood up", "asked for without a line: speaking"], got
    assert where('{"conversation_open": true}').open and not where('{"conversation_open": false}').open and where('{"near": true}') == "with it"
    show(why(found, moves), 0.5)
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS, restless.where = tuple({*restless.TOPICS, big.JOINTS, big.BODY, big.GAZE}), where
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000)  # noqa: E731
    begin, end = ms(given.begin), ms(given.to)
    end += 86_400_000 * (end < begin)
    found = sorted((row for file in files for row in restless.rows(file) if begin - 60_000 <= row[0] < end and (row[0] >= begin or row[1] != big.JOINTS)), key=lambda row: row[0])
    found = list(restless.by_start(found))
    moves, seconds, _ = big.measure(found)
    if not seconds:
        sys.exit("no body/joint_states in that time")
    show(why(found, moves), seconds / 3600)


if __name__ == "__main__":
    main()
