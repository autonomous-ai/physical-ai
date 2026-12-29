#!/usr/bin/env python3
"""Does it get a word in when it should? (#13080: 27 wishes to say something in an hour among people, one heard)

    python3 -B a_word_in.py [--from HH:MM] [--to HH:MM] BUS [...]        BUS is what into_a_talk.py reads. No model. Counts, clocks and seconds: no words, no ids
    python3 -B a_word_in.py --test

Most wishes that nobody hears are rightly unheard: there was nobody it was for, or it had been said or asked, or the talk itself had it. Those are counted and left. What is left is what only the
*moment* stood against: others were talking, somebody spoke first, it came too late. Of each such thing, once (a wish of the same thing within ten minutes is the same one, as into_a_talk.py has it):

  room       when nobody's line was open for so many seconds, for the first time after it was let go (`hearing/turn`; a line that isn't renewed for half a second is over)
  heard      whether the thing began to sound within ten minutes, and how long after that room came
  somebody   how many people were in view as the room came (`world/state`)

**What it is measured by:** of the things for which there was room within two minutes, with somebody in view, how many were heard within ten seconds of it. The bar is 9 of 10, and it says nothing below ten such things. The room is
told at 2, 4 and 8 s of quiet, as nobody has said yet how long people have to be quiet for a guest to say something: the count shows it, and no number of it goes into the lamp."""
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import into_a_talk as talk
import is_it_true as truth

truth.TOPICS |= {"hearing/turn"}
RIGHTLY = {"nobody_it_is_for": "nobody it was for", "asked_before": "said or asked before", "already_said": "said or asked before", "the_talks": "the talk itself had it", "unsaid": "thought better of",
           "not_now": "thought better of", "only_marks": "a move did for it", "held": "somebody is in need", "on_a_call": "on the phone", "not_offered": "nothing to offer"}
QUIETS, WITHIN, AFTER, SOON = (2.0, 4.0, 8.0), 600.0, 120.0, 10.0


def quiet_from(turns, until):
    """The stretches in which nobody's line was open."""
    out, last = [], None
    for at, state in turns:
        if last is not None and at > last:
            out.append((last, at))
        # Ended it is over at once; else it is good for half a second, unless it is said again.
        last = at if state == "ended" else max(last or 0, at + 0.5)
    return out + ([(last, until)] if last is not None and until > last else [])


def read(told):
    told = sorted(told, key=lambda row: row[0])
    remarks, _ = talk.day(told)
    turns = [(at, body.get("state")) for at, topic, body in told if topic == "hearing/turn"]
    people = [(at, body.get("people_in_view") or 0) for at, topic, body in told if topic == "world/state"]
    quiets = quiet_from(turns, told[-1][0]) if told else []
    in_view = lambda at: next((many for when, many in reversed(people) if when <= at), None)
    ends, things = collections.Counter(), []
    for one in remarks:
        end = one["end"]
        ends[end] += 1
        if end == talk.HEARD or end in RIGHTLY or end is None:
            continue
        if any(talk.same(one["words"], old["words"]) and one["at"] - old["at"] < WITHIN for old in things):
            continue
        again = [new for new in remarks if new["end"] == talk.HEARD and 0 <= new["over"] - one["at"] < WITHIN and talk.same(one["words"], new["words"])]
        room = {}
        for least in QUIETS:
            at = next((max(begin, one["over"]) for begin, end_ in quiets if end_ - max(begin, one["over"]) >= least), None)
            if at is not None and at - one["over"] <= AFTER:
                room[least] = (at + least - one["over"], in_view(at + least))
        things.append({**one, "why": end, "heard": min((new["over"] for new in again), default=None), "room": room, "talks": not any(begin <= one["over"] < end_ for begin, end_ in quiets)})
    return ends, things


