#!/usr/bin/env python3
"""Of the lines that were said to the lamp by somebody in view it knew whose words they were in 4 of about 20 (29 Dec, `callers.py`; Stage's 8187396405 on #13122). Where was each of the others lost?
From the bus's record, by `three_models.py`'s reading; no model is asked, nothing is written down. No word, name, id or number of anybody is printed: a clock, seconds, loudness, counts.

    python3 -B lost_where.py --from 08:02 [--to 14:53] [--day YYYY-MM-DD] FILE...
    python3 -B lost_where.py --test

FILE as in `three_models.py`; topics: humans/faces/tracked hearing/line call/verdict world/state act/progress.

**Which lines:** with words, settled as said to the lamp, and with any face in view while they were said (or in the second before, where a line has no look of its own). Beside them, as a second
column, every other line with a near face in view: more of them, and the same eyes.
*Whether whoever is in view said it isn't recorded.* So "lost" is: the world couldn't tell. A line it settled as nobody's in view is told apart, as that may be so.

**Known when:** the world says whose words they are in two places, and the earlier one counts. While a line is said: `signals.line` of `world/state`. Once its words are there: its entry in `happened`.
Until 30 Dec this script read the second alone, so a face told while they still spoke was "late" there. Of `signals.line` the word that stands half a second after the line was settled counts, and only of a
line whose last word is a face as well.

**Where, each line in the first that fits, going the way the program goes** (`speaker.rs`, `by`):
"""
import argparse
import base64
import bisect
import collections
import datetime
import gzip
import json
import re

import other_lamp
import three_models as day_of

SAID_IT, AHEAD, DID_NOT = -0.75, 0.75, -1.75     # speaker.rs
SOFT_DB, SHORT_MS, BEFORE_MS, LATE_MS = 12, 1000, 1000, 500
APART_MS, OCCASIONS = 60_000, 10
KNOWN, LATE_EYES, LATE, NOBODY, NO_LOOK, FAR, PASSING, PASSED, SHORT, MANY, SOFT, AWAY, UNREAD, OTHER, DOUBT, TWO, OUTSIDE, HAD = PLACES = (
    "known, in time", "known half a second or more after it was settled: no lips of theirs had been read by then", "**known half a second or more after it was settled, though their lips had been read by then**", "settled: nobody in view said it", "the eyes had no look at it", "only faces too small to be read",
    "nobody in view for half of it, and no lips of theirs fit", "**nobody in view for half of it, though one's lips fit and nobody else's do**", "no lips read: under a second long", "no lips read: three near faces or more", "no lips read: soft, under 12 dB", "no lips read: all turned away",
    "no lips read, though near, turned to it, loud and long enough", "**one face fits, and another in view has no read**", "read, and between yes and no", "two fit alike",
    "read, and nobody's lips fit: whoever said it is out of the picture, or in passing", "**by these numbers it's told, and the world told nothing**")
NO_LIPS = (PASSING, FAR, AWAY)      # nobody could see it there
WHOSE = {LATE_EYES: "eyes", LATE: "**world**", PASSED: "**world:** may less than half be enough?", NO_LOOK: "eyes", FAR: "eyes: the picture", PASSING: "nobody's", SHORT: "eyes", MANY: "eyes", SOFT: "eyes (`eaf85abd8d`, on the lamp since 19:26)", AWAY: "nobody's: no lips to see",
         UNREAD: "eyes", OTHER: "**world**", DOUBT: "eyes: the model", TWO: "eyes: the model", OUTSIDE: "**world:** could it say nobody?", HAD: "**world**"}
__doc__ += "\n".join(f"{n}. {place.strip('*')}" for n, place in enumerate(PLACES, 1)) + """

**With a second lamp in the room** (30 Dec) all of it stands twice: with that lamp's lines and without (`other_lamp.py`). Whoever was in view hadn't said them, so the row goes by the second.

**What follows, said before any run,** of the lost ones among the lines to the lamp, if there are 10 or more:
- the three places that are `pai-world`'s own (14, 17, 18) hold a third or more: the mend begins there, with the largest of them, and I build it
- the eyes' places hold two thirds or more: `pai-world` can't come to 19 of 21 by itself, and the kind goes to the laptop team with this table
- else both, and I say how many of each. Under 10: the numbers alone.

**Added after the first run (3200), and so under no bar:** the lamp begun anew has one clock (the morning came out empty), *late* is parted into the eyes' and the world's, and those in view for less
than half of a line by whether one's lips fit. The bar goes by the three places as they were."""


