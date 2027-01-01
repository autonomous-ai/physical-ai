#!/usr/bin/env python3
"""Somebody speaks to the lamp while it talks. Its words are there 0.1 to 0.3 s behind theirs, and the line is over only after 3.4 to 5.7 s (Pipeline on #13392, 8272281701). What holds it open?

    python3 -B -I over_its_voice.py RUN...        folders with cases.jsonl(.gz) and bus.jsonl(.gz), our own played lists
    python3 -B -I over_its_voice.py --test

Counted: what one voice says in a case (its sentences within 1.5 s of each other are one) over at least 0.2 s of the lamp's own sound (`speaker/played`), with nobody else speaking within 3 s behind it, whose line the lamp took for itself. From the
speaker's last sound, by the list, to the end of the line, in two parts: the ear still hears speech in it (its last speech, `request_cut.last_speech`), and then it's quiet: the pause, and whoever is asked about it.
Late is a line over after 1.5 s and more. What held it, the larger of the two parts:
  speech heard on, the lamp sounding       more than half of that time the lamp itself still sounded: its own voice kept the line open
  speech heard on, the lamp silent         the room, or somebody in no list
  quiet, "they may go on"                  the first the mind said of the last pause was no, however it ended
  quiet, no answer, or a late one          it said yes, or nothing
Numbers alone, no model, never a word. A list without one `call/pause` is left out, as it can't say what was asked.
Bar, set on 1 January before any run: whichever makes at least half of the late ones is the piece. Under 10 late ones: NOT COUNTED."""
import collections, json, os, statistics, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import request_cut
from request_cut import BEFORE_MS, BEHIND_MS, SAYS_ON_MS, TOPICS, NoPauses, last_speech, opened

OVER_MS, LATE_MS, SILENT_MS, HEARD = 200, 1_500, 500, 0.001
HELD = ("speech heard on, the lamp sounding", "speech heard on, the lamp silent", 'quiet, "they may go on"', "quiet, no answer, or a late one")


def pieces_of(said):
    """(since, until) of what each voice says in one go, where nobody else speaks right behind it."""
    said = sorted((one for one in said if one.get("from") and one.get("to") and one.get("voice")), key=lambda one: one["from"])
    pieces = []
    for one in said:
        mine = next((piece for piece in reversed(pieces) if piece[2] == one["voice"]), None)
        if mine and one["from"] <= mine[1] + SAYS_ON_MS:
            mine[1] = max(mine[1], one["to"])
        else:
            pieces.append([one["from"], one["to"], one["voice"]])
    return [(since, until) for since, until, voice in pieces if not any(one["voice"] != voice and one["to"] > until and one["from"] < until + BEHIND_MS for one in said)]


def sounded_until(played, last):
    """When the lamp's own sound around `last` was over; a gap under half a second is none."""
    until = None
    for start, end in played:
        if until is not None and start > until + SILENT_MS:
            if until >= last:
                break
            until = None
        if start <= last + SILENT_MS or until is not None:
            until = max(until or end, end)
    return max(last, until or last)


def held_by(heard_on, quiet, sounded, said):
    if heard_on >= quiet:
        return HELD[0] if 2 * sounded >= heard_on else HELD[1]
    return HELD[2] if said == "no" else HELD[3]


def lines_of(run):
    pieces, began, ended, said, taken, played, offs, pauses, spoke = [], {}, {}, collections.defaultdict(dict), {}, [], [], 0, {}
    with opened(run, "cases.jsonl") as file:
        for text in file:
            pieces += pieces_of(json.loads(text).get("said") or [])
    with opened(run, "bus.jsonl") as file:
        for text in file:
            if '"speaker/played"' not in text[:60] and not any(topic in text[:60] for topic in TOPICS):
                continue
            row = json.loads(text)
            topic, at, body = row["t"], row["at"], row["b"]
            line = body.get("line")
            if topic == "speaker/played":
                if (body.get("level") or 0) > HEARD:
                    played.append((body["start_us"] / 1_000, body["end_us"] / 1_000))
                continue
            if topic.startswith("call/") and body.get("at_us"):
                offs.append(at - body["at_us"] / 1_000)
            if topic.startswith("hearing/"):
                last_speech(body, spoke)
            if topic == "hearing/line":
                if body.get("start_us") is not None:
                    began.setdefault(line, body["start_us"] / 1_000)
            elif topic == "hearing/turn":
                if body.get("state") == "ended":
                    ended.setdefault(line, at)
            elif topic == "call/pause":
                pauses += 1
                if body.get("until_us") and body.get("finished") in ("yes", "no"):
                    said[line].setdefault(body["until_us"] / 1_000, body["finished"])
            elif body.get("settled"):
                taken[line] = bool((body.get("called") or {}).get("open"))
    if not pauses:
        raise NoPauses
    off = statistics.median(offs)
    played = sorted((start + off, end + off) for start, end in played)
    for since, last in pieces:
        if sum(max(0, min(end, last) - max(start, since)) for start, end in played) < OVER_MS:
            continue
        shares = {line: min(last, spoke[line][0] + off) - max(since, start + off) for line, start in began.items() if line in ended and line in spoke}
        line = max(shares, key=shares.get, default=None)
        if line is None or shares[line] <= 0 or not taken.get(line):
            yield None
            continue
        told, until = ended[line], spoke[line][0]
        heard_on = max(0, until + off - last)
        answers = [answer for at, answer in sorted(said[line].items()) if at + off >= last - BEFORE_MS]
        sounded = sounded_until(played, last) - last
        yield {"over": told - last, "heard_on": heard_on, "quiet": told - last - heard_on, "sounded": sounded, "held": held_by(heard_on, told - last - heard_on, min(sounded, heard_on), answers[-1] if answers else None)}


