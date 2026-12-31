#!/usr/bin/env python3
"""Whose words are these, by film: does the world tell the face that talks, and none when somebody out of view does? A film goes into the lamp's camera and its own sound out of a loudspeaker (#13270, 8237547410, 8237716399).
From the bus's record; no model, nothing written. It prints clocks, sides and counts: no word, name or number of anybody.

    python3 -B right_face_film.py --sheet NAME.csv [--sheet ...] FILE...                  # when each film began is in the record (`test/film`, `film-for-the-eyes/film.py`)
    python3 -B right_face_film.py --day YYYY-MM-DD --play NAME.csv@HH:MM:SS.mmm [--play ...] FILE...     # for a record without it
    python3 -B right_face_film.py --test

SHEET is one film's truth in the form all of them have (Quiet 2, 8237647665): `NAME.csv`, `from,until,kind,words,act,what`. Of it this reads the kind `talks`, a line for each stretch somebody talks, in seconds of the film to a tenth, with
`left` or `right` in the picture under `words`, or `away` for somebody who isn't in it: `3.0,7.5,talks,left,no,the one with the cup talks`. Every other kind is passed over.
A film's first picture is looked for under the sheet's own name; one that ran more than once, or not at all, is said and not guessed. The clock behind the `@` is that moment, by hand. FILE and topics as in `lost_where.py`; the faces' sides and "right" as in `right_face.py`.
**Which lines:** all with words that begin within a film, said to the lamp or not, as nobody in a film calls it. A line counts for whoever the sheet has in eight tenths of it at least; one that two share, or that the sheet doesn't know, is shown as a
number and counts for nobody.
**In step:** lips are held against the sound, so a sound that comes beside its picture makes every speaker look silent. Of each film the middle of how far its lines began from the sheet's is shown. Over 0.3 s, or with fewer than three lines to tell it
by, the film is **no play**, and not a miss. *That goes by the ear's clock and the sheet's alone, never by how well the lips fitted, or the lamp's own misses would be thrown out.* It is as fine as the sheet is, no finer.
And it can't see a sound that is a whole turn late where they take turns like a clock: no such film (Light, 8237828368). How many of the sheet's turns were heard at all stands beside it: a loudspeaker too soft for the ear is no fault of the lips.
**A film counts once:** the same sheet twice, or two plays that lie over each other, are refused.
**Bars, from before any run:** right 9 of 10 of those told, ten told at least. Of the lines of somebody out of view, ten at least, a face told in at most 1 of 10.
**How well the lips fitted** stands beside each line (Stage, 8241949266 on #13331): the mean over its own seconds, as `speaker.rs` takes it, of who talks and of the one who doesn't; of somebody out of view, the better one of the two in it. No bar of the
lamp's is in it: of the lines in which both were read, did who talks fit better? In 9 of 10 the lips tell the two apart, and a miss is the rule's that goes by them; in fewer than 7 of 10 they don't, and it's the sound, the picture or the model; between them,
or with fewer than ten lines, it isn't said.
**From the model's own nought on** (Stage, 8242483825 on #13331, bars from before any play): `speaker.rs` names the best one from -0.75 on; from 0 on it would name fewer and never another one, so of each face the lamp told this asks whether its lips fitted by 0 or better. Of the
lines of somebody out of view a face in at most 1 of 10 · of those told of one in view the right one in 9 of 10 · of the right names of today 4 of 5 kept; ten at least of each. Out of view the lamp's face is taken for the better one, as the rule has it. One told whose
lips aren't in the record is shown as a number and counts as not kept where it's right, and as kept where it's wrong.
**What it can't show:** where a voice comes from, as all of it comes from one loudspeaker; nor a line said to the lamp. A miss here is one, a pass isn't yet two people in front of it."""
import argparse
import base64
import bisect
import collections
import csv
import datetime
import io
import json
import os
import statistics
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost_where
import right_face
import surely_wrong
import three_models as day_of
from right_face import ENOUGH, NOT_TOLD, NOWHERE, RIGHT, SILENT

