#!/usr/bin/env python3
"""Row `pai-think`, for an hour with nobody there: "Has a new thought each time, about what is really there, and does something about it now and then." No model is asked, nothing is written.

    python3 -B alone_hour.py FILE_OR_FOLDER...        all that is in it, also over midnight
    python3 -B alone_hour.py --test

FILE is what restless.py reads, with `body/joint_states` and `thought/step` in it. It prints counts, seconds, times of day and the names of the lamp's own acts: no word, no id.

- **A new thought:** its `thought` line isn't, word for word, one that it had before in this hour. "nothing" and an empty line are no thought and are counted for themselves.
  *That is the least one may ask:* the same thing in other words counts as new here. So next to it stands how many of its words were in none of the ten thoughts before.
- **About what is really there:** not shown here. How many of them had a fresh picture (`seen_at_us` moved on since the thought before) is only what it could have gone by.
- **Does something now and then:** moves by the joints (how_big.py), and the acts, looks, words, notes and look-ups that it wished (`actions`).

**Bars, written before any run,** for the hour alone: 6 to 12 unasked moves of 5 cm or more, and not none · 9 of 10 thoughts new · more than half of the minutes still"""
import collections
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import how_big
import whence

restless = how_big.restless
NONE, BEFORE = {"", "nothing", "nothing new", "none", "no thought"}, 10
MOVES, NEW, STILL = (6, 12), 0.9, 0.5


def words(text):
    return re.findall(r"[^\W_]+", (text or "").lower())


def thoughts(steps):
    """Of the steps in order: how many, without a thought, with one had before word for word, with a fresh picture, the share of new words of each, and what they wished."""
    out, had, last, shares, wished, seen = collections.Counter(), set(), collections.deque(maxlen=BEFORE), [], collections.Counter(), None
    for body in steps:
        out["all"] += 1
        its = words((body.get("answers") or {}).get("thought"))
        text = " ".join(its)
        if body.get("seen_at_us") and body["seen_at_us"] != seen:
            seen, out["fresh"] = body["seen_at_us"], out["fresh"] + 1
        for kind in {action.get("kind") for action in body.get("actions") or [] if not action.get("answers")}:
            wished[kind] += 1
        if text in NONE:
            out["none"] += 1
            continue
        out["again"] += text in had
        lately = set().union(*last) if last else set()
        shares.append(sum(one not in lately for one in its) / len(its))
        had.add(text)
        last.append(set(its))
    return out, sorted(shares), wished


def minutes_of(found, moves):
    """[minutes with joints for half of them or more, still ones], wherever people were: `how_big.still_minutes` wants `world/state` for that, and a recording may lack it."""
    whole = [row for row in found if row[1] != "world/state"]
    whole += [(minute * restless.MINUTE, "world/state", "") for minute in {at // restless.MINUTE for at, topic, _ in found if topic == how_big.JOINTS}]
    return how_big.still_minutes(whole, moves).get("", [0, 0])[:2]


def tell(found):
    steps = [body for _, topic, body in found if topic == "thought/step"]
    times = [at for at, topic, _ in found if topic == "thought/step"]
    moves, seconds, breath = how_big.measure(found)
    if not steps or not seconds:
        sys.exit(f"{len(steps)} thoughts and {seconds:.0f} s of joints: nothing is shown")
    minutes = how_big.still_minutes(found, moves)
    if not any(topic == "world/state" for _, topic, _ in found):
        print("*No `world/state` in the recording: \"nobody\" in the next table is only what it says where nothing is known. That the room was empty has to come from its pictures.*\n")
    whence.tell(found)
    hours = max(times[-1] - times[0], 1) / 3_600_000
    out, shares, wished = thoughts(steps)
    held = out["all"] - out["none"]
    new = (held - out["again"]) / out["all"]
    print(f"\nof {out['all']} thoughts, {out['all'] / hours:.0f} an hour: {out['none']} say that they think nothing, {out['again']} are one it had before word for word, so **{100 * new:.0f} of 100 are new**; "
          f"of a thought's words {100 * how_big.share(shares, .5):.0f} of 100 in the middle were in none of the {BEFORE} before; {out['fresh']} had a fresh picture")
    print("it wished, an hour: " + (" · ".join(f"{kind} {n / hours:.0f}" for kind, n in wished.most_common()) or "nothing") + "\n")
    known = restless.ours()
    how_big.show(moves, seconds, breath, how_big.held(found), minutes, how_big.after(moves, [one[1] / 1000 for one in restless.count(found)[0] if one[2] == "moves"]), known)
    seen = sum(one[3] >= how_big.SEEN_CM for one in moves if one[1] not in (restless.PERSON, restless.ANSWER)) / (seconds / 3600)
    its, still = minutes_of(found, moves)
    calm = still / its if its else 0
    said = lambda ok: "held" if ok else "missed"
    print(f"\n**The bars:** moves of 5 cm or more {seen:.0f} an hour, {said(MOVES[0] <= seen <= MOVES[1])} · new thoughts {100 * new:.0f} of 100, {said(new >= NEW)} · still minutes {still} of {its}, {said(calm > STILL) if its else 'not shown'}")
    return seen, new, calm


def test():
    of = lambda text, **more: {"cause": "clock", "answers": {"thought": text}, **more}
    out, shares, wished = thoughts([of("A cup, still warm.", seen_at_us=1), of("a cup still warm", seen_at_us=1), of("nothing"), of("The rain began", seen_at_us=2, actions=[{"kind": "body", "what": "x"}, {"kind": "note"}])])
    assert (out["all"], out["again"], out["none"], out["fresh"]) == (4, 1, 1, 2) and shares == [0, 1, 1] and wished == {"body": 1, "note": 1}, (out, shares, wished)
    names, stand = how_big.idle.JOINTS, [0] * len(how_big.idle.JOINTS)
    yaw = lambda s: 1024 * min(max((s - 20) / 2, 0), 1)
    joint = lambda n: (n * 80, how_big.JOINTS, {"name": list(names), "position": [(count + (yaw(n * 0.08) if name == "base_yaw" else 0)) / how_big.idle.COUNTS_A_RADIAN for name, count in zip(names, stand)]})
    found = [joint(n) for n in range(2_250)] + [(n * 500, "world/state", "nobody") for n in range(360)] + [(n * 3_000, "thought/step", of(f"thought {n}")) for n in range(60)]
    seen, new, calm = tell(sorted(found, key=lambda row: row[0]))
    assert 19 < seen < 21 and new == 1 and 0.6 < calm < 0.7, (seen, new, calm)
    assert tell(sorted((row for row in found if row[1] != "world/state"), key=lambda row: row[0])) == (seen, new, calm), "the same without `world/state`"
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    restless.TOPICS = (*restless.TOPICS, how_big.JOINTS)
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    tell(sorted((row for file in files for row in restless.rows(file)), key=lambda row: row[0]))


if __name__ == "__main__":
    main(sys.argv[1:])
