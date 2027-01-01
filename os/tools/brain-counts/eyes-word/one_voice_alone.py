#!/usr/bin/env python3
"""Would "nobody else was heard for a minute" have kept the eyes' rule for "on a call" from being wrong? Counted over a recording. No model, and counts only: no word, no name, no number of a face or a voice, no time of day.

    python3 -B -I one_voice_alone.py RUN...      RUN: a folder with bus.jsonl(.gz), or that file: a line {"t": topic, "at": unix ms, "b": body}
    python3 -B -I one_voice_alone.py --test

"CallCue" says "on_a_call" on "humans/doing_now" when the one face in view talks for 10 of 20 s and the lamp is silent. On the film of a meeting it did so 111 times, and nobody was on a call (#13392 8279076685). It goes, behind 5 January. The PM's thought for a call (8279123625): one voice alone, with pauses, and nobody in the room who answers. This asks the first half of that of the same readings.

**Each reading, by the lines of the minute before it,** as "world/state" ("happened") had them by then, so nothing is used that the lamp learnt later. The first that fits:
- *nobody in view said one*: the eyes looked all through it, and it was nobody they saw
- *two who spoke*: lines of two faces, or of two voice numbers. One person can have two of either, so it is a "may"
- *can't tell who*: a line without a face, and the eyes can't say
- *one alone*: every line by the same one face
- *only sounds*: lines without a word in them, a cough or a knock. Such a line is passed over wherever there are others, whoever it was by
- *no line*: nothing was heard, though the rule saw them talk: silence of the hearing, and no sign that nobody answered
The first three: **somebody else may have been heard.** The last three are **left**: there the fact would not have helped.
Readings with no world/state in the 10 s before them are told apart and count for neither. The rule's readings are known by their sureness, a whole number of twentieths from 0.5 on; the model's isn't.

**The bar, set on 1 January 2027 before any run: at most 5 of 111 left.** More, and the world as it is can't tell a call by this. Fewer earns it a second look and nothing more: the rule goes all the same, for it has never been seen to be right, and **one real call that it gets right belongs beside any bar**. No call is in these films, so this can't show whether a call would be found.
"""
import collections
import gzip
import json
import os
import sys

MINUTE, FRESH, HOLDS, LEAST = 60_000_000, 10_000, 0.5, 20
BAR = (5, 111)
STATE, DOING = "world/state", "humans/doing_now"
ELSE = ("nobody in view said one", "two who spoke", "can't tell who")
LEFT = ("one alone", "only sounds", "no line")
UNKNOWN = "the world not known"


def by_cue(said):
    sure = said.get("confidence") or 0
    return said.get("doing") == "on_a_call" and sure >= HOLDS and abs(sure * 20 - round(sure * 20)) < 1e-4


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz")) if os.path.exists(path))
    with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
        for line in file:
            if STATE not in line[:400] and DOING not in line[:400]:
                continue
            try:
                one = json.loads(line)
                if one["t"] in (STATE, DOING) and isinstance(one["b"], dict):
                    yield one["t"], one["at"], one["b"]
            except (ValueError, KeyError, TypeError):
                continue


def worded(heard):
    return bool(heard.get("words") or heard.get("words_unknown"))


def kind(lines):
    """What the lines of a minute say of who spoke."""
    if not lines:
        return "no line"
    lines = [heard for heard in lines if worded(heard)]
    if not lines:
        return "only sounds"
    if any(heard.get("seen_by") == "nobody_in_view" or heard.get("unseen") for heard in lines):
        return ELSE[0]
    faces = {heard["face"] for heard in lines if heard.get("face")}
    voices = {voice for heard in lines if (voice := (heard.get("sound") or {}).get("voice")) is not None}
    if len(faces) > 1 or len(voices) > 1:
        return ELSE[1]
    return ELSE[2] if any(not heard.get("face") for heard in lines) else "one alone"


def count(messages):
    """By whether the rule said it: how many readings of each kind; of those left by the rule, with how many two were in view within the minute; and how many lines without a word were passed over in the rule's minutes, each once."""
    out, two, passed, starts = {True: collections.Counter(), False: collections.Counter()}, 0, set(), 0
    heard, crowd, last = {}, None, None
    for topic, at, body in messages:
        if topic == STATE:
            if last and body["at_ms"] < last[1]:
                heard, crowd, starts = {}, None, starts + 1  # the lamp began again, and its clock too
            last = (at, body["at_ms"])
            for one in (body.get("happened") or {}).get("entries") or []:
                if one.get("heard") is not None:
                    heard[one["n"]] = (one["since_us"], one["at_us"], one["heard"])
            for n in (body.get("happened") or {}).get("taken_back") or []:
                heard.pop(n, None)
            if (body.get("people_in_view") or 0) > 1:
                crowd = body["at_ms"] * 1000
            continue
        cue = by_cue(body)
        if not last or at - last[0] > FRESH:
            out[cue][UNKNOWN] += 1
            continue
        now = (last[1] + at - last[0]) * 1000
        minute = {n: said for n, (since, until, said) in heard.items() if since <= now and until >= now - MINUTE}
        what = kind(list(minute.values()))
        if cue:
            passed |= {(starts, n) for n, said in minute.items() if not worded(said)}
        out[cue][what] += 1
        two += cue and what in LEFT and crowd is not None and now - crowd <= MINUTE
    return out, two, len(passed)


