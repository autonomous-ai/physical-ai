#!/usr/bin/env python3
"""The transcriber wrote words and the sound model heard no speech: 636 of 3,649 rows of a night (tests-9674, #13331, 8246138009, 1). What does the lamp do with such a line (the PM, 8246307921, 4)?

    python3 -B -I words_by_nobody.py [--from HH:MM] [--to HH:MM] BUS ...      BUS as changed.py, or a day's folder with a file for each topic; no model, no word printed
    python3 -B -I words_by_nobody.py --test

Topics: hearing/line ears/classes call/verdict voice/line thought/step. Each line with words counts once, by its first end.
  nobody heard   the highest speech of `ears/classes` from 3 s before the line to 3 s behind it is under a half, as in tests-9674's count. *Not proof of an empty room: a soft voice can be under it too*
  speech         it is a half and more
  not known      no window was scored there: over the lamp's own voice, or the topic isn't in the record
What the judge made of it, by its last settled `call/verdict`: nobody · the lamp's · somebody's (a person, the phone, themselves, a pet, a radio, the lamp's own voice) · not told.
By the code of `ecb799f106` that decides all the rest. "Nobody": the world takes it back, no program counts it for a person, the thinking reads "nobody spoke". "Somebody's": for the world a person spoke just now, three in a minute
make a busy room, and its words are told to the thinking as said to somebody else. The judge may only say "nobody" where `person_sure` is under 50 (`noise_likelier`), and that number is made of sound that was turned up first.
  answered       a line of the lamp's `answers` it
  a thought      a `thought/step` was begun by it (`cause_id`)
  with the mend  the odds of `person_sure` and of the room as it is multiplied (`both` in heard_unlifted.py, held on 30 December, 878 of 911 noises gone, and in no build yet): "nobody" may be said then
Bars, set before the run, for the hour among people:
  answered: one and more            it matters today, and the mend comes first
  none answered, and of the lines nobody was heard in half and more are somebody's     it fills the room with people who aren't there: worth the mend, after what's heavier
  else                              the judge sorts them out already, and nothing is built for it"""
import argparse, bisect, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, heard_unlifted, why_it_took_them

TOPICS = ("hearing/line", "ears/classes", "call/verdict", "voice/line", "thought/step")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
BESIDE_MS = 3_000
MADE = ("nobody", "the lamp's", "somebody's", "not told")


def lines(bus):
    bus = sorted(bus, key=lambda row: row[0])
    first, verdict, answered, begun, windows, sures = {}, {}, set(), set(), [], {}
    for at, topic, body in bus:
        name = body.get("line")
        if topic == "ears/classes" and body.get("status") == "scored":
            windows.append((at, body["scores"]["speech"]))
        elif topic == "hearing/line" and name and body.get("final") and (body.get("words") or "").strip():
            first.setdefault(name, (at, (body.get("sound") or {}).get("for_ms") or 0, body.get("person_sure")))
        if topic == "hearing/line" and name and body.get("person_sure") is not None:
            # It comes with the line's first end, or with a later telling of the same line: the newest is what is known in the end.
            sures[name] = body["person_sure"]
        elif topic == "call/verdict" and name and body.get("settled"):
            verdict[name] = "the lamp's" if (body.get("called") or {}).get("open") else "nobody" if body.get("said_to") == "nobody" else "somebody's"
        elif topic == "voice/line" and (body.get("text") or "").strip():
            answered.add(body.get("answers"))
        elif topic == "thought/step":
            begun.add(body.get("cause_id"))
    # That script goes by the first end alone, so it's given the number there.
    known = [(at, topic, {**body, "person_sure": sures[body["line"]]} if topic == "hearing/line" and body.get("line") in sures else body) for at, topic, body in bus]
    mend = {one["line"]: one for one in heard_unlifted.lines_of(known)}
    times = [at for at, _ in windows]
    out = []
    for name, (at, ms, sure) in first.items():
        near = [speech for _, speech in windows[bisect.bisect_left(times, at - ms - BESIDE_MS):bisect.bisect_right(times, at + BESIDE_MS)]]
        its, late = mend[name], sure is None and name in sures
        sure = sures.get(name)
        out.append({
            "at": at, "ms": ms, "sure": sure, "late": late,
            "group": "not known" if not near else "speech" if max(near) >= 0.5 else "nobody heard",
            "made": verdict.get(name, "not told"), "answered": name in answered, "thought": name in begun,
            "mend": sure is not None and sure >= 50 and heard_unlifted.both(sure / 100, its["heard"]) < 0.5,
        })
    return out


