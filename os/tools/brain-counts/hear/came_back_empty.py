#!/usr/bin/env python3
"""came_back_empty.py --span HH:MM-HH:MM [--span ...] DAY... : a long line that comes back without a word: read and nothing found, or not read? Was its name in it? And is it the lamp's own voice that does it?

DAY: a day in one file or a folder with bus.jsonl[.gz], {"t", "at", "b"} a line. Topics: hearing/line speaker/played name/heard call/verdict. Each span is counted by itself, as the lamp's clock begins anew
with its power (29 December, 10:04 to 10:11): give one for each stretch between two starts.

Counted are lines of LONG_MS of speech and more, by whether the lamp's own voice sounded as they began or in the second before (most open in its pauses; it falls silent soon after, so its share of a long line is small whoever spoke), and by how loud they were over the room. What became of each, by the newest that was told:
  words            it has some
  parted           it has none, but another line that lies over half of it and more has: a voice cut out of a longer line, read there
  not read         `words_unknown`: the reader failed
  empty            it was read, and nothing was found
"Its name" is the surest hearing of it (`name/heard`, or the verdict's `score`) while the line lasted. Beside it how sure the ears were of a person.

Bars, set before it saw a day, over 10 lines on each side and more: if empty ones are at least twice as often over its own voice as beside it, at the same loudness, its own voice does it, and the place to look
is what the reader is given. If they are as often, or less, it does nothing, and the reader has no words for them, as for a language it doesn't know. Between: NOT TO BE SAID. No model; prints no word."""
import argparse, bisect, collections, datetime, os, sys, tempfile, json

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_broke_in import lines_of

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LONG_MS, AT_FIRST_US, BEFORE_US, LEVEL, FEW = 2_000, 300_000, 1_000_000, 0.02, 10
LOUD = (("under 8 dB", -99, 8), ("8 to 14 dB", 8, 15), ("15 dB and more", 15, 999), ("not told", None, None))
WHAT = ("words", "parted", "not read", "empty")


def covered(spans, starts, since, to):
    """How much of `since` to `to` lies in `spans`, which are sorted."""
    near = spans[max(0, bisect.bisect_left(starts, since) - 3):bisect.bisect_left(starts, to)]
    return sum(max(0, min(end, to) - max(begin, since)) for begin, end in near)


def count(rows):
    lines, played, names, scores = {}, [], [], {}
    for at, topic, body in rows:
        if topic == "hearing/line" and body.get("final") and body.get("start_us"):
            sound = body.get("sound") or {}
            one = lines.setdefault(body["line"], dict(at=at, ms=0, sure=None, db=None))
            one.update(since=body["start_us"], ms=sound.get("for_ms") or one["ms"], words=bool(body.get("words")), unknown=bool(body.get("words_unknown")), again=body.get("again") or one.get("again"),
                       sure=one["sure"] if body.get("person_sure") is None else body["person_sure"], db=one["db"] if sound.get("over_room_db") is None else sound["over_room_db"])
        elif topic == "speaker/played" and (body.get("level") or 0) > LEVEL and body.get("end_us", 0) > body.get("start_us", 0):
            played.append((body["start_us"], body["end_us"]))
        elif topic == "name/heard":
            names.append((at - body.get("ago_ms", 0), body["score"]))
        elif topic == "call/verdict" and body.get("line") and body.get("score") is not None:
            scores[body["line"]] = max(scores.get(body["line"], 0), body["score"])
    played.sort()
    starts = [since for since, _ in played]
    read = [(one["since"], one["since"] + one["ms"] * 1_000, name) for name, one in lines.items() if one["words"]]
    out = []
    for name, one in lines.items():
        if one["ms"] < LONG_MS:
            continue
        since, to = one["since"], one["since"] + one["ms"] * 1_000
        what = "words" if one["words"] else "not read" if one["unknown"] else "empty"
        if what != "words" and any(other != name and min(end, to) - max(begin, since) >= (to - since) / 2 for begin, end, other in read):
            what = "parted"
        # `name/heard` is laid on the wall's clock: the line was told over a little behind its end.
        near = [score for at, score in names if one["at"] - one["ms"] - 2_500 <= at <= one["at"]]
        out.append(dict(at=one["at"], ms=one["ms"], db=one["db"], sure=one["sure"], what=what, again=one["again"], over=covered(played, starts, since - BEFORE_US, since + AT_FIRST_US) >= AT_FIRST_US / 5, own=covered(played, starts, since, to) / (to - since), name=max([scores.get(name, 0), *near])))
    return out