LEFT, RIGHT_SIDE, AWAY = "left", "right", "away"
OTHER = {LEFT: RIGHT_SIDE, RIGHT_SIDE: LEFT}
MOST_OF_IT, NEAR_MS, IN_STEP_MS, TELL_IT = 0.8, 1500, 300, 3
IN_VIEW = "somebody in view"


def sheet_of(text):
    """[(from ms, to ms, who)] of one film."""
    found, rows = [], csv.DictReader(io.StringIO(text))
    if not {"from", "until", "kind", "words"} <= set(rows.fieldnames or ()):
        raise SystemExit("the sheet's first line isn't from,until,kind,words,act,what")
    for row in rows:
        if (row["kind"] or "").strip() != "talks":
            continue
        who = (row["words"] or "").strip()
        try:
            since, until = float(row["from"]), float(row["until"])
        except (TypeError, ValueError):
            raise SystemExit(f"line {rows.line_num} of the sheet: who talks needs a beginning and an end, in seconds")
        if who not in (LEFT, RIGHT_SIDE, AWAY) or not 0 <= since < until:
            raise SystemExit(f"line {rows.line_num} of the sheet: left, right or away, and its end behind its beginning")
        found.append((round(since * 1000), round(until * 1000), who))
    if not found:
        raise SystemExit("a sheet with nobody who talks")
    return sorted(found)


def talks(sheet, since, until):
    """Who the sheet has in most of this stretch of the film, or None."""
    share = collections.Counter()
    for begin, end, who in sheet:
        share[who] += max(0, min(end, until) - max(begin, since))
    who, most = share.most_common(1)[0]
    rest = sum(share.values()) - most
    return who if until > since and most >= MOST_OF_IT * (until - since) and rest <= (1 - MOST_OF_IT) * (until - since) else None


def apart(plays):
    """The plays, by their clock. The same sheet twice, or two that lie over each other, would count one turn as two (Light, 8237828368)."""
    plays = sorted(plays, key=lambda play: play[0])
    for n, (zero, sheet, _) in enumerate(plays):
        if any(sheet == other for _, other, _ in plays[:n]):
            raise SystemExit("the same sheet twice: a film played again is no new turn, name it once")
        if n and zero + sheet[0][0] - NEAR_MS < plays[n - 1][0] + plays[n - 1][1][-1][1]:
            raise SystemExit("two films lie over each other: look at their clocks")
    return plays


