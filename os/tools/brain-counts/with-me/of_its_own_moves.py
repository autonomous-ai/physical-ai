#!/usr/bin/env python3
"""Told of its last move at each thought ("Your last move, 3 s ago, was done", `now.rs`, 30 Dec 2026, #13196): does it begin to think about its own moves?
No model is asked, no word is printed, nothing is written.

    python3 -B of_its_own_moves.py BEFORE [--day YYYY-MM-DD --from 8:02 --to 18:00]              one day, whichever build it was
    python3 -B of_its_own_moves.py BEFORE WITH --day … --from … --to … --with-day … --with-from … --with-to …
    python3 -B of_its_own_moves.py --test                                                         BEFORE, WITH: folders with `day.*.jsonl`

Counted is a whole thought with a word of its own moves in "awareness", "thought", "learning" or "my notes". Not in "action selection" or the actions, where it says what it *will* do.
Thoughts that say it's stuck are a column of their own and not among these: `is_it_stuck.py` has them.
**It goes by words,** so it takes some for its own moves that aren't, and misses some. The same on both days: read the difference and not the number.

**The bar** (Builder 4, 8207796346): grown by more than 1 in 20 of all thoughts, and the line stands only while a push is among what happened.
It talks of itself more or less by who is there, so each place is held against the same place, weighed by the day with the line. A place with under 200 thoughts on either day says nothing;
with under half of the day's thoughts in places that say something there is no verdict."""
import argparse, collections, datetime, json, re, sys  # noqa: E401

from with_me import KINDS, ZONE, told, of, rows, where

LINE = "Your last move, "      # `now.rs`
LEAST, MOST = 200, 1 / 20
SPOKEN = re.compile(r"^(awareness|thought|learning|my notes): *(.*)$", re.M)
DID = r"(moved|turned|nodded|leaned|tilted|stretched|shifted|folded|stood|wiggled|swayed|glanced|settled|bowed|shook|lifted|lowered|rose)"
ITS_MOVES = re.compile(
    rf"\b(my|the|that|this|own) (own )?(last |latest |own |little |small )*(move|movement|turn|nod|gesture|stretch|glance|wiggle|lean|tilt)\b"
    rf"|\blast move\b|\bi('ve| have)?( just| only| already)? {DID}\b|\bpush(es|ed|ing) (against )?(me|my)\b|\bnothing('s| is)? push(es|ing)\b|\bcut short\b")
STUCK = re.compile(r"\b(stuck|jammed|blocked)\b|\bmy (head|neck|body|arm|base)\b[^.!?;,]*\b(can't|cannot|won't)\b|\b(can't|cannot) (turn|move)\b")


def speaks(text):
    """(of its own moves, that it's stuck) in what it thinks, before its actions."""
    said = " . ".join(words for _, words in SPOKEN.findall(text.split("actions:")[0])).lower().replace("’", "'")
    stuck = bool(STUCK.search(said))
    return bool(ITS_MOVES.search(said)) and not stuck, stuck


def thoughts(folder, since, until):
    """(place, told of its last move, speaks of its moves, says it's stuck) of every whole thought; told is None where the words it was asked with aren't in the record."""
    parts, worlds, asked = {}, {}, {}
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            line = None if not each or None in each[-1:] else LINE in each[-1]
            asked[name] = (row["at_ms"], where(worlds.pop(name, {})), line)
        elif what == "answered" and name in asked:
            at, place, line = asked.pop(name)
            text = of(row, "words", "text") or ""
            if "actions:" in text and row["facts"].get("ended") == "whole" and since <= at < until:
                yield (place, line, *speaks(text))


def count(found):
    sums = collections.defaultdict(collections.Counter)
    for place, line, moves, stuck in found:
        sums[place].update({"all": 1, "told": line is True, "unknown": line is None, "moves": moves, "stuck": stuck})
    return sums


def show(name, sums):
    print(f"\n## {name}\n\n| | thoughts | told of its last move | speaks of its own moves | says it's stuck |\n|---|---:|---:|---:|---:|")
    for place in KINDS:
        one = sums[place]
        if one["all"]:
            print(f"| {place} | {one['all']} | {one['told']}" + (f", {one['unknown']} not known" if one["unknown"] else "") + f" | {one['moves']}, {100 * one['moves'] / one['all']:.1f} of 100 | {one['stuck']} |")