def report(some, out=print):
    middle = lambda its: f"{statistics.median(its) / 1000:.1f}" if its else "-"
    its = [one for one in some if one]
    late = [one for one in its if one["over"] >= LATE_MS]
    out(f"said over the lamp's own voice, nobody behind: {len(some)}, taken for the lamp's {len(its)}, late {len(late)}\n")
    out("| held open by | late | of 100 | over, s, middle | speech heard on | then quiet | the lamp sounded on |\n|---|---:|---:|---:|---:|---:|---:|")
    count = collections.Counter(one["held"] for one in late)
    for held in HELD:
        rows = [one for one in late if one["held"] == held]
        out(f"| {held} | {len(rows)} | {100 * len(rows) / max(1, len(late)):.0f} | " + " | ".join(middle([one[key] for one in rows]) for key in ("over", "heard_on", "quiet", "sounded")) + " |")
    held, many = count.most_common(1)[0] if count else (None, 0)
    out("\n**" + (f"NOT COUNTED, {len(late)} late" if len(late) < 10 else f"the piece: {held}" if 2 * many >= len(late) else "no piece by this") + "**")


def test():
    start = 1_798_430_000_000
    say = lambda since, end, voice: {"from": start + since, "to": start + end, "voice": voice, "words": "a secret"}
    play = lambda since, end: {"t": "speaker/played", "at": start + end, "b": {"start_us": since * 1_000, "end_us": end * 1_000, "level": 0.2}}
    cases, rows = [], []

    def case(at, lamp_until, heard_until, over, answer, more=(), yes=True):
        cases.append({"said": [say(at + 1_000, at + 2_000, "A"), *more]})
        rows.extend([play(at + since, at + since + 20) for since in range(0, lamp_until, 20)])
        rows.extend([{"t": "hearing/line", "at": start + at + 1_500, "b": {"line": str(at), "start_us": (at + 900) * 1_000}}, {"t": "call/verdict", "at": start + at + over, "b": {"line": str(at), "settled": True, "called": {"open": yes}, "at_us": (at + over) * 1_000}},
                     {"t": "hearing/turn", "at": start + at + over, "b": {"line": str(at), "state": "ended", "since_us": (at + over) * 1_000}},
                     {"t": "hearing/line", "at": start + at + over + 100, "b": {"line": str(at), "final": True, "start_us": (at + 900) * 1_000, "sound": {"for_ms": heard_until - 900}}}])
        if answer:
            rows.extend({"t": "call/pause", "at": start + at + over - 100, "b": {"line": str(at), "until_us": (at + heard_until) * 1_000, "finished": one, "at_us": (at + over - 100) * 1_000}} for one in ((answer, "yes") if answer == "no" else (answer,)))

    case(0, 6_000, 5_500, 6_200, "yes")  # its own voice holds it
    case(20_000, 2_200, 5_500, 6_200, "yes")  # it fell silent, and something is heard on
    case(40_000, 2_200, 2_100, 6_000, "no")
    case(60_000, 2_200, 2_100, 5_000, "yes")
    case(80_000, 2_200, 2_000, 2_600, "yes")  # in time
    case(100_000, 2_200, 2_000, 2_600, "yes", yes=False)  # not taken
    case(120_000, 2_200, 2_000, 2_600, "yes", more=[say(122_500, 125_000, "B")])  # somebody right behind: not counted, and B spoke over nothing
    case(140_000, 900, 2_000, 6_000, "yes")  # the lamp was silent before they spoke
    with tempfile.TemporaryDirectory() as run:
        for name, its in (("cases.jsonl", cases), ("bus.jsonl", rows)):
            with open(os.path.join(run, name), "w") as file:
                file.write("\n".join(map(json.dumps, its)) + "\n")
        got = list(lines_of(run))
        said = []
        with open(os.path.join(run, "bus.jsonl"), "w") as file:
            file.write("\n".join(json.dumps(row) for row in rows if row["t"] != "call/pause") + "\n")
        try:
            list(lines_of(run))
            raise AssertionError("a list without call/pause was counted")
        except NoPauses:
            pass
    assert [one and one["held"] for one in got] == [*HELD, HELD[3], None], got
    assert [(one["over"], one["heard_on"], one["quiet"], one["sounded"]) for one in got[:2]] == [(4_200, 3_500, 700, 4_000), (4_200, 3_500, 700, 200)], got[:2]
    for some, wanted in (([got[0]] * 6 + [got[2]] * 5, "the piece: " + HELD[0]), (got[:4] * 5, "no piece"), (got, "NOT COUNTED, 4")):
        said = []
        report(some, said.append)
        assert wanted in said[-1] and "secret" not in "".join(said), said
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        request_cut.requests_of = lines_of
        report(request_cut.all_of(sys.argv[1:]))
    else:
        sys.exit(__doc__)
