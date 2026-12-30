#!/usr/bin/env python3
"""One sentence in five that somebody says in this room is heard and has no word (hear-m2, #13270, 8227335901: 249 of 1,277 lines with 1.9 s of speech and more, 29 December). Where do the words go?

    python3 -B -I where_words_go.py [--from HH:MM] [--to HH:MM] [--least SECONDS] RUN...      no model, no word printed
    python3 -B -I where_words_go.py --test

Topics: hearing/turn, hearing/line; speaker/played, if it's there, for what the lamp said meanwhile.
Each line counts by its last final `hearing/line`, and by how long somebody spoke in it (`hearing/turn`: speaking and resumed), 1.9 s and more unless said otherwise. Without a word, the first that fits:
  couldn't be read       `words_unknown`: speech to text failed, or nobody read it
  emptied by the better  the first reading had words and the second, whole one none (`again: none`)
  lost at the end        a word was told while it was open (`hearing/line`'s words, or `words: true` of the turn), and none in the end
  never a word           none was ever told of it
What it can't tell: whether the sound of a "never a word" was sent at all. That stands in neither topic; a reader that says "nothing" and one that wasn't asked look the same here.
Then all such lines beside each other, by how loud (`over_room_db`), how sure the ears were of a person (`person_sure`), whose reading (`heard_by`), how long, and whether the lamp's own voice sounded while they spoke.
Set before any run: a place with half and more of the lines without a word is where to look first. Of "never a word", three in four and more under 6 dB over the room or under 50 of 100 sure: it's far off or no speech, and no mistake of ours by this.
And of the lines that are loud (14 dB and more) and surely a person (80 and more) at most 1 in 20 without a word; more, and words are lost that were there to be read. Fewer than 40 lines: no verdict."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
TOPICS = ("hearing/turn", "hearing/line", "speaker/played")
FAILED, EMPTIED, LOST, NEVER = PLACES = ("couldn't be read", "emptied by the better reader", "had a word while it was open, none at the end", "never a word")


def lines_of(rows, least=1.9):
    lines, turns, played = {}, [], []
    for _, topic, body in sorted((row for row in rows if row[1] in TOPICS), key=lambda row: row[0]):
        if topic == "speaker/played":
            if body.get("to", 0) > body.get("from", 0) and body.get("level", 1) > V.SOUNDS:
                played.append((body["from"], body["to"]))
            continue
        name = body.get("line")
        if not name:
            continue
        line = lines.setdefault(name, {"worded": False, "last": None, "speech": 0, "over": False})
        if topic == "hearing/turn":
            turns.append(body)
            line["worded"] |= bool(body.get("words"))
        elif body.get("final"):
            line["worded"] |= bool((body.get("words") or "").strip())
            line["last"] = body
        else:
            line["worded"] |= bool((body.get("words") or "").strip())
    at = 0
    for since, until, name, goes_on in V.spoken(turns):
        if goes_on:
            continue
        lines[name]["speech"] += (until - since) / 1e6
        while at < len(played) and played[at][1] < since - 60e6:
            at += 1
        for begins, ends in played[at:]:
            if begins >= until:
                break
            if ends > since:
                lines[name]["over"] = True
                break
    out = []
    for line in lines.values():
        last = line["last"]
        if not last or line["speech"] < least or last.get("opened", "person") != "person":
            continue
        sound = last.get("sound") or {}
        place = None if (last.get("words") or "").strip() else FAILED if last.get("words_unknown") else EMPTIED if last.get("again") == "none" else LOST if line["worded"] else NEVER
        out.append({"place": place, "db": sound.get("over_room_db"), "sure": last.get("person_sure"), "by": sound.get("heard_by"), "s": line["speech"], "over": line["over"]})
    return out


def tell(lines):
    without = [line for line in lines if line["place"]]
    counted = collections.Counter(line["place"] for line in without)
    print(f"{len(lines)} lines, {len(without)} without a word\n\n| where | lines |\n|---|---:|")
    for place in PLACES:
        print(f"| {place} | {counted[place]} |")
    within = lambda key, low, high: lambda line: line[key] is not None and low <= line[key] < high
    kinds = [("under 6 dB over the room", within("db", 0, 6)), ("6 to 13 dB", within("db", 6, 14)), ("14 dB and more", within("db", 14, 999)), ("no loudness told", lambda line: line["db"] is None),
             ("a person: under 50 of 100 sure", within("sure", 0, 50)), ("50 to 79", within("sure", 50, 80)), ("80 and more", within("sure", 80, 101)), ("not told", lambda line: line["sure"] is None),
             *((f"read by {by or 'nobody named'}", lambda line, by=by: line["by"] == by) for by in sorted({line["by"] for line in lines}, key=str)),
             ("speech under 4 s", within("s", 0, 4)), ("4 s and more", within("s", 4, 1e9)), ("the lamp's voice sounded meanwhile", lambda line: line["over"]), ("it didn't", lambda line: not line["over"])]
    print("\n| | lines | without a word | never a word | lost at the end |\n|---|---:|---:|---:|---:|")
    for name, fits in kinds:
        some = [line for line in lines if fits(line)]
        print(f"| {name} | {len(some)} | {sum(bool(line['place']) for line in some)} | {sum(line['place'] == NEVER for line in some)} | {sum(line['place'] == LOST for line in some)} |")
    clear = [line for line in lines if (line["db"] or 0) >= 14 and (line["sure"] or 0) >= 80]
    lost = sum(bool(line["place"]) for line in clear)
    never = [line for line in without if line["place"] == NEVER]
    weak = sum((line["db"] is not None and line["db"] < 6) or (line["sure"] is not None and line["sure"] < 50) for line in never)
    first = next((place for place in PLACES if counted[place] * 2 >= len(without) and without), None)
    says = (f"look first at: {first}" if first else "no place has half of them") if len(without) >= 40 else "no verdict on the places, fewer than 40"
    far = "no verdict, fewer than 40" if len(never) < 40 else "far off or no speech" if weak * 4 >= 3 * len(never) else "not by loudness or by who it was"
    loud = "no verdict, fewer than 40" if len(clear) < 40 else "held" if lost * 20 <= len(clear) else "missed: words that were there to be read"
    print(f"\n**{says}** · never a word: {weak} of {len(never)} soft or no person, **{far}** · loud and surely a person: {lost} of {len(clear)} without a word, bar 1 in 20: **{loud}**")
    return says, far, loud


def test():
    def one(name, at, words=None, seconds=3, early=None, db=20, sure=95, **final):
        us = at * 1_000_000
        turn = lambda state, s: (at + s, "hearing/turn", {"line": name, "state": state, "since_us": us + int(s * 1e6)})
        return [turn("speaking", 0), turn("pausing", seconds), *([(at + seconds, "hearing/line", {"line": name, "words": early, "final": False})] if early else []), turn("ended", seconds + 1),
                (at + seconds + 1, "hearing/line", {"line": name, "words": words, "final": True, "person_sure": sure, "sound": {"over_room_db": db, "heard_by": "nova"}, **final})]
    rows = [*one("a", 10, "secret words"), *one("b", 20), *one("c", 30, early="secret"), *one("d", 40, words_unknown=True), *one("e", 50, early="secret", again="none"), *one("f", 60, seconds=1), *one("g", 70, "typed", opened="typed"),
            (21, "speaker/played", {"from": 21_000_000, "to": 21_500_000, "level": 0.2}), (31, "speaker/played", {"from": 31_000_000, "to": 31_500_000, "level": 0.0})]
    got = lines_of(rows)
    assert [line["place"] for line in got] == [None, NEVER, LOST, FAILED, EMPTIED], got
    assert [line["over"] for line in got] == [False, True, False, False, False] and got[1]["s"] == 3, got
    some = lambda **many: lines_of([row for n, (words, how) in enumerate([pair for kind, (count, words, how) in many.items() for pair in [(words, how)] * count]) for row in one(f"l{n}", 100 + n * 10, words, **how)])
    assert tell(some(read=(95, "x", {}), lost=(5, None, {})))[2] == "held" and tell(some(read=(94, "x", {}), lost=(6, None, {})))[2].startswith("missed")
    assert tell(some(far=(30, None, {"db": 2}), near=(10, None, {})))[:2] == ("look first at: never a word", "far off or no speech")
    assert tell(some(far=(29, None, {"db": 2}), near=(11, None, {})))[1] == "not by loudness or by who it was"
    assert tell(some(noise=(30, None, {"sure": 10}), near=(10, None, {})))[1] == "far off or no speech"
    assert tell(some(few=(39, None, {})))[0].startswith("no verdict")
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00"), asks.add_argument("--least", type=float, default=1.9)
    asks.add_argument("--test", action="store_true"), asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.runs:
        asks.error("which records?")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    every = []
    for run in args.runs:
        rows = [row for row in V.rows(run) if row[1] in TOPICS and args.begins <= clock(row[0]) < args.ends]
        seen = collections.Counter(row[1] for row in rows)
        if not seen["hearing/turn"] or not seen["hearing/line"]:
            print(f"{os.path.basename(run.rstrip('/'))}: left out, hearing/turn {seen['hearing/turn']}, hearing/line {seen['hearing/line']}")
            continue
        if not seen["speaker/played"]:
            print(f"{os.path.basename(run.rstrip('/'))}: no speaker/played, so nothing says when the lamp's voice sounded")
        every += lines_of(rows, args.least)
    tell(every)


if __name__ == "__main__":
    main()
