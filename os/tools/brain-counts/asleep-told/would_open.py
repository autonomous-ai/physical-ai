#!/usr/bin/env python3
"""How surely people's own calls sound, and so how many of them would open a sleeping lamp's ears.

    would_open.py [--from HH:MM --to HH:MM] BUS...

BUS as in `asleep_told.py`. Read are `name/heard` and `hearing/line`, of a lamp that is awake: there a line needs no name in its sound to be
read, so the calls are found by their words ("Hey Lamp", or "Lamp" as the first word), whatever the sound was. Typed lines are left out; what a
list played isn't known here, so choose the hours. A call whose name no reader wrote isn't among them: a sleeping lamp wouldn't wake by it either.
Prints counts, never a word. Asks no model and writes nothing.

Set before the first run, at the level from which the ears open (`NameHeard::OPENS_EARS`: 0.8 till the evening of 29 Dec, 0.6 since):
  9 of 10 or more   for people the ears open often enough
  fewer             the name's sound is what a sleeping lamp lacks, with people too
  under 20 calls    only shown"""
import argparse, collections, re, time
from asleep_told import BEFORE_US, rows

CALL = re.compile(r"\b(?:hey|hi|hello|ok|okay)\W+lamp\b|^\W*lamp\b", re.I)
STEPS = (0.9, 0.8, 0.6, 0.5)  # ITS_NAME, NEARLY, OPENS_EARS, and the least that `pai-name` tells
FEW, OPENS = 20, 0.6


def stretches(told, jump_ms=60_000):
    """The rows of each start of the lamp by themselves: after a power cut its clock begins anew, and what was heard before it would seem to lie in
    a line said behind it."""
    out, before = [], None
    for row in told:
        apart = row[0] - row[1] / 1000
        if before is None or abs(apart - before) > jump_ms:
            out.append([])
        before = apart
        out[-1].append(row)
    return out


def calls(told):
    """The strongest sound of each call (0: none was told), and how many sure sounds lay in no call."""
    names, lines = [], {}
    for at, stamp, topic, body in told:
        if topic == "name/heard" and body.get("score"):
            began = (stamp or 0) - 1000 * body.get("ago_ms", 0)
            names.append((min(body.get("hearing") or began, began), body["score"], body.get("hearing") or began))
        elif topic == "hearing/line" and body.get("final") and body.get("opened") != "typed" and body.get("start_us"):
            # It ends once more as its better words come: one line, by its last words, over when it first was.
            until_us = lines.get(body.get("line"), (0, stamp or 0))[1]
            lines[body.get("line")] = (body["start_us"], until_us, bool(CALL.search(body.get("words") or "")))
    found, used = [], set()
    for start_us, until_us, is_call in lines.values():
        if is_call:
            inside = [(score, which) for first, score, which in names if start_us - BEFORE_US <= first <= until_us]
            found.append(max(inside, default=(0, None))[0])
            used |= {which for _, which in inside}
    return found, len({which for _, score, which in names if score >= STEPS[0]} - used)


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument("--from", dest="since"), parse.add_argument("--to"), parse.add_argument("bus", nargs="+")
    args = parse.parse_args()
    clock = lambda at: time.strftime("%H:%M", time.localtime(at / 1000))
    all_, others = [], 0
    for bus in args.bus:
        told = [row for row in rows(bus) if (not args.since or clock(row[0]) >= args.since) and (not args.to or clock(row[0]) < args.to)]
        seen = collections.Counter(topic for _, _, topic, _ in told)
        if not seen["name/heard"] or not seen["hearing/line"]:
            print(f"NOT COUNTED, no name/heard or no hearing/line in it: {'/'.join(bus.split('/')[-2:])}")
            continue
        # Without the lamp's own clock beside each row no sound can be put into a line, and every call would seem to have had none.
        unstamped = sum(not stamp for _, stamp, topic, _ in told if topic in ("name/heard", "hearing/line"))
        if unstamped:
            print(f"NOT COUNTED, no stamp in it ({unstamped} rows without at_us): {'/'.join(bus.split('/')[-2:])}")
            continue
        for part in stretches([row for row in told if row[1]]):
            found, more = calls(part)
            all_, others = all_ + found, others + more
    if not all_:
        print("NOTHING TO SAY: nobody called it by a written name")
        raise SystemExit(2)
    many = len(all_)
    for step in STEPS:
        print(f"{sum(score >= step for score in all_)} of {many} calls sound at least {step} like its name")
    print(f"the middle one {sorted(all_)[many // 2]:.2f}; no sound of it told in {all_.count(0)}")
    print(f"beside them {others} sure sounds in no such call: somebody else's words, or a name that no reader wrote")
    opens = sum(score >= OPENS for score in all_)
    print("few" if many < FEW else "often enough" if opens / many >= 0.9 else "the name's sound is what it lacks, with people too")


if __name__ == "__main__":
    main()