def began(names):
    """{the film's name: [(the clock in ms, the same moment on the bus's own clock in us) of each time it began]} by `test/film`, which says once a second where the film is. The clock is as late as those words came to the record, so it only
    says which part of it to read; when a line began in the film is reckoned by the bus's own (Light, 8239191836)."""
    found = collections.defaultdict(dict)
    for name in names:
        with day_of.opened(name) as lines:
            try:
                for text in lines:
                    if '"test/film"' not in text:
                        continue
                    try:
                        one = json.loads(text)
                        at, body = (one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if "payload_b64" in one else (one["at"], one["b"])
                        zero, runs = at - body["at_s"] * 1000, found[body["film"]]
                        if body["state"] == "runs":
                            runs[body["start_us"]] = min(zero, runs.get(body["start_us"], zero))
                    except (ValueError, KeyError, TypeError):
                        continue
            except EOFError:        # one still being written
                pass
    return {film: sorted((zero, start_us) for start_us, zero in runs.items()) for film, runs in found.items() if runs}


def off(sheet, begins):
    """How far these lines began from the sheet's stretches, in the middle, in ms; None with too few to tell it by."""
    apart = [min((begin - since for since, _, _ in sheet), key=abs) for begin in begins]
    apart = [one for one in apart if abs(one) <= NEAR_MS]
    return statistics.median(apart) if len(apart) >= TELL_IT else None


def judge(rows, told, plays):
    """For each film (its first picture's clock, how far out of step, [(clock, who talks, how, told in time, {side: how well its lips fitted, over how many seconds})], how many turns its sheet has, how many of them a line was heard in), over `plays`, [(clock in ms, sheet, the same moment on the bus's clock in us or None)]."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day = day_of.Day(rows)
    if day.offset is None:
        raise SystemExit("no clock in common: when a line was said isn't known")
    lines, settled, _ = lost_where.gather(rows)
    looks = [(at, body.get("faces") or []) for at, topic, body in rows if topic == day_of.FACES]
    stamps, entries = [at for at, _ in looks], {}
    for at, topic, body in rows:
        if topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                face = how[1] if how[0] == "face" else None
                if not entries.get(name) or entries[name][-1][1] != face:
                    entries.setdefault(name, []).append((at, face))
    films = []
    for zero, sheet in [((start_us + day.offset) / 1000 if start_us is not None else zero, sheet) for zero, sheet, start_us in apart(plays)]:
        found, begins, heard = [], [], set()
        for name, (start_us, ms, _) in lines.items():
            begin = (start_us + day.offset) / 1000
            # One that begins a little before the first stretch is still the film's.
            if not sheet[0][0] - NEAR_MS <= begin - zero < sheet[-1][1]:
                continue
            begins.append(begin - zero)
            who = talks(sheet, begin - zero, begin - zero + ms)
            heard.update(turn for turn in sheet if turn[2] == who and min(turn[1], begin - zero + ms) > max(turn[0], begin - zero))
            where = right_face.sides(day, looks[bisect.bisect_left(stamps, begin):bisect.bisect_right(stamps, begin + ms)])
            words = [*told.get(name, ()), *entries.get(name, ())]
            faces = [day.who(face, at) for at, face in words if face]
            if not faces or not who:
                how = NOT_TOLD
            elif who == AWAY:
                how = IN_VIEW
            else:
                how = RIGHT if all(where.get(face) == who for face in faces) else SILENT if any(where.get(face) == OTHER[who] for face in faces) else NOWHERE
            soon = None
            if name in settled:
                by = settled[name][0] + lost_where.LATE_MS - 1
                soon = any(lost_where.stood_since(sorted(one), by) is not None for one in (told.get(name, ()), entries.get(name, ())))
            fits = {side: right_face.fitted(day, where, side, start_us, start_us + ms * 1000) for side in OTHER}
            found.append((begin, who, how, soon, fits))
        films.append((zero, off(sheet, begins), sorted(found, key=lambda one: one[0]), len(sheet), len(heard)))
    return films


def show(films):
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, day_of.ZONE):%H:%M:%S}"
    good = []
    print("| film | turns on its sheet | heard, with a line | lines | out of step | |\n|---|---:|---:|---:|---:|---|")
    for zero, shift, found, turns, heard in films:
        plays = shift is not None and abs(shift) <= IN_STEP_MS
        print(f"| {clock(zero)} | {turns} | {heard} | {len(found)} | {'not known' if shift is None else f'{shift / 1000:+.1f} s'} | {'counts' if plays else '**no play**'} |")
        good += found if plays else []
    print("\n| clock | who talks | the face told | in time |\n|---|---|---|---|")
    for at, who, how, soon, _ in good:
        print(f"| {clock(at)} | {who or 'two, or not on the sheet: counts for nobody'} | {'' if not who else how if how in (RIGHT, NOT_TOLD) else f'**{how}**'} | {'' if not who or how == NOT_TOLD else 'never settled' if soon is None else 'yes' if soon else 'no'} |")
    seen = [one for one in good if one[1] in OTHER]
    hows = [one[2] for one in seen]
    told, right, silent = len(hows) - hows.count(NOT_TOLD), hows.count(RIGHT), hows.count(SILENT)
    lucky = right_face.guesses([one[1] for one in seen if one[2] != NOT_TOLD])
    held = right * 10 >= told * 9
    word = ("too few told" if told < ENOUGH else right_face.SIDES if silent * 10 >= told * 9 else
            right_face.GUESSED if held and any(n * 10 >= told * 9 for n in lucky.values()) else "held" if held else "missed")
    soon = sum(how == RIGHT and early is True for _, _, how, early, _ in seen)
    away = [one for one in good if one[1] == AWAY]
    named = sum(one[2] != NOT_TOLD for one in away)
    beside = "too few lines" if len(away) < ENOUGH else "held" if named * 10 <= len(away) else "missed"
    print(f"\n**somebody in view talks:** {len(seen)} lines, a face told for {told}: right {right}, the silent one {silent}, can't be placed {hows.count(NOWHERE)}. **{word}**")
    print(f"beside it, right and in time: {soon} of {len(seen)}\na lamp that only guesses, on the same lines: " + ", ".join(f"{what} {n}" for what, n in lucky.items()))
    print(f"**somebody out of view talks:** {len(away)} lines, a face told for {named}. **{beside}**\nlines that count for nobody: {sum(one[1] is None for one in good)}")
    show_lips(good)
    from_nought(good)
    return told, right, silent, word, soon, len(away), named, beside


def show_lips(good):
    """Each line's lips, and whether they tell who talks from who doesn't; returns (lines with both read, in how many who talks fitted better, the word)."""
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, day_of.ZONE):%H:%M:%S}"
    say = lambda one: "not read" if not one else f"{one[0]:.2f} over {one[1]} s"
    middle = lambda all_: f"{statistics.median(all_):.2f} ({len(all_)} lines)" if all_ else "none read"
    own, other, wrong, both = [], [], [], []
    print("\n| clock | who talks | the lips of who talks | of who doesn't |\n|---|---|---:|---:|")
    for at, who, _, _, fits in good:
        if not who:
            continue
        mine = fits[who] if who in OTHER else None
        silent = fits[OTHER[who]] if who in OTHER else max(filter(None, fits.values()), default=None)
        print(f"| {clock(at)} | {who} | {say(mine) if who in OTHER else 'out of view'} | {say(silent)} |")
        if who == AWAY:
            wrong += [silent[0]] if silent else []
            continue
        own += [mine[0]] if mine else []
        other += [silent[0]] if silent else []
        both += [mine[0] > silent[0]] if mine and silent else []
    better = sum(both)
    word = ("too few lines with both read" if len(both) < ENOUGH else "the lips tell them apart: a miss is the rule's" if better * 10 >= len(both) * 9 else
            "the lips don't tell them apart: the sound, the picture or the model" if better * 10 < len(both) * 7 else "not clear")
    print(f"\nhow well the lips fitted, in the middle: who talks {middle(own)} · who sits silent beside them {middle(other)} · the better one in view while somebody out of view talks {middle(wrong)}")
    print(f"who talks fitted better in {better} of {len(both)}. **{word}**")
    return len(both), better, word


def from_nought(good):
    """What of the names the lamp gave would be left if lips had to fit by 0; returns (right today, right kept, wrong kept, lines of somebody out of view, a face kept there, told without lips, the word)."""
    rights = rights_kept = wrong = beside = blind = 0
    away = sum(who == AWAY for _, who, *_ in good)
    for _, who, how, _, fits in good:
        if not who or how == NOT_TOLD:
            continue
        told = fits[who] if how == RIGHT else fits[OTHER[who]] if how == SILENT else max(filter(None, fits.values()), default=None) if who == AWAY else None
        blind += told is None
        if how == RIGHT:
            rights += 1
            rights_kept += told is not None and told[0] >= 0
        elif told is None or told[0] >= 0:
            beside, wrong = beside + (who == AWAY), wrong + (who != AWAY)
    held = [away >= ENOUGH and beside * 10 <= away, rights_kept + wrong >= ENOUGH and rights_kept * 10 >= (rights_kept + wrong) * 9, rights >= ENOUGH and rights_kept * 5 >= rights * 4]
    few = [away < ENOUGH, rights_kept + wrong < ENOUGH, rights < ENOUGH]
    word = "held" if all(held) else "missed" if any(not good_ and not short for good_, short in zip(held, few)) else "too few to say"
    how = lambda n: "too few" if few[n] else "held" if held[n] else "**missed**"
    print("\n| only faces whose lips fitted by 0 or better | | bar | |\n|---|---:|---|---|")
    print(f"| a face told while somebody out of view talks | {beside} of {away} | 1 in 10 at most | {how(0)} |")
    print(f"| of those told of one in view, the right one | {rights_kept} of {rights_kept + wrong} | 9 in 10 | {how(1)} |")
    print(f"| of today's right names, kept | {rights_kept} of {rights} | 4 in 5 | {how(2)} |")
    print(f"told a face whose lips aren't in the record: {blind}. From nought on: **{word}**")
    return rights, rights_kept, wrong, away, beside, blind, word


def test():
    zero, host = 1_000_000_000, 5_000_000
    head = "from,until,kind,words,act,what\n"
    assert sheet_of(head + '3.0,7.5,talks,left,no,"tea, and a cup"\n1,,new,cup|mug,no,a cup\n1,2.5,talks,away,no,\n') == [(1000, 2500, AWAY), (3000, 7500, LEFT)]
    for bad in ("", head, "1,2,talks,left,no,\n", *(head + one for one in ("2,1,talks,left,no,\n", "1,2,talks,middle,no,\n", "a,2,talks,left,no,\n", "1,,talks,left,no,\n", "1,2,new,left,no,\n"))):
        try:
            sheet_of(bad)
        except SystemExit:
            continue
        raise AssertionError(bad)
    two = [(0, 4000, LEFT), (4000, 8000, RIGHT_SIDE)]
    assert [talks(two, *one) for one in ((0, 4000), (3500, 7500), (2000, 6000), (9000, 9500), (7000, 9000), (5, 5))] == [LEFT, RIGHT_SIDE, None, None, None, None]
    assert talks([(0, 4000, LEFT), (0, 4000, AWAY)], 0, 4000) is None, "two at once are nobody's line"
    assert off(two, [100, 4200, 4100]) == 100 and off(two, [100, 4100]) is None and off(two, [2000, 6000, 10000]) is None
    # When a film began, out of the record: in either packing, late words not counted, a second run apart, and what only waits or has ended is no beginning.
    says = lambda at, at_s, start, state="runs", film="m-1": {"t": "test/film", "at": at, "b": {"film": film, "at_s": at_s, "start_us": start, "state": state}}
    pack = lambda one: {"header": {"topic": one["t"], "at_unix_ms": one["at"]}, "payload_b64": base64.b64encode(json.dumps(one["b"]).encode()).decode()}
    told = [says(4000, -1.0, 5, "waits"), says(5030, 0.0, 5), pack(says(6005, 1.0, 5)), says(7900, 2.0, 5), says(90_000, 85.0, 5, "ended"), says(200_000, 0.5, 9, film="m-2"), says(300_000, 0.5, 11, film="m-2")]
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as made:
            made.write("\n".join(map(json.dumps, [*told, {"t": "test/film", "at": 1, "b": {}}])))
        assert began([name]) == {"m-1": [(5005, 5)], "m-2": [(199_500, 9), (299_500, 11)]}, began([name])
    # Mixed, so that neither the last one again nor the other one each time passes.
    order = [LEFT, LEFT, RIGHT_SIDE, RIGHT_SIDE, RIGHT_SIDE, LEFT, RIGHT_SIDE, LEFT, LEFT, RIGHT_SIDE, RIGHT_SIDE, LEFT] + [AWAY] * 10

    def play(names, shift=0, unsettled=(), late=(), flip=False, unheard=(), by_bus=False, lips=None):
        """Ten seconds a stretch; `names[n]` is the side whose face is told, or None; `lips(n)` how well the left one's fit and the right one's."""
        rows, told, said = [(zero - 100, day_of.ACT, {"at_us": (zero - 100) * 1000 - host})], {}, {}
        people = [{"track": f"t{who}", "face": {"n": who, "ids": [f"f{who}"]}} for who in (1, 2, 3)]
        sheet = [(n * 10_000, n * 10_000 + 2000, OTHER.get(who, who) if flip else who) for n, who in enumerate(order)]
        for n in range(len(order)):
            if n in unheard:
                continue
            at, name = zero + n * 10_000 + shift, f"l{n}"
            for late_ms in range(0, 2000, 250):
                read = lambda who: {"speaking": {"lips": {"fit": lips(n)[who - 1], "end_us": (at + 1000 + late_ms // 1000 * 1000) * 1000 - host}}} if lips else {}
                rows.append((at + late_ms, day_of.FACES, {"faces": [{"id": f"f{who}", "xmin": x, "xmax": x + .1, "ymin": .2, "ymax": .5, **read(who)} for who, x in ((1, .1), (2, .5))]}))
            rows.append((at + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": at * 1000 - host, "sound": {"for_ms": 2000}}))
            if n not in unsettled:
                rows.append((at + 2100, day_of.VERDICT, {"line": name, "at_us": (at + 2100) * 1000 - host, "settled": True}))
            if names[n]:
                said[name] = ("face", f"face {dict(left=1, right=2).get(names[n], 3)}")
            rows.append((at + (4000 if n in late else 2200), day_of.WORLD, {"people": people, "said": dict(said)}))
        films = judge(sorted(rows, key=lambda row: row[0]), told, [(zero + 150, sheet, zero * 1000 - host) if by_bus else (zero, sheet, None)])
        assert films[0][3:] == (len(order), len(order) - len(unheard)) or shift > 1000, films[0][3:]
        return show_lips([one for film in films for one in film[2]]) if lips else show(films)
    true = [who if who != AWAY else None for who in order]
    but = lambda **other: [other.get(f"n{n}", who) for n, who in enumerate(true)]
    assert play(true) == (12, 12, 0, "held", 12, 10, 0, "held")
    assert play(but(n3=LEFT))[:4] == (12, 11, 1, "held") and play(but(n3=LEFT, n5=RIGHT_SIDE))[:4] == (12, 10, 2, "missed")
    assert play(but(n0=None, n1=None, n2=None))[:4] == (9, 9, 0, "too few told") and play(but(n4="third"))[:4] == (12, 11, 0, "held")
    # Somebody out of view talks: one face told in ten is let pass, two are not.
    assert play(but(n12=LEFT))[5:] == (10, 1, "held") and play(but(n12=LEFT, n20=RIGHT_SIDE))[5:] == (10, 2, "missed")
    # A third of a second beside its picture, or two seconds, is no play and no miss; a tenth is one.
    assert play(true, shift=400)[:4] == (0, 0, 0, "too few told") and play(true, shift=2000)[5:] == (0, 0, "too few lines") and play(true, shift=-100)[3] == "held"
    # Light's way to "held" for nothing: five turns named twice; and a second film begun into the first.
    other = [(100, 900, LEFT)]
    assert [zero for zero, *_ in apart([(20_000, other, None), (0, two, 5)])] == [0, 20_000]
    for bad in ([(0, two, None), (0, two, None)], [(0, two, None), (60_000, two, 5)], [(0, two, None), (7000, other, None)]):
        try:
            apart(bad)
        except SystemExit:
            continue
        raise AssertionError(bad)
    # Told of 150 ms late, the film's beginning is where the bus's own clock has it.
    assert play(true, by_bus=True, shift=200)[3] == "held" and play(true, by_bus=True, shift=400)[0] == 0
    # All wrong and in step stays a play: the lips' own misses never throw it out.
    assert play(true, flip=True)[3] == right_face.SIDES
    assert play([LEFT if who else None for who in true])[3] == "missed"
    assert play(true, unheard=(0, 1, 2))[:4] == (9, 9, 0, "too few told")
    assert play(true, unsettled=(0, 1), late=(2,))[3:5] == ("held", 9)
    # The lips beside it: better on the side that talks, as good as a coin, and with too few read. What the lamp named changes nothing in it.
    fit = lambda right_in: lambda n: (1.0, -1.0) if (order[n] == LEFT) == (n < right_in) else (-1.0, 1.0)
    apart_, coin = "the lips tell them apart: a miss is the rule's", "the lips don't tell them apart: the sound, the picture or the model"
    assert play(true, lips=fit(12)) == (12, 12, apart_) and play([None] * len(order), lips=fit(11)) == (12, 11, apart_)
    assert play(true, lips=fit(6)) == (12, 6, coin) and play(true, lips=fit(9)) == (12, 9, "not clear")
    assert play(true, lips=fit(12), unheard=(0, 1, 2)) == (9, 9, "too few lines with both read")
    # From nought on: a name goes with lips under 0, right or wrong; without lips in the record a right one is lost and a wrong one stays.
    line = lambda who, how, left, right: (zero, who, how, True, {LEFT: left and (left, 2), RIGHT_SIDE: right and (right, 2)})
    seen, none = [line(LEFT, RIGHT, .5, -1.5)] * 10, [line(AWAY, NOT_TOLD, -1.0, -1.2)] * 9
    assert from_nought(seen + none + [line(AWAY, IN_VIEW, .3, -1.0)]) == (10, 10, 0, 10, 1, 0, "held")
    assert from_nought(seen + none + [line(AWAY, IN_VIEW, .3, -1.0)] * 2)[4:] == (2, 0, "missed")
    assert from_nought(seen + none + [line(AWAY, IN_VIEW, -.3, -1.2)] * 5)[4:] == (0, 0, "held")
    assert from_nought(seen + [line(RIGHT_SIDE, SILENT, .2, -1.0)] * 2 + none + none)[1:3] == (10, 2) and from_nought(seen + [line(RIGHT_SIDE, SILENT, .2, -1.0)] * 2 + none + none)[6] == "missed"
    assert from_nought(seen + [line(LEFT, RIGHT, -.5, -1.5)] * 3 + none + none)[:2] == (13, 10) and from_nought(seen + [line(LEFT, RIGHT, -.5, -1.5)] * 3 + none + none)[6] == "missed"
    assert from_nought(seen + [line(LEFT, RIGHT, None, None), line(LEFT, NOWHERE, 1., 1.)] + none + none) == (11, 10, 1, 18, 0, 2, "held")
    assert from_nought(seen[:9] + none + none)[6] == "too few to say" and from_nought(seen + none)[6] == "too few to say"
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("--play", action="append", default=[], metavar="SHEET@HH:MM:SS.mmm")
    ask.add_argument("--sheet", action="append", default=[], metavar="NAME.csv")
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not (asked.files and (asked.play or asked.sheet)):
        ask.error("--sheet or --play, and at least one file")
    plays, ran = [], began(asked.files) if asked.sheet else {}
    for name in asked.sheet:
        film = os.path.splitext(os.path.basename(name))[0]
        if len(ran.get(film, ())) != 1:
            raise SystemExit(f"the film {film} began {len(ran.get(film, ()))} times in this record: give it the files of one play, or --play")
        with open(name, encoding="utf-8-sig", newline="") as sheet:
            plays.append((ran[film][0][0], sheet_of(sheet.read()), ran[film][0][1]))
    for one in asked.play:
        name, _, clock = one.rpartition("@")
        if not name or "." not in clock:
            ask.error("--play is SHEET@HH:MM:SS.mmm, to the thousandth: a second is too coarse for lips")
        at = datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M:%S.%f").replace(tzinfo=day_of.ZONE)
        with open(name, encoding="utf-8-sig", newline="") as sheet:
            plays.append((at.timestamp() * 1000, sheet_of(sheet.read()), None))
    # A minute to either side, as in `right_face.py`.
    since, until = min(at for at, *_ in plays) - 60_000, max(at + sheet[-1][1] for at, sheet, _ in plays) + 60_000
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    return show(judge(rows, surely_wrong.faces_told(asked.files, since, until), plays))


if __name__ == "__main__":
    main()
