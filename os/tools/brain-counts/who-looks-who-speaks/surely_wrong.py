#!/usr/bin/env python3
"""Where the world says whose words a line was: how often was that surely the wrong one? (Stage's ruling on #13165, 8192448988: beside "known in time" stands "it never names a wrong one".)
Nobody wrote down who spoke, so this can't say how often it was right. It counts only what can't be true, whoever spoke. From the bus's record; no model, nothing written, counts alone.

    python3 -B surely_wrong.py --from 08:02 [--to 14:53] [--day YYYY-MM-DD] FILE...
    python3 -B surely_wrong.py --test

FILE and topics as in `lost_where.py`. Of all lines with words, whomever they were for, on which a face was ever told:
- **the lamp's own voice**: `pai-mind` settled the line as the lamp's (`own`), and a face stands beside it at the end. Nobody in view said that.
- **two in one line**: the face told while it was said, or first, wasn't the one at the end. One of the two was wrong, and a program that went by the first has gone by it. The same person under another id,
  or under a number the world joined later, is one (`three_models.py`, `who`).
- **taken back**: a face was told, and at the end none. It may have been right; it stands apart and counts for nothing.

**With a second lamp in the room** (30 Dec) the table stands twice, with that lamp's lines and without (`other_lamp.py`), and the row goes by the second. And its lines are the one speaker who is known: nobody in view said them. So of
those that were said with a face in view, how many had a face beside them at the end? Each is surely wrong. Its own bar, from before any run: at most 1 in 10, from twenty such lines on ten occasions. It is a voice from beside the picture,
always alike and no person's, so a yes says little of people and a no says much.

**With `--played FOLDER`** (30 Dec, once for each list): the lines a list played aloud while somebody sat in view (`played_lines.py`). A loudspeaker said them and nobody in view, so the same count and the same bar go for them: at most 1 in 10
with a face beside them at the end, from twenty on ten occasions. An occasion is a case of the list: each has a sentence and a talk of its own, and by the minute it would hang on
the pauses of the player whether thirty of them are one or thirty (Look-up, 8209917462 on #13196); that number stands beside it. And on how many sittings and beside how many faces they fell: under three
sittings the verdict says that it was beside few people alone. Fewer than half of the plays found among the lines: no verdict, as the clocks may lie apart. Beside it how many had one at any moment. And the table without them, as they were nobody's to name. A voice from a loudspeaker isn't a person's behind the sofa, but the words are
new each time and somebody sits there who may be moving their lips.

**Bar, from before any run:** the first two together on at most 1 in 10 of the lines on which a face was told; under twenty such lines nothing is said. **It can show that the row is missed and never that it is
held:** a wrong name that nothing contradicts isn't seen."""
import argparse
import bisect
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost_where
import other_lamp
import played_lines
import three_models as day_of

ENOUGH, APART_MS, OCCASIONS, SITTINGS = 20, 60_000, 10, 3


def faces_told(names, since, until):
    """{line: [(ms, the id of the face said to say it, or None)]} from `signals.line`, each change once."""
    return lost_where.while_said(names, since, until, lambda line: line.get("face") if line.get("seen_by") == "face" else None)


def occasions(times, of=None):
    """How many separate times these are, a new one where none had come for a minute (the PM, 8202193815 on #13165). `of`: all those they are a part of. It's these that part the occasions, or a part has more of them than the whole (Reviewer 6,
    8206245801)."""
    here, count, last, mine = set(times), 0, None, set()
    for at in sorted(of if of is not None else times):
        count += last is None or at - last > APART_MS
        last = at
        if at in here:
            mine.add(count)
    return len(mine)


