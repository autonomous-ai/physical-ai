#!/usr/bin/env python3
"""A line judged to be a radio's or a television's keeps the room "busy" today, as if people talked. May `pai-world` take it for nobody's? Only if it isn't people's after all: else the
lamp thinks a room quiet in which they talk, and speaks into it.

    radio_or_person.py [--day YYYY-MM-DD --from HH:MM --to HH:MM] [--without HH:MM-HH:MM ...] BUS...
    radio_or_person.py --test

Of each line judged `radio`, by the last word on it, whether something says that a person said it: its voice, by the ears' number where it is known (`sure` 99), is one that also said a line for the lamp.
Shown, and no sign: somebody's lips in view fit it, as those of people who said nothing fitted a loudspeaker's lines in 39 and 21 of 100 (Look-up, 8221907288 on #13196), so a real television would fail by them; a voice that was elsewhere
judged to talk to somebody, as either judgment may be the wrong one; a line right behind a person's. And how many minutes of the stretch only such lines had kept busy.
**`--without`** takes out the times in which our own lists were played: there people's lines and a television's come out of one loudspeaker, some in one voice.

**Bars, set before any run (30 Dec 2026), from 20 such lines on whose voice is known, as of the others nothing could say it:**
  of a person after all   at most 1 in 20     more, and nothing is changed
  worth it                minutes with nothing but radio lines in the last minute at least 1 in 20 of those in which anybody spoke; fewer, and it isn't worth a change
Reads `world/state`. No word, no name, no id is printed.
"""
import argparse, collections, datetime, glob, sys

from facts_moved import ICT, read

MINUTE = 60_000_000
SURE = 99  # HeardSound::SURE: from here on a number is known; under it, or with no word on it, it proves nothing


def lines(rows):
    """Each line once, by its id, as it stood last: when it ended, whom it was for, its voice, whether lips fitted. And the first and last moment told."""
    out, span, begun, was = {}, [None, None], 0, None
    for topic, _, body in rows:
        told = body.get("happened") if topic == "world/state" else None
        if not told or not body.get("at_ms"):
            continue
        at = body["at_ms"]
        if was is not None and at < was:
            begun += 1
        was = at
        if span[0] is None:
            span[0] = at
        span[1] = at
        verdicts = {one["ref"]: one for one in told["entries"] if one.get("judged")}
        for one in told["entries"]:
            heard = one.get("heard")
            if not heard:
                continue
            sound, last = heard.get("sound") or {}, verdicts.get(one["ref"], one)
            before = out.get((begun, one["ref"]), {})
            voice = sound.get("voice") if (sound.get("sure") or 0) >= SURE else None
            out[begun, one["ref"]] = {"at": one["at_us"], "to": last.get("said_to") or before.get("to"), "lamp": last.get("to_the_lamp") or before.get("lamp"),
                                      "voice": voice if voice is not None else before.get("voice"), "lips": bool(heard.get("face")) or before.get("lips", False)}
    return out, span


def count(rows, without=()):
    """`without`: [(from, to)] in ms, left out."""
    out_of = lambda at_us: any(since * 1000 <= at_us < until * 1000 for since, until in without)
    all_, span = lines(rows)
    if span[0] is None:
        sys.exit("NOTHING READ: no world/state with a list in that stretch")
    every = sorted((one for one in all_.values() if not out_of(one["at"])), key=lambda one: one["at"])
    radio = [one for one in every if one["to"] == "radio"]
    people = {one["voice"] for one in every if one["voice"] is not None and one["to"] != "radio" and one["lamp"]}
    talkers = {one["voice"] for one in every if one["voice"] is not None and one["to"] in ("person", "phone")}
    signs = collections.Counter()
    for one in radio:
        signs["lips"] += one["lips"]
        signs["voice"] += one["voice"] in people
        signs["talker"] += one["voice"] in talkers
        signs["numbered"] += one["voice"] is not None
        signs["behind"] += any(other["to"] in ("person", "phone") and 0 < one["at"] - other["at"] <= 10_000_000 for other in every)
    spoken = [one for one in every if one["to"] not in ("nobody", "own")]
    busy = alone = 0
    for at in range(span[0] * 1000, span[1] * 1000, 1_000_000):
        if out_of(at):
            continue
        near = [one["to"] for one in spoken if 0 <= at - one["at"] < MINUTE]
        busy += bool(near)
        alone += bool(near) and all(to == "radio" for to in near)
    n, minutes = len(radio), lambda seconds: seconds / 60
    out = [f"{(span[1] - span[0]) / 3_600_000:.2f} h, {len(every)} lines: " + ", ".join(f"{to or 'not said'} {k}" for to, k in collections.Counter(one["to"] for one in every).most_common()),
           "", "| of the lines judged a radio's | |", "|---|---:|", f"| all | {n} |", f"| with a voice that is known | {signs['numbered']} |", f"| **the voice of one who spoke to the lamp: a person after all** | **{signs['voice']}** |",
           f"| a voice also judged to talk to somebody, no sign | {signs['talker']} |", f"| somebody's lips in view fit, no sign | {signs['lips']} |", f"| within 10 s behind a person's line, proves nothing | {signs['behind']} |", "",
           f"Somebody spoke within the last minute: {minutes(busy):.1f} min; nothing but a radio: {minutes(alone):.1f} min", ""]
    harm = "too few lines" if n < 20 else "too few with a voice that is known" if signs["numbered"] < 20 else "HELD" if signs["voice"] * 20 <= signs["numbered"] else "MISSED"
    worth = "nobody spoke" if not busy else "HELD" if alone * 20 >= busy else "MISSED"
    return "\n".join(out + [f"a person after all, at most 1 in 20: **{harm}** · worth it, at least 1 minute in 20: **{worth}**"])


