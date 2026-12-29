#!/usr/bin/env python3
"""If the thinking is asked whether it wants to do something only where there is something new since it was last asked: how often is that, and how many of its moves are left?
It depends on what counts as new. No model is asked, no word is printed, nothing is written.

    python3 -B what_is_new.py RECORD [--from 10:07] [--to 18:17] [--day YYYY-MM-DD]        RECORD: the folder with `day.*.jsonl`
    python3 -B what_is_new.py --test

Each thought of the day with the `world/state` it was worded from. New is what stands in `happened` beyond the entries of the thought before, and a change it is told of in its picture:
- *somebody*: they came, went, were known, turned to it or away, came near, touched it, called it, laughed, raised a hand, a talk with it began or ended, or a line was for it
- *a line between others*: each sentence that wasn't for it, or of which nobody knew yet
- *a face*: one came into view or was gone, no more
- *itself*: how an act of its own ended, or what it said
- *the room*: air, a sudden sound, quiet or busy, a mute, the slide, a sign, a job
- *the picture*: "different there now"
**The ways** put these together, the PM's list of 28 December, 20:57, first as it stands and then with one kind after the other taken out.

**Really, by its own words,** the first row: since the calm build (`weigh.rs`) a step that isn't asked is told so, "You have weighed all that came", and the program takes its moves out
of the answer. This row counts the steps told nothing of the kind, and the moves in their answers alone; what it wants to say stays in either. A day of an older build doesn't have the row.
All other rows are reckoned, from every answer as the model wrote it: of a calm build's day they say nothing about its moves.

**How to read them:** a move is counted as left where its thought had something new. So it is what would be left if it said yes as often as it does today and nothing were put off.
Asked less often, a wish may wait and come with the next question: then more are left than stand here. It is a floor, no forecast.
**What it is held against,** the PM's bars: at most 12 moves an hour with nobody there or with others there; with somebody with it 9 of 10 of today's moves and talks where something did happen."""
import argparse, collections, datetime, json, re, sys  # noqa: E401

from with_me import KINDS, MOVES, ZONE, told, of, rows, where, wishes  # noqa: F401

SOMEBODY = set("arrived left paused known facing facing_away near moved_back touch hand_on hand_off called faced_line laughed hand_raised conversation conversation_over talking talking_over".split())
FACE, ITSELF = {"face_came", "face_gone"}, {"outcome", "said"}
WAYS = {"every thought, as today": None, "the list as it stands": {"somebody", "a line between others", "a face", "itself", "the room", "the picture"}}
for gone in ("a face", "itself", "a line between others", "the picture"):
    WAYS[f"… without {gone}"] = set(list(WAYS.values())[-1]) - {gone}


# As Quiet 2 built it (`weigh.rs`, 9ce4adb086): none of these three, but while the world says that nobody is there each sentence counts.
BUILT, WAYS_BUILT = "as built, 28 December, 21:33", {"somebody", "the room", "the picture"}
WAYS[BUILT] = WAYS_BUILT
# As mended (07e9fb5640): there a sentence counts only while the world doesn't call the room busy.
MENDED = "as mended, 28 December, 22:28"
WAYS[MENDED] = WAYS_BUILT

REALLY, THINKS, UNKNOWN = "**really, by its own words**", "it only thinks", "its words aren't in the record"
WEIGHED = "You have weighed all that came"      # `WEIGHED` in `weigh.rs`
BESIDE = {"nobody is there, says the world", "and the room is busy", THINKS, UNKNOWN}


def kind_of(entry):
    kind = entry.get("kind")
    if kind in ("heard", "judged"):
        return "somebody" if entry.get("to_the_lamp") is True else "a line between others"
    return "somebody" if kind in SOMEBODY else "a face" if kind in FACE else "itself" if kind in ITSELF else "the room"


def changes(question):
    """The pictures it is told are different now, by what is different: as long ago as they are, each is one."""
    return set(re.findall(r'you looked where .*? different there now: "(.*?)"', question))