def tell(told):
    ends, things = read(told)
    print(f"{sum(ends.values())} wishes of its own to say something, {ends[talk.HEARD]} heard")
    rightly = collections.Counter()
    for end, many in ends.items():
        rightly[RIGHTLY.get(end, "-")] += many * (end in RIGHTLY)
    print("rightly unheard: " + (" · ".join(f"{name} {many}" for name, many in rightly.most_common() if many) or "none") + f"; no end told: {ends[None]}")
    print("only the moment stood against: " + (" · ".join(f"{end} {many}" for end, many in ends.most_common() if end and end not in RIGHTLY and end != talk.HEARD) or "none") + f"; {len(things)} different things\n")
    print("| quiet for | room within two minutes | the middle, s | with somebody in view | of those heard within 10 s of it | heard at all, in ten minutes |\n|---:|---:|---:|---:|---:|---:|")
    got = {}
    for least in QUIETS:
        had = [one for one in things if least in one["room"]]
        waits = sorted(one["room"][least][0] for one in had)
        seen = [one for one in had if one["room"][least][1]]
        soon = [one for one in seen if one["heard"] is not None and one["heard"] - one["over"] <= one["room"][least][0] + SOON]
        got[least] = (len(had), len(seen), len(soon))
        print(f"| {least:g} s | {len(had)} of {len(things)} | {waits[len(waits) // 2] if waits else 0:.0f} | {len(seen)} | **{len(soon)}** | {sum(one['heard'] is not None for one in seen)} |")
    print("\n" + ("Under ten things with room and somebody there: it says nothing yet." if got[4.0][1] < 10 else f"By 4 s of quiet: {got[4.0][2]} of {got[4.0][1]}, bar 9 of 10."))
    print("\n| let go at | as | its voice asked | somebody was speaking just then | room after 2 · 4 · 8 s of quiet, s | heard after, s |\n|---|---|---:|---|---|---:|")
    for one in things[:60]:
        rooms = " · ".join(f"{one['room'][least][0]:.0f}" + ("" if one["room"][least][1] else " (nobody in view)") if least in one["room"] else "-" for least in QUIETS)
        heard = f"{one['heard'] - one['over']:.0f}" if one["heard"] is not None else "-"
        print(f"| {truth.clock(one['over'])} | {one['why']} | {one['asked']} | {'yes' if one['talks'] else 'no'} | {rooms} | {heard} |")
    return got


def test():
    told = [(0, "world/state", {"people_in_view": 1})]
    speak = lambda begin, end: told.extend([(begin + n / 10, "hearing/turn", {"line": "l", "state": "speaking"}) for n in range(int((end - begin) * 10))] + [(end, "hearing/turn", {"line": "l", "state": "ended"})])

    def wish(n, at, what, end):
        told.append((at, "act/request", {"id": f"t{n}", "from": "thought", "action": {"kind": "talk", "what": what}}))
        if end == talk.HEARD:
            told.extend([(at + 1, "mind/decision", {"cause_id": f"t{n}", "says": [f"s{n}"]}), (at + 2, "act/progress", {"id": f"s{n}", "kind": "speech", "status": "started"})])
        else:
            told.append((at + 1, "mind/decision", {"cause_id": f"t{n}", "quiet": end}))
    speak(1, 30)
    wish(1, 10, "ask about the green umbrella", talk.OTHERS)
    speak(33, 50)                                           # three seconds of quiet, and then five
    speak(55, 60)
    wish("1-again-1", 51, "ask about the green umbrella", talk.HEARD)
    speak(70, 205)
    wish(2, 80, "tell them about the pigeon outside", talk.OTHERS)          # nobody is quiet for two minutes
    wish(3, 210, "praise the wooden drawing", "nobody_it_is_for")
    told.append((230, "world/state", {"people_in_view": 0}))
    speak(231, 240)
    wish(4, 235, "wonder whose jacket hangs there", "superseded")
    told.append((300, "world/state", {"people_in_view": 0}))
    ends, things = read(told)
    assert ends == {talk.HEARD: 1, "nobody_it_is_for": 1, talk.OTHERS: 1, "superseded": 1}, ends
    by = {one["why"]: one for one in things}
    # The kept thing is one with its first asking, so it has its end and stands among the heard: into_a_talk.py says how long it waited.
    assert by[talk.OTHERS]["room"].get(4.0) is None and by[talk.OTHERS]["talks"], by
    assert round(by["superseded"]["room"][4.0][0]) == 8 and by["superseded"]["room"][4.0][1] == 0, by["superseded"]
    assert tell(told)[4.0] == (1, 0, 0)
    print("\nok")


def main(argv):
    bounds = {"--from": "00:00", "--to": "99:99"}
    while argv and argv[0] in bounds:
        bounds[argv[0]], argv = argv[1], argv[2:]
    if not argv:
        sys.exit(__doc__)
    for path in argv:
        tell([row for row in truth.rows(path) if bounds["--from"] <= truth.clock(row[0])[:5] < bounds["--to"]])


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
