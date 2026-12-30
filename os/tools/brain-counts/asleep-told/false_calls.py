#!/usr/bin/env python3
"""An awake lamp that took a sound for its name while somebody still spoke, and took it back once their words were there.

    false_calls.py [--from HH:MM --to HH:MM] BUS...

BUS as in `asleep_told.py`. Read are `call/verdict`, `hearing/line` and `name/heard`. A false call: its first verdicts say "called" by the name,
not settled, and the settled one says it wasn't. Until then the lamp believes that somebody talks with it. Printed is how many an hour, for how
long each held, how sure the sound was, and what stood in the line in its end: "Hey Lamp" and the like, "lamp" somewhere else, other words, or
none. And for how long `world/state` had a talk open by it, where none was open before: the thinking goes by that. *Other words* may also be a real call that no reader could write; its sound can't tell. Beside them the calls by a sure sound that stayed calls. Prints the clock and numbers, never a word. Asks no model and writes nothing."""
import argparse, collections, gzip, re, time
from asleep_told import BEFORE_US, LAMP, SURE, rows
from would_open import CALL, stretches

KINDS = ("called in its words", "\"lamp\" in others' sentence", "other words", "no word, or not read", "the other lamp in the room")
# A second lamp whose server is slow says its trouble sentences into the room again and again (30 Dec, 6:05 to 7:05). By their words, as hear-m2's
# `their_lines.py` of that day has them: for sorting a count, never for the lamp.
ITS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
ITS_OWN = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def of_the_other_lamp(words):
    said = re.findall(r"[a-z']+", words.lower())
    return bool(said) and sum(word in ITS for word in said) / len(said) >= 0.75 and bool(ITS_OWN & set(said))


def kind(words):
    if of_the_other_lamp(words):
        return KINDS[4]
    return KINDS[0] if CALL.search(words) else KINDS[1] if LAMP.search(words) else KINDS[2] if words.strip() else KINDS[3]


def judged(told):
    """Each line that was taken for a call by its name's sound: when, for how many seconds, how sure, its kind, whether it stayed one,
    whether it was taken back before its end, and after how many seconds its open line had words
    beyond the first ones since the sound, which are the name's own (none: it never had)."""
    lines, names, verdicts, end = {}, [], {}, []
    for at, stamp, topic, body in told:
        if topic == "name/heard" and body.get("score"):
            began = (stamp or 0) - 1000 * body.get("ago_ms", 0)
            names.append((min(body.get("hearing") or began, began), body["score"]))
        elif topic == "hearing/line" and body.get("line"):
            line = lines.setdefault(body["line"], {"start": body.get("start_us") or 0, "over": None, "words": "", "grew": []})
            if not body.get("final") and body.get("words") and body["words"] != line["words"]:
                line["grew"].append(at)
            line["words"] = body.get("words") or line["words"]
            if body.get("final"):
                line["over"] = line["over"] or stamp
        elif topic == "call/verdict" and body.get("line"):
            called = body.get("called") or {}
            one = verdicts.setdefault(body["line"], {"early": None, "back": None, "done": False})
            if one["done"]:
                continue
            if body.get("settled"):
                one["done"] = True
                if one["early"]:
                    end.append((one["early"], ((one["back"] or at) - one["early"]) / 1000, body["line"], bool(called.get("open")), bool(one["back"])))
            elif called.get("open") and called.get("why") == "name":
                one["early"], one["back"] = one["early"] or at, None
            elif one["early"] and not called.get("open"):
                one["back"] = one["back"] or at
    out = []
    for at, seconds, which, stayed, back in end:
        line = lines.get(which)
        if line:
            sure = max((score for first, score in names if line["start"] - BEFORE_US <= first <= (line["over"] or first)), default=0)
            out.append((at, seconds, sure, kind(line["words"]), stayed, back,
                        next(iter([(when - at) / 1000 for when in line["grew"] if when > at][1:]), None)))
    return out


OPEN = re.compile(r'"conversation_open"\s*:\s*(true|false)')
AT = re.compile(r'^\s*(\d+) |"at"\s*:\s*(\d+)')


def talks(path):
    """(when, whether the world has a talk open), each change of it. The rows are long and many, so they aren't taken apart."""
    was = None
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if '"world/state"' in line[:900] and (is_ := OPEN.search(line)) and (at := AT.search(line[:900])) and is_[1] != was:
                was = is_[1]
                yield int(at[1] or at[2]), was == "true"