def verdict(rule):
    left, judged = sum(rule[one] for one in LEFT), sum(rule[one] for one in ELSE + LEFT)
    if judged < LEAST:
        return f"NO VERDICT: the rule spoke {judged} times where the world is known, fewer than {LEAST}"
    if left * BAR[1] > BAR[0] * judged:
        return f"MISSED: {left} of {judged} left, and the bar was {BAR[0]} of {BAR[1]}. The world as it is can't tell a call by this"
    return f"HELD: {left} of {judged} left. Worth a second look and no more: the rule goes, and a real call it gets right belongs beside this"


def told(counted):
    each = [out for out, _, _ in counted]
    rule, rest = (sum((out[cue] for out in each), collections.Counter()) for cue in (True, False))
    print(f"{len(each)} runs\n\n| in the minute before | the rule said \"on a call\" | every other reading |\n|---|---:|---:|")
    for one in ELSE + LEFT + (UNKNOWN,):
        print(f"| {one} | {rule[one]} | {rest[one]} |")
    print(f"| **all** | **{sum(rule.values())}** | **{sum(rest.values())}** |")
    print(f"\n- of those left by the rule, {sum(two for _, two, _ in counted)} had two people in view at some time in that minute")
    print(f"- lines without a word passed over in the rule's minutes: {sum(passed for _, _, passed in counted)}, each counted once")
    if len(each) > 1:
        print("- left, run by run: " + ", ".join(f"{sum(out[True][one] for one in LEFT)} of {sum(out[True][one] for one in ELSE + LEFT)}" for out in each))
    print(f"\n**{verdict(rule)}**")


def test():
    word = {"words": "w"}
    face, other = {"face": "a", "seen_by": "face", **word}, {"face": "b", "seen_by": "face", **word}
    sound = lambda n: {"face": "a", "sound": {"voice": n}, **word}  # noqa: E731
    for lines, what in (([], "no line"), ([face, face], "one alone"), ([face, other], ELSE[1]), ([sound(1), sound(2)], ELSE[1]), ([sound(1), sound(1)], "one alone"),
                        ([face, word], ELSE[2]), ([face, {"words_unknown": True}], ELSE[2]), ([face, {"seen_by": "not_looked", **word}], ELSE[2]),
                        ([other, face, {"seen_by": "nobody_in_view", **word}], ELSE[0]), ([face, {"unseen": True, **word}], ELSE[0]),
                        ([{}], "only sounds"), ([{"seen_by": "nobody_in_view"}], "only sounds"), ([face, {}], "one alone"), ([face, {"unseen": True}], "one alone")):
        assert kind(lines) == what, (lines, what)
    call = lambda sure: {"doing": "on_a_call", "confidence": sure}  # noqa: E731
    assert by_cue(call(0.5)) and by_cue(call(0.55)) and not by_cue(call(0.45)) and not by_cue(call(0.6137)) and not by_cue({"doing": "working", "confidence": 0.5})
    # The wall clock is ahead of the lamp's own by 1,000,000 ms.
    state = lambda at, *entries, **more: (STATE, 1_000_000 + at, {"at_ms": at, "happened": {"entries": [{"n": n, "since_us": a * 1000, "at_us": b * 1000, "heard": said} for n, a, b, said in entries]}, **more})  # noqa: E731
    cue = lambda at: (DOING, 1_000_000 + at, call(0.55))  # noqa: E731
    one = lambda *messages: count(messages)[0][True]  # noqa: E731
    assert one(cue(5)) == {UNKNOWN: 1}
    assert one(state(100_000), cue(111_000)) == {UNKNOWN: 1}
    # A minute back, from a line's end, and by the lamp's clock.
    gone = state(100_000, (1, 30_000, 40_000, {"seen_by": "nobody_in_view", **word}), (2, 90_000, 95_000, face))
    assert one(gone, cue(100_000)) == {ELSE[0]: 1}
    assert one(gone, cue(100_001)) == {"one alone": 1}
    # What the lamp learnt later isn't used, and what it took back isn't either.
    late = state(103_000, (2, 90_000, 95_000, {"seen_by": "nobody_in_view", **word}))
    assert one(gone, cue(101_000), late, cue(104_000)) == {"one alone": 1, ELSE[0]: 1}
    back = (STATE, 1_103_000, {"at_ms": 103_000, "happened": {"entries": [], "taken_back": [2]}})
    assert one(gone, back, cue(104_000)) == {"no line": 1}
    # A line that fell out of the list still counts; one from before a new start doesn't.
    assert one(gone, state(103_000), cue(104_000)) == {"one alone": 1}
    assert one(gone, state(2_000), cue(3_000)) == {"no line": 1}
    assert count([state(100_000, people_in_view=2), state(101_000, people_in_view=1), cue(102_000)])[1] == 1
    assert count([gone, (DOING, 1_100_500, {"doing": "working", "confidence": 0.9})])[0][False] == {"one alone": 1}
    cough = state(100_000, (1, 90_000, 91_000, {}), (2, 92_000, 93_000, face), (3, 94_000, 95_000, {"seen_by": "nobody_in_view"}))
    assert count([cough, cue(100_500), cue(105_000)]) == ({True: {"one alone": 2}, False: {}}, 0, 2)
    many = lambda left, rest: collections.Counter({"one alone": left, ELSE[1]: rest})  # noqa: E731
    assert verdict(many(5, 106)).startswith("HELD") and verdict(many(6, 105)).startswith("MISSED") and verdict(many(0, 19)).startswith("NO VERDICT")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1 and not any(one.startswith("-") for one in sys.argv[1:]):
        told([count(rows(name)) for name in sys.argv[1:]])
    else:
        sys.exit(__doc__)