def test():
    def heard(n, second, to, voice=None, face=None, **more):
        sound = {"for_ms": 700, **({"voice": voice, "sure": 99} if voice is not None else {}), **more}
        return {"n": n, "kind": "heard", "ref": f"l-{n}", "at_us": second * 1_000_000, "since_us": 1, "said_to": to, "heard": {"sound": sound, **({"face": face} if face else {})}}
    state = lambda second, entries: ("world/state", 0, {"at_ms": second * 1000, "happened": {"n": 99, "entries": entries}})
    radio = [heard(n, 100 + n * 10, "radio", voice=7) for n in range(1, 25)]
    told = count([state(10, []), state(400, radio), state(600, radio)])
    assert "| all | 24 |" in told and "**0**" in told and "nothing but a radio: 4.8 min" in told and told.count("**HELD**") == 2, told
    # The same voice called the lamp by its name: all of it was a person.
    mine = {**heard(50, 380, None, voice=7), "to_the_lamp": True}
    told = count([state(10, []), state(400, [*radio, mine])])
    assert "**24**" in told and "**MISSED** · " in told, told
    # A guess of a voice is no sign, nor are lips; and a later word on a line is the last.
    told = count([state(10, []), state(400, [*radio, {**mine, "heard": {"sound": {"voice": 7, "sure": 40}}}, heard(60, 390, "radio", face="f1"), heard(61, 391, "radio"),
                                            {"n": 62, "kind": "judged", "ref": "l-61", "at_us": 392_000_000, "since_us": 1, "judged": {"open": False}, "said_to": "person"}])])
    assert "| all | 25 |" in told and "**0**" in told and "fit, no sign | 1 |" in told and "person 1" in told, told
    # A real television, and somebody who says nothing before it, whose lips fit in every fourth line, and one line of it was taken for somebody's: still a television.
    told = count([state(10, []), state(400, [*(heard(n, 100 + n * 10, "radio", voice=7, face="f1" if n % 4 == 0 else None) for n in range(1, 25)), heard(70, 395, "person", voice=7, face="f1")])])
    assert "**0**" in told and "fit, no sign | 6 |" in told and "somebody, no sign | 24 |" in told and told.count("**HELD**") == 2, told
    # Where no voice is known, nothing could have said that it was a person.
    told = count([state(10, []), state(400, [heard(n, 100 + n * 10, "radio") for n in range(1, 25)])])
    assert "after all, at most 1 in 20: **too few with a voice that is known**" in told, told
    # A list was played in the middle: neither its lines nor its minutes count.
    told = count([state(10, []), state(400, [*radio, mine]), state(600, [])], [(375_000, 500_000)])
    assert "| all | 24 |" in told and "**0**" in told and "nothing but a radio: 4.4 min" in told, told
    told = count([state(10, []), state(400, [*radio, {**mine, "heard": {"sound": {"voice": 7}}}])])
    assert "**0**" in told, told
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--without", action="append", default=[], metavar="HH:MM-HH:MM")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    start = end = None
    if args.without and not args.day_:
        parser.error("--without needs --day")
    clock = lambda text: datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000
    if args.day_:
        start, end = clock(args.from_), clock(args.to_)
    print(count(read(sorted(p for path in args.files for p in (glob.glob(path) or [path])), start, end), [tuple(map(clock, one.split("-"))) for one in args.without]))


if __name__ == "__main__":
    main()