def stood(changes, at, before_ms=1_500):
    """For how many seconds the world had a talk open by a call at `at`: None if one was open already, or it never opened one. It is said about
    once a second."""
    was = [open_ for when, open_ in changes if when <= at]
    opens = next((when for when, open_ in changes if at < when <= at + before_ms and open_), None)
    if was and was[-1] or opens is None:
        return None
    ends = next((when for when, open_ in changes if when > opens and not open_), None)
    return None if ends is None else (ends - opens) / 1000


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument("--from", dest="since"), parse.add_argument("--to"), parse.add_argument("bus", nargs="+")
    args = parse.parse_args()
    clock = lambda at, form="%H:%M": time.strftime(form, time.localtime(at / 1000))
    all_, hours, world = [], 0, []
    for bus in args.bus:
        told = [row for row in rows(bus) if (not args.since or clock(row[0]) >= args.since) and (not args.to or clock(row[0]) < args.to)]
        seen = collections.Counter(topic for _, _, topic, _ in told)
        where = "/".join(bus.split("/")[-2:])
        missing = [topic for topic in ("call/verdict", "hearing/line", "name/heard") if not seen[topic]]
        unstamped = sum(not stamp for _, stamp, topic, _ in told if topic in ("name/heard", "hearing/line"))
        if missing or unstamped:
            print(f"NOT COUNTED: {where}: " + (f"not in it: {', '.join(missing)}" if missing else f"no stamp in {unstamped} rows"))
            continue
        found, changes = [one for part in stretches([row for row in told if row[1]]) for one in judged(part)], list(talks(bus))
        world += [stood(changes, one[0]) for one in found if not one[4]]
        all_ += found
        hours += sum(part[-1][0] - part[0][0] for part in stretches([row for row in told if row[1]])) / 3_600_000
    if not hours:
        raise SystemExit(2)
    false = [one for one in all_ if not one[4]]
    right = [one for one in all_ if one[4]]
    print(f"{hours:.2f} hours; taken for a call by the sound while they spoke {len(all_)}: stayed one {len(right)}, taken back {len(false)}, {len(false) / hours:.1f} an hour")
    theirs = sum(one[3] == KINDS[4] for one in false)
    print(f"without the other lamp's own lines: taken back {len(false) - theirs}, {(len(false) - theirs) / hours:.1f} an hour")
    print(f"taken back before the line was over {sum(one[5] for one in all_)}; of those a call after all at its end {sum(one[5] for one in right)} (bar: at most 1 a day)")
    if false:
        long_ = sorted(one[1] for one in false)
        print(f"each held {long_[len(long_) // 2]:.1f} s in the middle, {long_[-1]:.1f} s the longest, {sum(long_):.0f} s in all")
        soon = sorted(one[6] for one in false if one[6] is not None and one[6] < one[1])
        gained = sum(one[1] - one[6] for one in false if one[6] is not None and one[6] < one[1])
        print(f"words beyond the first ones came while it stood in {len(soon)}" + (f", {soon[len(soon) // 2]:.1f} s after the sound in the middle: asked about then, "
              f"{gained:.0f} of the {sum(long_):.0f} s would be gone, less the asking" if soon else ""))
        by_it = sorted(seconds for seconds in world if seconds is not None)
        print(f"the world had a talk open by {len(by_it)} of them" + (f", {by_it[len(by_it) // 2]:.0f} s in the middle, {by_it[-1]:.0f} s the longest"
              if by_it else "") + f"; {len(world) - len(by_it)} fell into an open one, or opened none, or there is no world/state")
        print("\n| in the line's words | taken back | the sound at 0.95 or more | stayed a call |\n|---|---:|---:|---:|")
        for name in KINDS:
            of = [one for one in false if one[3] == name]
            print(f"| {name} | {len(of)} | {sum(one[2] >= 0.95 for one in of)} | {sum(one[3] == name for one in right)} |")
        print("\n" + "\n".join(f"{clock(at, '%H:%M:%S')}  {seconds:5.1f} s  {sure:.2f}{'' if sure >= SURE else ' (less than sure)'}  {name}" for at, seconds, sure, name, *_ in false))


if __name__ == "__main__":
    main()