def thoughts(folder, since, until):
    """(ms, where people were, what was new, what it wished) of every whole thought."""
    parts, worlds, asked, last_n, seen, for_it = {}, {}, {}, None, set(), set()
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            world, new = worlds.pop(name, {}), set()
            entries = []
            for entry in of(world, "happened", "entries") or []:
                text = parts.get(entry.get("part")) if "part" in entry else json.dumps(entry)
                if text:
                    entries.append(json.loads(text))
            newest = max((entry.get("n", 0) for entry in entries), default=last_n or 0)
            if last_n is not None and newest >= last_n:     # a world that began anew has nothing new by its numbers
                new |= {kind_of(entry) for entry in entries if entry.get("n", 0) > last_n}
                # A line known already, of which it is known only now that it was for the lamp.
                if any(entry.get("to_the_lamp") is True and entry.get("n") not in for_it for entry in entries):
                    new.add("somebody")
            for_it = {entry.get("n") for entry in entries if entry.get("to_the_lamp") is True}
            messages = of(row, "words", "messages") or []
            question = told(messages[-1].get("content"), parts) if messages else None
            now = changes(question or "")
            if question is None:
                new.add(UNKNOWN)
            elif WEIGHED in question:
                new.add(THINKS)
            if now - seen:
                new.add("the picture")
            last_n, seen = newest, now
            # As `View::nobody_here` has it: nobody at the lamp, and nobody in view either. Until 02:45 on 29 December the second half was missing here,
            # and "nobody is there" was counted in two thirds of a day among people.
            if of(world, "here", "someone") is False and not (world.get("people_in_view") or 0):
                new.add("nobody is there, says the world")
                if of(world, "room") == "busy":
                    new.add("and the room is busy")
            asked[name] = (row["at_ms"], where(world), new)
        elif what == "answered" and name in asked:
            at, place, new = asked.pop(name)
            wished = wishes(of(row, "words", "text"))
            if wished is not None and row["facts"].get("ended") == "whole" and since <= at < until:
                yield at, place, new, wished


def count(found):
    hours, sums, kinds, last = collections.Counter(), collections.Counter(), collections.Counter(), None
    for at, place, new, wished in found:
        if last and at - last[0] < 20_000:
            hours[last[1]] += (at - last[0]) / 3_600_000
        last = (at, place)
        move, talk = any(one in MOVES for one in wished), any(one in ("talk", "when they turn to me") for one in wished)
        alone = "nobody is there, says the world" in new
        sums["alone", place] += alone
        busy = "and the room is busy" in new
        sums["busy", place] += busy
        sums[UNKNOWN] += UNKNOWN in new
        sums[THINKS] += THINKS in new
        really = not new & {THINKS, UNKNOWN}
        sums[REALLY, place, "asked"] += really
        sums[REALLY, place, "move"] += really and move
        sums[REALLY, place, "talk"] += talk
        for kind in new - BESIDE or {"nothing"}:
            kinds[place, kind] += 1
            kinds[place, kind, "move"] += move
        for way, counts in WAYS.items():
            if counts is None or new & counts or (way == BUILT or way == MENDED and not busy) and alone and "a line between others" in new:
                sums[way, place, "asked"] += 1
                sums[way, place, "move"] += move
                sums[way, place, "talk"] += talk
    return hours, sums, kinds


def show(found):
    hours, sums, kinds = count(found)
    for place in KINDS:
        if not hours[place]:
            continue
        h = hours[place]
        print(f"\n## {place}: {60 * h:.0f} min\n\n| it is asked for | times an hour | moves left, an hour | talks left, an hour |\n|---|---:|---:|---:|")
        for way in ([REALLY] if sums[THINKS] else []) + list(WAYS):
            print(f"| {way} | {sums[way, place, 'asked'] / h:.0f} | {sums[way, place, 'move'] / h:.0f} | {sums[way, place, 'talk'] / h:.1f} |")
        print(f"\nOf its {sums[list(WAYS)[0], place, 'asked']} thoughts {sums['alone', place]} came while the world said that nobody is there, {sums['busy', place]} of these in a busy room.")
        its = {kind: n for (one, kind, *more), n in kinds.items() if one == place and not more}
        print("\nNew, of its thoughts, and with a move of 100: " + " · ".join(f"{kind} {n} ({100 * kinds[place, kind, 'move'] / n:.0f})" for kind, n in sorted(its.items(), key=lambda one: -one[1])))

    if sums[UNKNOWN]:
        print(f"\n{sums[UNKNOWN]} thoughts whose words aren't in the record: in no \"really\".")


