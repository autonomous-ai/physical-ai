#!/usr/bin/env python3
"""A skill that wished to say something and found no room: had it waited, would there have been a pause for it, while its reason still held? From the bus of a day. No model, no words printed.

    waits_for_room.py [--day 2026-12-28] [--from 09:55] [--to 18:20] [--skill stuffy-air,dusty-air] BUS
    waits_for_room.py --test

It plays `Stream::skill_for_room` over what happened: a pick (`act/request`, `…-fits-0`) whose run ended with "others are talking" or "on a call" waits. It is let go as the lamp is spoken to, as the
lamp speaks, as nobody is there any more, neither at the lamp nor in view (`View::nobody_here`), or as the air is neither stale nor dusty. It is asked for again once nobody speaks (`hearing/turn`) and no line has come (`hearing/line`) for longer than
the quiet in which it was refused. While one waits, the same skill isn't picked again, so its later picks fall away.
Topics: act/request act/progress robot/outcome hearing/turn hearing/line speaker/played call/verdict world/state

**Bars, before any run:** of the waits at least half come to a pause before their reason is gone, *else it helps too little to be built*; and that pause is longer than 3 s in at least 9 of 10,
*else it begins to speak where somebody only draws breath*.
**What it can't show:** whether the pause was one. The lamp asks the same question of it again then ("are others talking?"), and may be refused once more, which makes the next one longer."""
import argparse, collections, datetime, pathlib, sys  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from said_by_itself import lines, of  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WHY = ("others_are_talking", "on_a_call")
clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S}"  # noqa: E731
TOPICS = {"act/request", "act/progress", "robot/outcome", "hearing/turn", "hearing/line", "speaker/played", "call/verdict", "world/state"}


def told(files):
    out = []
    for file in files:
        for row in lines(file):
            topic, at, b = row.get("t"), row.get("at"), row.get("b") or {}
            if topic not in TOPICS:
                continue
            if topic == "act/request":
                if str(b.get("id")).endswith("-fits-0"):
                    out.append((at, "pick", (b["id"], of(b, ("action", "what")))))
            elif topic in ("act/progress", "robot/outcome"):
                name = str(b.get("id") or b.get("ask"))
                if name.endswith("-fits-0") and b.get("why") in WHY and b.get("status", b.get("outcome")) in ("stopped", "dropped"):
                    out.append((at, "refused", name))
            elif topic == "hearing/turn":
                out.append((at, "turn", b.get("state") != "ended"))
            elif topic == "hearing/line":
                if b.get("words"):
                    out.append((at, "words", None))
            elif topic == "speaker/played":
                out.append((at, "spoke", None))
            elif topic == "call/verdict":
                if b.get("settled") and of(b, ("called", "open")):
                    out.append((at, "to it", None))
            else:
                out.append((at, "world", (of(b, ("here", "someone")) is not False or bool(b.get("people_in_view")), str(of(b, ("air", "feel"))), str(of(b, ("air", "dust"))))))
    return sorted(out, key=lambda one: one[0])


def play(events, skills):
    """[(picked, how it ended, when, for how long nobody had spoken then)], and how many picks fall away as one waited"""
    picks, waits, speaks, words, over, fell = {}, None, False, None, [], 0
    done = set()
    for at, what, value in events:
        if waits:
            since, least, name = waits
            stop = {"spoke": "the lamp spoke", "to it": "somebody spoke to the lamp"}.get(what)
            if what == "world":
                someone, feel, dust = value
                stop = "nobody was there" if someone is False else "it was no longer so" if feel not in ("stuffy", "very_stuffy") and dust != "dusty" else None
            quiet = at - words if words and not (what in ('turn', 'words')) else 0
            if stop:
                over.append((since, stop, at, None))
                waits = None
            elif not speaks and quiet > least and at - since > 3_000:        # a step has ended since: one takes some three seconds
                over.append((since, "a pause", at, quiet))
                waits = None
        if what == "pick" and value[1] in skills:
            picks[value[0]] = value[1]
            fell += bool(waits)
        elif what == "refused" and value in picks and value not in done:
            done.add(value)
            if not waits:
                waits = (at, at - words if words else 0, value)
        elif what == "turn":
            if value or speaks:
                words = at
            speaks = value
        elif what == "words":
            words = at
    if waits:
        over.append((waits[0], "the day was over", events[-1][0], None))
    return over, fell, len(done)


def show(over, fell, refused):
    print(f"{refused} runs found no room. Kept, they are {len(over)} waits, and {fell} later picks of the same fall away.\n\n| how a wait ended | of {len(over)} | after, s: the middle, the longest |\n|---|---:|---|")
    for how, n in collections.Counter(one[1] for one in over).most_common():
        took = sorted((one[2] - one[0]) / 1000 for one in over if one[1] == how)
        print(f"| {how} | {n} | {took[len(took) // 2]:.0f}, {took[-1]:.0f} |")
    quiet = sorted(one[3] / 1000 for one in over if one[3] is not None)
    if quiet:
        print(f"\nThe pause it would have spoken in had lasted {quiet[0]:.1f} s at least, {quiet[len(quiet) // 2]:.1f} in the middle; longer than 3 s in {sum(one > 3 for one in quiet)} of {len(quiet)}.")
        print("When: " + " ".join(clock(one[2]) for one in over if one[3] is not None))
    held = quiet and len(quiet) * 2 >= len(over) and sum(one > 3 for one in quiet) * 10 >= 9 * len(quiet)
    print(f"**Bars:** a pause for {len(quiet)} of {len(over)} (half), " + ("held." if held else "MISSED."))


def test():
    world = lambda at, feel="stuffy", someone=True: (at, "world", (someone, feel, "None"))
    talk = [(1_000, "turn", True), (4_000, "turn", False), (4_100, "words", None), (5_000, "pick", ("a-fits-0", "stuffy-air")), (6_000, "refused", "a-fits-0"), (7_000, "turn", True),
            (9_000, "pick", ("b-fits-0", "stuffy-air")), (9_500, "refused", "b-fits-0"), (12_000, "turn", False), (12_100, "words", None), world(13_000), world(14_500)]
    over, fell, refused = play(talk, {"stuffy-air"})
    assert over == [(6_000, "a pause", 14_500, 2_400)] and (fell, refused) == (1, 2), (over, fell, refused)
    assert play(talk[:-1] + [world(14_500, "fine")], {"stuffy-air"})[0][0][1] == "it was no longer so" and play(talk[:-1] + [(14_000, "to it", None)], {"stuffy-air"})[0][0][1] == "somebody spoke to the lamp"
    show(over, fell, refused)
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--day", default="2026-12-28")
    p.add_argument("--from", dest="since", default="09:55")
    p.add_argument("--to", default="18:20")
    p.add_argument("--skill", default="stuffy-air,dusty-air")
    p.add_argument("--test", action="store_true")
    p.add_argument("bus", nargs="?", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    files = sorted(args.bus.glob("*.jsonl*")) if args.bus.is_dir() else [args.bus]
    ms = lambda at: int(datetime.datetime.fromisoformat(f"{args.day}T{at}:00+07:00").timestamp() * 1000)
    events = [one for one in told(files) if ms(args.since) <= one[0] < ms(args.to)]
    return show(*play(events, set(args.skill.split(","))))


if __name__ == "__main__":
    main()