SIGNALS, OPEN = re.compile(r'"signals"\s*:\s*\{'), re.compile(r'"line"\s*:\s*(?=\{)')


IS_FACE = lambda line: line.get("seen_by") == "face"


def open_line(text, what=IS_FACE):
    """The line that `signals.line` of a `world/state` tells of, and `what` of it: whether a face is said to say it, unless told otherwise. None without one."""
    begun = SIGNALS.search(text)
    for found in OPEN.finditer(text, begun.end()) if begun else ():
        line = day_of.DECODE(text, found.end())[0]
        if isinstance(line.get("line"), str) and "start_us" in line:
            return line["line"], what(line)
    return None


def while_said(names, since, until, what=IS_FACE):
    """{line: [(ms, whether a face is said to say it, or `what` else is asked of the line)]}, each change once."""
    told = collections.defaultdict(list)
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as texts:
            try:
                for text in texts:
                    topic = day_of.TOPIC.search(text[:600]) or day_of.TOPIC.search(text[-300:])
                    if not topic or topic[1] != day_of.WORLD:
                        continue
                    try:
                        if '"payload_b64"' in text:
                            one = json.loads(text)
                            at, text = one["header"]["at_unix_ms"], base64.b64decode(one["payload_b64"]).decode()
                        else:
                            at = int((day_of.AT.search(text[:200]) or day_of.AT.search(text[-200:]))[1])
                        line = open_line(text, what) if since <= at <= until else None
                    except (ValueError, KeyError, TypeError):
                        continue
                    if line and (not told[line[0]] or told[line[0]][-1][1] != line[1]):
                        told[line[0]].append((at, line[1]))
            except EOFError:        # one still being written
                pass
    return told


def stood_since(words, by):
    """Since when a face was told as `by` came, or None if none was then."""
    before = [word for word in words if word[0] <= by]
    return before[-1][0] if before and before[-1][1] else None