def report(some, out=print):
    if not some:
        return out("no line with words: NOT COUNTED")
    if all(one["group"] == "not known" for one in some):
        return out("no window of ears/classes beside any line: NOT COUNTED")
    out("| | lines | " + " | ".join(MADE) + " | answered | a thought begun | `person_sure` 50 and more | of these with the mend under it |\n|---|" + "---:|" * 9)
    for group in ("nobody heard", "speech", "not known"):
        its = [one for one in some if one["group"] == group]
        sure = [one for one in its if (one["sure"] or 0) >= 50]
        out(f"| {group} | {len(its)} | " + " | ".join(str(sum(one["made"] == made for one in its)) for made in MADE) + f" | {sum(one['answered'] for one in its)} | {sum(one['thought'] for one in its)} | {len(sure)} | {sum(one['mend'] for one in sure)} |")
    its = [one for one in some if one["group"] == "nobody heard"]
    wrong = [one for one in its if one["made"] in ("somebody's", "the lamp's")]
    out(f"\nnobody heard: {len(its)} of {len(some)}, {100 * len(its) / len(some):.0f} of 100. Of {len(wrong)} not judged as nobody's {sum(one['mend'] for one in wrong)} would be offered \"nobody\" with the mend; {sum(one['sure'] is None for one in wrong)} had no `person_sure` at all, and with {sum(one['late'] for one in wrong)} it came behind the line's first end.")
    if any(one["answered"] for one in its):
        return out("\n**it matters today: the lamp answered where nobody was heard**")
    many = sum(one["made"] == "somebody's" for one in its)
    out("\n**" + ("nobody was heard in any line: nothing to judge" if not its else "worth the mend, after what's heavier" if many * 2 >= len(its) else "the judge sorts them out already: nothing is built") + "**")


def test():
    def line(at, name, sure, speech, said_to, answers=False, thought=False, called=False, late=False):
        rows = [(at + 100 * n, "ears/classes", {"status": "scored", "window": {"start_us": (at - 1_000 + 100 * n) * 1_000, "end_us": (at + 100 * n) * 1_000}, "scores": {"speech": speech}}) for n in range(-4, 1)] if speech is not None else []
        rows.append((at, "hearing/line", {"line": name, "final": True, "words": "three made words", "start_us": (at - 600) * 1_000, "person_sure": sure, "sound": {"for_ms": 500, "over_room_db": 5}}))
        # Read once more: the same line, and there the number is.
        rows.append((at + 700, "hearing/line", {"line": name, "final": True, "words": "three made words", "start_us": (at - 600) * 1_000, "person_sure": sure, "sound": {"for_ms": 500}}))
        if late:
            del rows[-2][2]["person_sure"]
        rows.append((at + 900, "call/verdict", {"line": name, "settled": True, "called": {"open": called}, "said_to": said_to}))
        rows += [(at + 2_000, "voice/line", {"answers": name, "text": "x"})] * answers + [(at + 2_500, "thought/step", {"cause_id": name})] * thought
        return rows
    bus = []
    for n in range(6):
        bus += line(100_000 * n + 50_000, f"noise{n}", 80, 0.05, "person", thought=n == 0, late=n < 2)
    bus += line(1_000_000, "known", 20, 0.05, "nobody") + line(1_100_000, "real", 99, 0.9, "person") + line(1_200_000, "own", 99, None, "own")
    said = []
    report(lines(bus), said.append)
    assert said[1] == "| nobody heard | 7 | 1 | 0 | 6 | 0 | 0 | 1 | 6 | 6 |", said
    assert said[2] == "| speech | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 0 |" and said[3].startswith("| not known | 1 |")
    assert "7 of 9" in said[4] and "0 had no `person_sure` at all, and with 2 it came behind" in said[4] and "worth the mend" in said[5] and "made words" not in "".join(said)
    said.clear()
    report(lines(bus + line(1_300_000, "taken", 80, 0.05, None, answers=True, called=True)), said.append)
    assert "it matters today" in said[-1]
    said.clear()
    report(lines(line(1_000_000, "known", 20, 0.05, "nobody") + line(1_100_000, "real", 99, 0.9, "person")), said.append)
    assert "nothing is built" in said[-1]
    said.clear()
    report(lines(line(1_200_000, "own", 99, None, "own")), said.append)
    assert "NOT COUNTED" in said[-1]
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ways = argparse.ArgumentParser()
    ways.add_argument("--from", dest="since", default="00:00")
    ways.add_argument("--to", dest="until", default="23:59")
    ways.add_argument("bus", nargs="+")
    chosen = ways.parse_args()
    changed.WANTED = TOPICS
    # A record without the topic would say "none", so each has to be there.
    told = list(why_it_took_them.rows(chosen.bus))
    missing = set(TOPICS[:4]) - {topic for _, topic, _ in told}
    if missing:
        sys.exit(f"no {', '.join(sorted(missing))} in it: NOT COUNTED")
    if "thought/step" not in {topic for _, topic, _ in told}:
        print("no thought/step in it: that column says nothing")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    within = (lambda at: chosen.since <= clock(at) <= chosen.until) if chosen.since <= chosen.until else (lambda at: clock(at) >= chosen.since or clock(at) <= chosen.until)
    report([one for one in lines(told) if within(one["at"])])


if __name__ == "__main__":
    main()