def count(rows, told):
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    worded, own, entries, day = {}, {}, {}, day_of.Day(rows)
    for at, topic, body in rows:
        if topic == day_of.LINE and body.get("final") and body.get("words"):
            worded.setdefault(body["line"], at)
        elif topic == day_of.VERDICT and body.get("settled", True):
            own[body["line"]] = body.get("said_to") == "own"
        elif topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                face = how[1] if how[0] == "face" else None
                if not entries.get(name) or entries[name][-1][1] != face:
                    entries.setdefault(name, []).append((at, face))
    found = {"named": 0, "own": 0, "two": 0, "back": 0}
    named, wrong = [], []
    for name, said_at in worded.items():
        every = [(at, face and day.who(face, at)) for at, face in [*told.get(name, ()), *entries.get(name, ())]]
        faces = {face for _, face in every if face}
        if not faces:
            continue
        # The entry in `happened` is the last word, where there is one.
        last = (entries.get(name) or told.get(name))[-1]
        last = last[1] and day.who(last[1], last[0])
        found["named"] += 1
        named.append(said_at)
        kind = "own" if own.get(name) and last else "two" if len(faces) > 1 else "back" if not last else None
        if kind:
            found[kind] += 1
        if kind in ("own", "two"):
            wrong.append(said_at)
    return {**found, "occasions": occasions(named), "wrong on": occasions(wrong, named)}


def of_the_other(rows, told, theirs=None):
    """Of the other lamp's lines, or of `theirs`, the times of those said with a face in view, and of those of them with a face beside them at the end."""
    theirs = other_lamp.lines(rows, day_of.LINE) if theirs is None else theirs
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day, looks, spans, last = day_of.Day(rows), [], {}, {name: [(at, face) for at, face in told.get(name, ())][-1:] for name in theirs}
    for at, topic, body in rows:
        if topic == day_of.FACES and body.get("faces"):
            looks.append(at)
        elif topic == day_of.LINE and body.get("final") and body.get("line") in theirs:
            spans.setdefault(body["line"], (body["start_us"], body["start_us"] + ((body.get("sound") or {}).get("for_ms") or 1000) * 1000))
        elif topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                if name in theirs:
                    last[name] = [(at, how[1] if how[0] == "face" else None)]
    if day.offset is None:
        return {}, []
    seen = {}
    for name, span in spans.items():
        begin, end = ((us + day.offset) / 1000 for us in span)
        if bisect.bisect_left(looks, begin) < bisect.bisect_right(looks, end):
            seen[name] = begin
    return seen, [name for name in seen if last[name] and last[name][0][1]]