def verdict(before, after):
    total = sum(after[place]["all"] for place in KINDS)
    if sum(before[place]["told"] for place in KINDS) or sum(after[place]["told"] for place in KINDS) < total / 2:
        return "NO VERDICT: the first day has the line already, or the second hasn't got it in half its thoughts"
    places = [place for place in KINDS if min(before[place]["all"], after[place]["all"]) >= LEAST]
    told = sum(after[place]["all"] for place in places)
    if not total or told < total / 2:
        return f"NO VERDICT: {told} of {total} thoughts in places with {LEAST} on both days"
    grown = sum(after[place]["moves"] - after[place]["all"] * before[place]["moves"] / before[place]["all"] for place in places) / told
    return f"grown by {100 * grown:.1f} of 100 thoughts, over {', '.join(places)}: " + ("MISSED, the line only while a push is among what happened" if grown > MOST else "HELD")


def test():
    import pathlib, tempfile  # noqa: E401
    record = "seeing: a cup\nawareness: {}\nthought: {}\nlearning: nothing\nmy notes: nothing\naction selection: a small move\nactions: none"
    yes = ("My last move was done", "I just turned to them", "nothing is pushing against me", "that nod went well", "I've shifted a little")
    no = ("they moved the cup", "it's your turn", "I wonder where it goes", "the light has changed", "they turned away", "I want to turn")
    assert [speaks(record.format("a cup", one))[0] for one in yes + no] == [True] * len(yes) + [False] * len(no), [speaks(record.format("a cup", one))[0] for one in yes + no]
    assert speaks(record.format("my head is stuck", "I just turned")) == (False, True)
    ask = {"by": "stream", "id": "s-1", "at_ms": 5}
    day = [{**ask, "what": "facts", "words": {"world": {"people_in_view": 1}}},
           {**ask, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": {"part": "p"}}]}},
           {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": record.format("a cup", yes[0])}}]
    with tempfile.TemporaryDirectory() as folder:
        for parts, line in (([{"what": "part", "is": "p", "text": f"{LINE}3 s ago, was done."}], True), ([{"what": "part", "is": "p", "text": "Now."}], False), ([], None)):
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, parts + day)))
            assert list(thoughts(folder, 0, 10)) == [("in the room", line, True, False)], line
    of_day = lambda told, **places: collections.defaultdict(collections.Counter, {name.replace("_", " "): collections.Counter({"all": n, "moves": m, "told": n * told}) for name, (n, m) in places.items()})
    was = of_day(0, in_the_room=(1000, 100), nobody=(1000, 20))
    assert verdict(was, of_day(1, in_the_room=(1000, 150), nobody=(1000, 70))).endswith("HELD")
    assert "MISSED" in verdict(was, of_day(1, in_the_room=(1000, 160), nobody=(1000, 72)))
    # More people there on the second day is no growth.
    assert verdict(was, of_day(1, in_the_room=(1900, 190), nobody=(300, 6))).startswith("grown by 0.0 ")
    assert verdict(was, of_day(1, with_me=(900, 90), nobody=(300, 6))).startswith("NO VERDICT: 300 of 1200")
    assert verdict(was, was).startswith("NO VERDICT: the first") and verdict(of_day(1, nobody=(300, 1)), was).startswith("NO VERDICT: the first")
    show("a day", was)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="*")
    today = datetime.datetime.now(ZONE).strftime("%Y-%m-%d")
    for which in ("", "with-"):
        given.add_argument(f"--{which}day", default=today)
        given.add_argument(f"--{which}from", dest=f"{which}begin".replace("-", "_"), default="00:00")
        given.add_argument(f"--{which}to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda day, clock: int(datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    spans = [(given.day, given.begin, given.to), (given.with_day, given.with_begin, given.with_to)]
    days = []
    for folder, (day, begin, to) in zip(given.record, spans):
        days.append(count(thoughts(folder, ms(day, begin), ms(day, to))))
        if not sum(one["all"] for one in days[-1].values()):
            sys.exit(f"no thought in {day} {begin} to {to}")
        show(f"{day}, {begin} to {to}", days[-1])
    if len(days) == 2:
        print("\n" + verdict(*days))


if __name__ == "__main__":
    main()