def tell(found):
    print(f"{len(found)} lines of {LONG_MS / 1000:.0f} s of speech and more")
    print("\n| over the room | the lamp's own voice | lines | " + " | ".join(WHAT) + " | empty, of 100 |\n|---|---|---:|" + "---:|" * (len(WHAT) + 1))
    share = {}
    for loud, low, high in LOUD:
        for own in (True, False):
            some = [one for one in found if one["over"] == own and (one["db"] is None if low is None else one["db"] is not None and low <= one["db"] < high)]
            of = collections.Counter(one["what"] for one in some)
            share[loud, own] = (of["empty"], len(some))
            print(f"| {loud} | {'sounds as it began' if own else 'silent'} | {len(some)} | " + " | ".join(str(of[what]) for what in WHAT) + f" | {100 * of['empty'] / len(some):.0f} |" if some else f"| {loud} | {'sounds as it began' if own else 'silent'} | 0 | " + "– | " * (len(WHAT) + 1))
    for loud, low, _ in LOUD:
        if low is None:
            continue
        (its, over), (other, beside) = share[loud, True], share[loud, False]
        if over < FEW or beside < FEW:
            says = f"NOT TO BE SAID: {over} and {beside} lines"
        elif its / over >= 2 * other / beside and its >= 3:
            says = "ITS OWN VOICE DOES IT"
        elif its / over <= 1.2 * other / beside:
            says = "ITS OWN VOICE DOES NOTHING"
        else:
            says = "NOT TO BE SAID: between the two"
        print(f"{loud}: {says}")
    empty = [one for one in found if one["what"] in ("empty", "not read")]
    print("\nof the empty and the unread: a person by the ears, 80 and more, " + f"{sum((one['sure'] or 0) >= 80 for one in empty)} of {len(empty)}; its name heard at 0.5 and more {sum(one['name'] >= 0.5 for one in empty)}, at 0.3 to 0.5 {sum(0.3 <= one['name'] < 0.5 for one in empty)}")
    print("their second reading: " + (", ".join(f"{again or 'none told'} {n}" for again, n in collections.Counter(one["again"] for one in empty).most_common()) or "–"))
    print("\nthose that began over the lamp's own voice:\n| when | s | dB | what | a person | its name | second reading | its own voice in it, of 100 |\n|---|---:|---:|---|---:|---:|---|---:|")
    show = lambda value: "–" if value is None else value
    for one in sorted((one for one in empty if one["over"]), key=lambda one: one["at"])[:60]:
        print(f"| {datetime.datetime.fromtimestamp(one['at'] / 1000, ZONE):%H:%M:%S} | {one['ms'] / 1000:.1f} | {show(one['db'])} | {one['what']} | {show(one['sure'])} | {one['name']:.2f} | {show(one['again'])} | {100 * one['own']:.0f} |")


def test():
    WALL, S = 1_798_000_000_000, 1_000_000
    rows = []
    put = lambda at, topic, **body: rows.append((WALL + round(at * 1000), topic, body))

    def line(name, since, long, words=None, db=17, **more):
        put(since + long + 0.5, "hearing/line", line=name, final=True, start_us=round(since * S), words=words, person_sure=99, sound=dict(for_ms=round(long * 1000), over_room_db=db), **more)
    # Its own voice sounds from 0 to 400 s. In it 12 lines, 6 empty; beside it 12, 1 empty.
    for n in range(4_000):
        put(n / 10, "speaker/played", start_us=n * 100_000, end_us=(n + 1) * 100_000, level=0.3)
    for n in range(12):
        line(f"own{n}", 10 + 20 * n, 3, words=None if n < 6 else "x")
        line(f"beside{n}", 500 + 20 * n, 3, words=None if n < 1 else "x")
    # It falls silent 0.4 s into a line of 6 s: that one began over it all the same.
    for n in range(4):
        put(900 + n / 10, "speaker/played", start_us=9_000 * 100_000 + n * 100_000, end_us=9_000 * 100_000 + (n + 1) * 100_000, level=0.3)
    line("falls-silent", 900, 6, words="x")
    line("in-its-pause", 900.9, 6, words="x")
    put(12, "name/heard", hearing=1, score=0.62, ago_ms=300)
    line("failed", 300, 3, words_unknown=True)
    line("cut", 320, 3)
    line("read-there", 320.5, 2.4, words="x")
    line("short", 340, 1)
    line("later", 360, 3, again="coming")
    line("later", 360, 3, words="x", again="better")
    found = count(rows)
    of = lambda own: collections.Counter(one["what"] for one in found if one["over"] == own)
    assert of(True) == {"empty": 6, "words": 10, "not read": 1, "parted": 1} and of(False) == {"words": 11, "empty": 1}, (of(True), of(False))
    assert sorted(one["name"] for one in found)[-2:] == [0, 0.62]
    tell(found)
    print("OK")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--span", action="append", required=True)
    asks.add_argument("days", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    rows = {span: [] for span in args.span}
    seen = collections.Counter()
    for day in args.days:
        for row in lines_of(day, "bus.jsonl"):
            if row["t"] in ("hearing/line", "speaker/played", "name/heard", "call/verdict") and isinstance(row["b"], dict):
                seen[row["t"]] += 1
                for span, some in rows.items():
                    if span.split("-")[0] <= clock(row["at"]) < span.split("-")[1]:
                        some.append((row["at"], row["t"], row["b"]))
    print("in it: " + ", ".join(f"{topic} {seen[topic]}" for topic in ("hearing/line", "speaker/played", "name/heard", "call/verdict")))
    if not seen["hearing/line"] or not seen["speaker/played"]:
        sys.exit("without hearing/line and speaker/played nothing can be said")
    if not seen["name/heard"]:
        print("no name/heard: its name goes by the verdict's score alone")
    tell([one for some in rows.values() for one in count(some)])


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