def gather(rows):
    """Each line as it was heard first; the last word on whom it was for and when that was settled first; and when a face was first told for it."""
    lines, settled, known = {}, {}, {}
    for at, topic, body in rows:
        if topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                if how[0] == "face" or how[1]:
                    known.setdefault(name, at)
        elif topic == day_of.LINE and body.get("final") and body.get("words"):
            sound = body.get("sound") or {}
            lines.setdefault(body["line"], (body["start_us"], sound.get("for_ms") or max(0, (body.get("end_us") or body["start_us"]) - body["start_us"]) // 1000 or SHORT_MS, sound.get("over_room_db")))
        elif topic == day_of.VERDICT and body.get("settled", True):
            first = settled.get(body["line"], (at,))[0]
            settled[body["line"]] = (first, bool((body.get("called") or {}).get("open")))
    return lines, settled, known


def tells(read_us, start_us, end_us):
    """More than half of the second that was read lies in the line (`Read::tells_of`)."""
    return (min(end_us, read_us) - max(start_us, read_us - day_of.S)) * 2 > day_of.S


def place(day, line, own, told, settled_at, known_at):
    """Where this line was lost, or that it wasn't; and whether the faces that were read would have settled it alone."""
    start_us, ms, loud = line
    end_us = start_us + ms * 1000
    if told and (told[0][0] == "face" or told[0][1]):
        if not settled_at or not known_at or known_at - settled_at < LATE_MS:
            return KNOWN
        first = min((at for (who, read_us), (_, at) in day.near_reads(start_us, end_us) if who == told[0][1] and tells(read_us, start_us, end_us)), default=None)
        return LATE if first is not None and first <= settled_at else LATE_EYES
    if told and told[0][0] == "nobody_in_view":
        return NOBODY
    if told and told[0][0] == "not_looked":
        return NO_LOOK
    there, tall, turned, most = collections.Counter(), collections.defaultdict(float), set(), 0
    for at, faces in own:
        most = max(most, sum(face["ymax"] - face["ymin"] >= day_of.NEAR for face in faces))
        for who, face in {day.who(face["id"], at): face for face in faces}.items():
            there[who] += 1
            tall[who] = max(tall[who], face["ymax"] - face["ymin"])
            if day_of.turned(face):
                turned.add(who)
    fits = collections.defaultdict(dict)
    for (who, read_us), (fit, _) in day.near_reads(start_us, end_us):
        if tells(read_us, start_us, end_us):
            fits[who].setdefault(read_us, fit)
    fit = {who: sum(all_.values()) / len(all_) for who, all_ in fits.items()}
    near = [who for who in there if tall[who] >= day_of.NEAR]
    people = [who for who, count in there.items() if count * 2 >= len(own)]
    if not near:
        return FAR
    if not people:
        fit_ones = sorted(fit.values(), reverse=True)
        return PASSED if fit_ones and fit_ones[0] >= SAID_IT and all(fit_ones[0] - other >= AHEAD for other in fit_ones[1:]) else PASSING
    read = sorted((fit[who] for who in people if who in fit), reverse=True)
    if not read:
        return SHORT if ms < SHORT_MS else MANY if most >= 3 else SOFT if loud is not None and loud < SOFT_DB else UNREAD if turned & set(near) else AWAY
    fits_one = read[0] >= SAID_IT and all(read[0] - other >= AHEAD for other in read[1:])
    if len(read) < len(people):
        return OTHER if fits_one else OUTSIDE if read[0] < DID_NOT else DOUBT
    return HAD if fits_one else TWO if read[0] >= SAID_IT else OUTSIDE if read[0] < DID_NOT else DOUBT


def read(rows, said=None, spans=None):
    """The counts and each line to the lamp. `spans` is given the begin and end of every line to it, those with nobody in view as well."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day = day_of.Day(rows)
    if day.offset is None:
        raise SystemExit("no clock in common: who was in view as a line was said isn't known")
    lines, settled, known = gather(rows)
    looks = [(at, body.get("faces") or []) for at, topic, body in rows if topic == day_of.FACES]
    times, found, each = [at for at, _ in looks], collections.Counter(), []
    for name, line in lines.items():
        begin, end = ((us + day.offset) / 1000 for us in (line[0], line[0] + line[1] * 1000))
        own = looks[bisect.bisect_left(times, begin):bisect.bisect_right(times, end)] or looks[bisect.bisect_left(times, begin - BEFORE_MS):bisect.bisect_right(times, begin)]
        near = max((sum(face["ymax"] - face["ymin"] >= day_of.NEAR for face in faces) for _, faces in own), default=0)
        at, to_it = settled.get(name, (None, False))
        if to_it and spans is not None:
            spans.append((begin, end))
        if not any(faces for _, faces in own) or not (to_it or near):
            continue
        told = day.said.get(name)
        early = stood_since((said or {}).get(name, ()), at + LATE_MS - 1) if at else None
        if early is not None and name in known and early < known[name]:
            known[name] = early
        where = place(day, line, own, told, at, known.get(name))
        found[where, to_it] += 1
        if to_it:
            each.append((begin, line[1] / 1000, line[2], near, any(day_of.turned(face) for _, faces in own for face in faces), where, (known[name] - end) / 1000 if where in (KNOWN, LATE, LATE_EYES) and name in known else None, (at - end) / 1000 if at else None))
    return found, sorted(each)


def occasions(each, spans=()):
    """On how many separate occasions the lines rest whose speaker's lips could be seen, on how many of these it knew in time at least once, and on how many each time. A new one where nobody had said a
    line to it for a minute (the PM, 8202193815 on #13165: one talk is one case, however many lines it has). By all lines to it (`spans`) and not by these alone: else a talk in which somebody was in view now
    and then counts as several (Reviewer 6, 8206245801)."""
    talks, last = [], None
    whole = [(begin, end, None) for begin, end in spans] + [(at, at + long * 1000, where) for at, long, *_, where, _, _ in each]
    for at, end, where in sorted(whole, key=lambda one: one[:2]):
        if last is None or at - last > APART_MS:
            talks.append([])
        last = max(last or 0, end)
        if where is not None and where not in NO_LIPS:
            talks[-1].append(where == KNOWN)
    talks = [talk for talk in talks if talk]
    return len(talks), sum(map(any, talks)), sum(map(all, talks))


def could_be_seen(found):
    """Of the lines to the lamp, those where somebody's lips could be seen: how many, how many were known in time, and how many known at all. Where nobody could see it, "I don't know" is the right answer."""
    return (sum(n for (where, to_it), n in found.items() if to_it and where not in NO_LIPS), found[KNOWN, True], sum(found[where, True] for where in (KNOWN, LATE, LATE_EYES)))


def show(found, each, spans=()):
    lost = [where for where in PLACES if where not in (KNOWN, LATE, LATE_EYES, NOBODY)]
    late = found[LATE, True] + found[LATE_EYES, True]
    of = {to_it: sum(n for (_, to), n in found.items() if to == to_it) for to_it in (True, False)}
    print(f"| where | to the lamp, {of[True]} | others with a near face there, {of[False]} | whose |\n|---|---:|---:|---|")
    for where in PLACES:
        print(f"| {where} | {found[where, True]} | {found[where, False]} | {WHOSE.get(where, '')} |")
    here = {where: found[where, True] for where in lost}
    all_, ours = sum(here.values()) + late, sum(here[where] for where in (OTHER, OUTSIDE, HAD))
    theirs = sum(n for where, n in here.items() if WHOSE[where].startswith("eyes"))
    print(f"\nlost or late, of the lines to the lamp: {all_}; `pai-world`'s own places {ours}, the eyes' {theirs}: " + (
        "too few" if all_ < 10 else "the eyes' first" if theirs * 3 >= all_ * 2 else "`pai-world`'s first" if ours * 3 >= all_ else "both"))
    row, in_time, known = could_be_seen(found)
    talks, once, always = occasions(each, spans)
    print(f"\nThe row, by Stage's word (8192448988 and 8192749472 on #13165): of the {row} lines to the lamp whose speaker's lips could be seen, known in time {in_time}: " + (
        "too few" if row < 20 or talks < OCCASIONS else "held" if in_time * 10 >= row * 9 else "missed") + f"; beside it, in time or later {known}\nThat is on {talks} occasions, a minute apart; ten make a kind. Known in time at least once on {once}, each time on {always}")
    print("\n| clock | s long | dB over the room | near faces | one turned to it | where | known, s after its end | settled whom it was for, s after its end |\n|---|---:|---:|---:|---|---|---:|---:|")
    for at, long, loud, near, turned, where, known, settled in each:
        clock = datetime.datetime.fromtimestamp(at / 1000, day_of.ZONE).strftime("%H:%M:%S")
        print(f"| {clock} | {long:.1f} | {'' if loud is None else round(loud)} | {near} | {'yes' if turned else 'no'} | {where} | {'' if known is None else f'{known:.1f}'} | {'' if settled is None else f'{settled:.1f}'} |")


def test():
    host, zero, rows, said, want = 5_000_000, 1_010_000, [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - 5_000) * 1000})], {}, {}

    def line(where, *faces, word=(None, None), told=2200, db=20, ms=2000, to_it=True, looks=range(50, 2000, 250), read_from=0):
        n = len(want)
        at, name = zero + n * 10_000, f"l-{n}"
        want[name] = where
        for off in looks:
            rows.append((at + off, day_of.FACES, {"faces": [{"id": who, "ymin": 0.1, "ymax": 0.1 + tall, "yaw": yaw, **(
                {} if fit is None or off < read_from else {"speaking": {"lips": {"fit": fit, "end_us": (at + 1500) * 1000 - host}}})} for who, tall, yaw, fit in faces if who not in ("p1", "f0") or (off < 500 if who == "p1" else 500 < off < 900)]}))
        rows.append((at + ms, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": at * 1000 - host, "sound": {"for_ms": ms, "over_room_db": db}}))
        rows.append((at + 2100, day_of.VERDICT, {"line": name, "at_us": (at + 2100) * 1000 - host, "settled": True, "called": {"open": to_it}}))
        said[name] = word
        rows.append((at + told, day_of.WORLD, {"people": [], "said": dict(said)}))
    line(KNOWN, ("f1", .3, .1, 1.0), word=("face", "f1"))
    line(LATE_EYES, ("f1", .3, .1, 1.0), word=("face", "f1"), told=4000, looks=[*range(50, 2000, 250), 3500], read_from=3000)
    line(LATE, ("f1", .3, .1, 1.0), word=("face", "f1"), told=4000)
    line(NOBODY, ("f1", .3, .1, -3.0), word=("nobody_in_view", None))
    line(NO_LOOK, ("f1", .3, .1, None), word=("not_looked", None))
    line(FAR, ("f1", .05, .1, None))
    line(PASSING, ("p1", .3, .1, None))
    line(PASSED, ("p1", .3, .1, 1.0), ("f0", .3, .1, None))
    line(SHORT, ("f1", .3, .1, None), ms=600)
    line(MANY, ("f1", .3, .1, None), ("f2", .3, .1, None), ("f3", .3, .1, None))
    line(SOFT, ("f1", .3, .1, None), db=5)
    line(AWAY, ("f1", .3, .9, None))
    line(UNREAD, ("f1", .3, .1, None))
    line(OTHER, ("f1", .3, .1, 1.0), ("f2", .05, .1, None))
    line(DOUBT, ("f1", .3, .1, -1.2))
    line(TWO, ("f1", .3, .1, 1.0), ("f2", .3, .1, 0.9))
    line(OUTSIDE, ("f1", .3, .1, -3.0), ("p1", .3, .1, None))
    line(HAD, ("f1", .3, .1, 1.0), ("f2", .3, .1, -3.0))
    line(HAD, ("f1", .3, .1, 1.0), to_it=False)
    line(FAR, ("f1", .05, .1, None), to_it=False)      # not one of either column: nobody near, and not to the lamp
    line(UNREAD, ("f1", .3, .1, None), looks=(-300,))      # no look of its own: whoever was there just before
    found, each = read(sorted(rows, key=lambda row: row[0]))
    hoped = collections.Counter((where, name != "l-18") for name, where in want.items() if name != "l-19")
    assert found == hoped, (found - hoped, hoped - found)
    assert len(each) == 19 and [one[5] for one in each[:18]] == list(PLACES), each
    # The lamp begins anew behind it: its own clock at nothing, and the same lines once more under other names. As many again of each.
    by = 3_600_000
    anew = [(at + by, topic, body) for at, topic, body in rows]
    anew = [(at, topic, {**body, "line": "b" + body["line"]} if "line" in body else {**body, "said": {"b" + name: how for name, how in body["said"].items()}} if "said" in body else body) for at, topic, body in anew]
    twice, _ = read(sorted([*rows, *anew], key=lambda row: row[0]))
    assert twice == {what: n * 2 for what, n in found.items()}, "a morning in which the lamp began anew isn't empty"
    # Told while it was said, and the late one was in time: 07:17:10, whose words came later. Taken back before it was settled, or told only after: as before.
    late = next(name for name, where in want.items() if where == LATE)
    at = zero + int(late[2:]) * 10_000
    for words, more in (([(at + 900, True)], 1), ([(at + 900, True), (at + 1500, False)], 0), ([(at + 2700, True)], 0), ([(at + 900, False), (at + 2500, True)], 1)):
        early, _ = read(sorted(rows, key=lambda row: row[0]), {late: words})
        assert (early[KNOWN, True], early[LATE, True]) == (1 + more, 1 - more), (words, early)
    # A line of which nothing is known in the end stays lost, whatever was told while it was said.
    lost = next(name for name, where in want.items() if where == DOUBT)
    assert read(sorted(rows, key=lambda row: row[0]), {lost: [(0, True)]})[0] == found
    import os
    import tempfile
    body = lambda **line: {"people": [], "happened": {"entries": []}, "signals": {"desk": {"line": {"x": 1}}, "line": {"line": "l-7", "start_us": 5, "words": "\"line\": {", **line}}}
    states = [(5, body()), (6, body(seen_by="face", face="f1")), (7, body(seen_by="face", face="f1")), (8, {"line": {"line": "l-9", "start_us": 1}}), (9, body(seen_by="nobody_in_view"))]
    pack = lambda at, one: {"header": {"topic": day_of.WORLD, "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(one).encode()).decode()}
    for texts in ([{"t": day_of.WORLD, "at": at, "b": one} for at, one in states], [pack(at, one) for at, one in states]):
        with tempfile.NamedTemporaryFile("w", delete=False) as made:
            made.write("\n".join(json.dumps(one) for one in texts))
        assert dict(while_said([made.name], 0, 99)) == {"l-7": [(5, False), (6, True), (9, False)]}, texts
        os.unlink(made.name)
    # The 29th, both halves, by its two prints: 47 of the 61 could be seen, 3 known in time and 17 in all.
    day = {KNOWN: 3, LATE_EYES: 8, LATE: 6, NOBODY: 1, FAR: 4, PASSING: 7, PASSED: 4, SHORT: 3, MANY: 3, SOFT: 2, AWAY: 3, UNREAD: 1, OTHER: 5, DOUBT: 9, OUTSIDE: 1, HAD: 1}
    assert could_be_seen(collections.Counter({**{(where, True): n for where, n in day.items()}, (KNOWN, False): 99})) == (47, 3, 17) and sum(day.values()) == 61
    # The 29th's two prints (3446 and 3448) by their clocks, counted by hand before this was written (8202344702): 25 occasions, on 6 known in time once, on 1 each time.
    clocks = """38723/2.9n 39067/4.2- 39181/47.5n 39238/2.9n 39332/42.8n 41014/2.1n 41022/2.8y 41047/3.1- 41138/0.3n 41140/1.5n 41337/0.7n 42124/15.4- 44254/1.6n 50986/0.9- 51829/6.8- 52003/0.1-
        52095/7.5n 52131/12n 55380/1.1- 55393/1- 55424/11.2n 55454/5.2n 55460/0.8n 55471/22.3- 56290/5.3n 56305/0.6y 56398/10.6n 57087/10.3n 57120/2.7- 57132/3.4n 57186/2.5n 57469/11.8-
        57489/1.6- 58646/6.1n 59598/4.5y 59625/2.4y 59670/4.5n 59695/2y 59762/10.1n 60041/3.6y 60087/3.4n 60134/0.1n 60568/16.2y 60586/4.5y 60848/3.9y 60877/6.1n 60887/9.3n 60901/2.3n
        61183/5n 61194/14.8n 61245/11- 61296/2n 61832/23.2n 61858/26.8n 61898/13.7n 62309/11.6n 62395/1.4n 62500/6.3n 63132/30.1n 63484/57.5n 64042/59.2-"""
    day = [(float(at) * 1000, float(long), 0, 0, False, {"y": KNOWN, "n": DOUBT, "-": AWAY}[how], None, None) for at, long, how in re.findall(r"(\d+)/([\d.]+)([yn-])", clocks)]
    assert len(day) == 61 and occasions(day) == (25, 6, 1), occasions(day)
    assert occasions([]) == (0, 0, 0)
    # One talk of three minutes: seen in its first and its last line alone, and once it isn't one talk.
    two = [(0.0, 2.0, 0, 0, False, KNOWN, None, None), (180_000.0, 2.0, 0, 0, False, DOUBT, None, None)]
    assert occasions(two) == (2, 1, 1) and occasions(two, [(at, at + 2_000) for at in range(0, 200_000, 45_000)]) == (1, 1, 0) and occasions(two, [(0, 2_000), (100_000, 101_000)]) == (2, 1, 1)
    heard = []
    read(sorted(rows, key=lambda row: row[0]), spans=heard)
    assert len(heard) == sum(name not in ("l-18", "l-19") for name in want), "each line to it, whoever was in view"
    # Two of them were the other lamp's: gone from the count, and nothing else is.
    theirs = {next(name for name, where in want.items() if where == how) for how in (KNOWN, DOUBT)}
    mixed = [(at, topic, {**body, "words": "Sorry, my thoughts are slow just now."} if topic == day_of.LINE and body["line"] in theirs else body) for at, topic, body in sorted(rows, key=lambda row: row[0])]
    assert other_lamp.lines(mixed, day_of.LINE) == theirs and read(mixed)[0] == found
    assert read(other_lamp.without(mixed, day_of.LINE))[0] == found - collections.Counter({(KNOWN, True): 1, (DOUBT, True): 1})
    show(found, each)
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    said = while_said(asked.files, since, until)
    print(f"`signals.line` told of {len(said)} lines, and a face of {sum(any(face for _, face in words) for words in said.values())}\n")
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    show(*read(rows, said, spans := []), spans)
    if theirs := other_lamp.lines(rows, day_of.LINE):
        print(f"\n## Without the other lamp's {len(theirs)} lines\n")
        show(*read(other_lamp.without(rows, day_of.LINE), said, spans := []), spans)


if __name__ == "__main__":
    main()