def beside(rows, seen):
    """(sittings, faces) that the lines of `seen` fell on: a sitting ends with a minute in which no face was seen, and the faces are those in view as each line began, one person under several ids once."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day, looks = day_of.Day(rows), [(at, body["faces"]) for at, topic, body in rows if topic == day_of.FACES and body.get("faces")]
    times = [at for at, _ in looks]
    first = {name: bisect.bisect_left(times, at) for name, at in seen.items()}
    faces = {day.who(one["id"], times[n]) for n in first.values() for one in looks[n][1]}
    return occasions([times[n] for n in first.values()], times), len(faces)


def ever(rows, told, theirs):
    """Of `theirs`, those with a face beside them at any moment."""
    entries = {name for _, topic, body in rows if topic == day_of.WORLD and body for name, how in (body.get("said") or {}).items() if how[0] == "face"}
    return {name for name in theirs if name in entries or any(face for _, face in told.get(name, ()))}


def show_other(seen, wrong, whose="the other lamp's lines", cases=None, found=True, sat=None):
    """`seen`: {line: ms}. `cases`: {line: the list's case}, for a list's lines. `sat`: what `beside` says: thirty cases beside one person are one person still (Stage, 8210133221 on #13196)."""
    minutes = occasions(seen.values())
    many = minutes if cases is None else len({cases[name] for name in seen})
    few = len(seen) < ENOUGH or many < OCCASIONS
    verdict = "no verdict, fewer than half of the plays found" if not found else "too few" if few else "missed" if len(wrong) * 10 > len(seen) else "held, for this voice alone"
    if sat:
        verdict += f"; on {sat[0]} sittings, {sat[1]} faces" + (", so beside few people alone" if sat[0] < SITTINGS and verdict.startswith(("held", "missed")) else "")
    print(f"\n{whose} with a face in view: {len(seen)}, on {many} occasions{'' if cases is None else f' ({minutes} by the minute)'}; a face beside them at the end, surely wrong: {len(wrong)}: {verdict}")
    return verdict


def show(found):
    wrong = found["own"] + found["two"]
    print(f"""| of the lines on which a face was told | {found['named']} |
|---|---:|
| the lamp's own voice, and a face beside it at the end | {found['own']} |
| one face first and another at the end | {found['two']} |
| **surely wrong once** | **{wrong}** |
| … on how many occasions, a minute apart; of | {found['wrong on']}; {found['occasions']} |
| told and taken back, may have been right | {found['back']} |

""" + ("too few to say anything" if found["named"] < ENOUGH or found["occasions"] < OCCASIONS else "missed" if wrong * 10 > found["named"] else "not missed by what can be seen here; whether the names are right it doesn't say"))


def test():
    say = lambda **said: {"people": [{"track": "t1", "face": {"n": 1, "ids": ["f1", "f1b"]}}, {"track": "t2", "face": {"n": 2, "ids": ["f2"]}}], "said": said}
    rows = [(1, day_of.VERDICT, {"line": "x", "at_us": 1000}), (2, day_of.WORLD, say())]
    for n in range(1, 7):
        rows += [(10 * n, day_of.LINE, {"line": f"l{n}", "final": True, "words": "x", "start_us": 5}), (10 * n + 1, day_of.VERDICT, {"line": f"l{n}", "at_us": (10 * n + 1) * 1000, "said_to": "own" if n in (2, 6) else "lamp"})]
    end = ("face", "face 1")
    rows.append((90, day_of.WORLD, say(l1=end, l2=end, l3=end, l4=(None, None), l5=end, l6=(None, None))))
    rows.append((91, day_of.LINE, {"line": "l7", "final": True, "start_us": 5}))      # no words: not one of them
    # Right all along under two ids of one person · the lamp's own · another first · taken back · told at the end alone · its own, and no face at all.
    told = {"l1": [(8, None), (9, "f1b")], "l3": [(28, "f2"), (29, "f1")], "l4": [(39, "f1")], "l7": [(70, "f2")]}
    found = count(sorted(rows, key=lambda row: row[0]), told)
    assert found == {"named": 5, "own": 1, "two": 1, "back": 1, "occasions": 1, "wrong on": 1}, found
    assert [occasions(at) for at in ([], [0, 60_000, 120_000], [120_001, 0, 60_000])] == [0, 1, 2]
    assert (occasions([0, 120_000]), occasions([0, 120_000], [0, 50_000, 100_000, 120_000]), occasions([0, 500_000], [0, 50_000, 500_000])) == (2, 1, 2)
    show(found)
    show({"named": 20, "own": 1, "two": 1, "back": 0, "occasions": 12, "wrong on": 2})
    show({"named": 20, "own": 1, "two": 2, "back": 0, "occasions": 12, "wrong on": 2})
    # The other lamp, four times: nobody in view · a face in view and none beside it · one beside it at the end · one told as it was said and taken back.
    host, rows, told = 5_000_000, [(1_000, day_of.ACT, {"at_us": 1_000_000 - 5_000_000})], {"o3": [(300_500, "f1"), (302_500, None)]}
    for n in range(4):
        at = n * 100_000 + 10_000
        rows += [(at + 500, day_of.FACES, {"faces": [{"id": "f1", "ymin": .1, "ymax": .4, "yaw": 0}] if n else []}), (at + 2_000, day_of.LINE, {"line": f"o{n}", "final": True, "words": "Sorry, ask me again in a moment.", "start_us": at * 1000 - host, "sound": {"for_ms": 2_000}}),
                 (at + 2_100, day_of.WORLD, say(**{f"o{n}": end if n == 2 else (None, None)}))]
    seen, wrong = of_the_other(rows, told)
    assert (len(seen), len(wrong), occasions(seen.values())) == (3, 1, 3), (seen, wrong)
    assert of_the_other([row if row[1] != day_of.LINE else (*row[:2], {**row[2], "words": "What a day"}) for row in rows], told) == ({}, [])
    show_other(seen, wrong)
    far, near = ({n: n * apart for n in range(20)} for apart in (100_000, 50_000))
    assert [show_other(far, wrong) for wrong in ([1, 2], [1, 2, 3])] == ["held, for this voice alone", "missed"]
    assert [show_other(near, [1, 2, 3]), show_other(near, [1, 2, 3], cases={n: n for n in near}), show_other(near, [1, 2, 3], cases={n: n // 3 for n in near}), show_other(near, [], cases={n: n for n in near}, found=False)] == [
        "too few", "missed", "too few", "no verdict, fewer than half of the plays found"]
    each = {n: n for n in near}
    assert [show_other(near, [], cases=each, sat=sat) for sat in ((2, 2), (3, 4))] == ["held, for this voice alone; on 2 sittings, 2 faces, so beside few people alone", "held, for this voice alone; on 3 sittings, 4 faces"]
    # One person under two ids stays through two lines; another comes when a minute was empty; the last look of the record has no line.
    look = lambda at, name: (at, day_of.FACES, {"faces": [{"id": name, "ymin": .1, "ymax": .4, "yaw": 0}]})
    rows = [(0, day_of.ACT, {"at_us": 0}), (1, day_of.WORLD, say()), *(look(n * 1_000, "f1" if n < 45 else "f1b") for n in range(1, 90)), look(160_000, "f2"), look(400_000, "f3")]
    assert (beside(rows, {"a": 2_000, "b": 80_000}), beside(rows, {"a": 2_000, "b": 80_000, "c": 159_500}), beside(rows, {})) == ((1, 1), (2, 2), (0, 0)), beside(rows, {"a": 2_000, "b": 80_000, "c": 159_500})
    # Played aloud beside somebody: the line of the list, one with somebody's own words in it, a typed one, a person's own, and one heard a minute later.
    said = "Hey Lamp, how far is the moon from here?"
    heard = [("p1", 2_000, "Hey Lamp how far is the moon from here"), ("p2", 102_000, "Hey Lamp how far is no I told them Tuesday would be fine"), ("p3", 202_000, said), ("p4", 302_000, "Shall we have lunch?"), ("p5", 460_000, said)]
    rows = [(at, day_of.LINE, {"line": name, "final": True, "words": words}) for name, at, words in heard] + [(203_000, day_of.VERDICT, {"line": "p3", "called": {"why": "typed"}})]
    played = [(n * 100_000, played_lines.split(said), f"c{n}") for n in range(5)]
    assert played_lines.lines(rows, played, day_of.LINE, day_of.VERDICT) == {"p1": "c0"}
    # One line a play: what a person says behind it in words that are half the same stays theirs.
    rows = [(at, day_of.LINE, {"line": name, "final": True, "words": words}) for name, at, words in (("w1", 3_000, "What's the weather like today?"), ("w2", 20_000, "What's the lamp like?"))]
    for order in (rows, rows[::-1]):
        assert played_lines.lines(order, [(0, played_lines.split("Hey Lamp, what's the weather like today?"), "c")], day_of.LINE, day_of.VERDICT) == {"w1": "c"}
    assert ever([(1, day_of.WORLD, say(p1=end, p2=(None, None)))], {"p3": [(1, None)], "p4": [(1, "f1"), (2, None)]}, {"p1", "p2", "p3", "p4"}) == {"p1", "p4"}
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("--played", action="append", default=[], metavar="FOLDER")
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    told = faces_told(asked.files, since, until)
    show(count(rows, told))
    if theirs := other_lamp.lines(rows, day_of.LINE):
        print(f"\n## Without the other lamp's {len(theirs)} lines\n")
        show(count(other_lamp.without(rows, day_of.LINE), told))
        show_other(*of_the_other(rows, told))
    if asked.played:
        played = [one for one in played_lines.plays(asked.played) if since <= one[0] <= until]
        theirs = played_lines.lines(rows, played, day_of.LINE, day_of.VERDICT)
        print(f"\n## Without the {len(theirs)} lines that a list played, of {len(played)} plays\n")
        show(count([row for row in rows if not (row[1] == day_of.LINE and row[2] and row[2].get("line") in theirs)], told))
        seen, wrong = of_the_other(rows, told, theirs)
        show_other(seen, wrong, whose="a list's lines, played aloud,", cases=theirs, found=2 * len(theirs) >= len(played), sat=beside(rows, seen))
        print(f"with a face beside them at any moment: {len(ever(rows, told, theirs))} of {len(theirs)}")


if __name__ == "__main__":
    main()