def test():
    assert [kind_of(one) for one in ({"kind": "heard", "to_the_lamp": True}, {"kind": "heard"}, {"kind": "outcome"}, {"kind": "arrived"}, {"kind": "face_gone"}, {"kind": "air"})] == \
        ["somebody", "a line between others", "itself", "somebody", "a face", "the room"]
    assert changes('- 5 s ago, you looked where the cup is: different there now: "a cup"\n') == {"a cup"} and list(WAYS)[-3] == "… without the picture" and WAYS["… without the picture"] == {"somebody", "the room"}
    import pathlib, tempfile  # noqa: E401
    day = [{"what": "part", "is": "p", "text": json.dumps({"n": 1, "kind": "heard"})}, {"what": "part", "is": "q", "text": json.dumps({"n": 2, "kind": "outcome"})}]
    for n, (entries, act) in enumerate(((["p"], ""), (["p", "q"], "\n- act: nod"), (["p", "q"], "\n- look: left"))):
        ask = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 * n}
        day += [{**ask, "what": "facts", "words": {"world": {"people_in_view": 1, "happened": {"entries": [{"part": part} for part in entries]}}}},
                {**ask, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": "Now."}]}},
                {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: x\nactions:" + (act or " none")}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = list(thoughts(folder, 0, 10_000))
    assert [(new, wished) for _, _, new, wished in found] == [(set(), []), ({"itself"}, ["act"]), (set(), ["look"])], found
    _, sums, _ = count(found)
    assert (sums["every thought, as today", "in the room", "move"], sums["the list as it stands", "in the room", "move"], sums["… without itself", "in the room", "move"]) == (2, 1, 0)
    talk = [(0, "in the room", {"a line between others", "nobody is there, says the world"}, ["act"]), (1_000, "in the room", {"a line between others"}, ["act"])]
    assert count(talk)[1][BUILT, "in the room", "asked"] == 1 and count(talk)[1]["alone", "in the room"] == 1
    talk[0][2].add("and the room is busy")
    assert count(talk)[1][BUILT, "in the room", "asked"] == 1 and count(talk)[1][MENDED, "in the room", "asked"] == 0
    show(found)
    calm = [(0, "in the room", {THINKS}, ["act"]), (1_000, "in the room", {"somebody"}, ["act", "talk"]), (2_000, "in the room", {THINKS, "itself"}, ["look", "talk"]), (3_000, "in the room", {UNKNOWN}, ["act"])]
    _, sums, kinds = count(calm)
    assert [sums[REALLY, "in the room", one] for one in ("asked", "move", "talk")] == [1, 1, 2] and sums[THINKS] == 2 and sums[UNKNOWN] == 1
    assert kinds["in the room", "nothing"] == 2 and ("in the room", THINKS) not in kinds
    show(calm)
    weighed = re.search(r'pub const WEIGHED: &str = "([^"]*)', source.read_text()) if (source := pathlib.Path(__file__).resolve().parents[3] / "crates/thought/src/weigh.rs").is_file() else None
    assert weighed is None or weighed[1].startswith(WEIGHED)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="10:07")
    given.add_argument("--to", default="18:17")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    found = list(thoughts(given.record, ms(given.begin), ms(given.to)))
    if not found:
        sys.exit("no thought in that time")
    print(f"{len(found)} whole thoughts")
    return show(found)


if __name__ == "__main__":
    main()
