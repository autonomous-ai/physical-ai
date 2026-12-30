#!/usr/bin/env python3
"""Whose voice was it? Why does a line, or the one before it that was said to somebody else, have no voice's number (Builder 4, #13196, 8209791072)?

    python3 -B -I whose_voice.py [--from HH:MM --to HH:MM] [--at HH:MM:SS,...] [--every] BUS ...      each BUS by itself and all together; no model, no word printed
    python3 -B -I whose_voice.py --test

By `pai-hear.md`, "Whose voice is it?": a line is asked about once, at 1.8 s of speech or at its pause. It has no number where the lamp itself sounded in it, or with less than 0.5 s of speech; with less than 1.2 s it has
one only of a voice that is known already; and a voice's first line has its number only with the next one, in that one's `voices`. So a line's number is looked for in its own `sound.voice` and in the `voices` of all later ones.
Of the lines taken for the lamp's without its name written (`what_it_was_told.py`), or with `--every` of all lines with words, the first that holds:
  known                  it has a number, at once or since
  the lamp sounded       in it, by `speaker/played`
  under 0.5 s            of sound from its first speech to its last: a little more than its speech, so the shorter ones may be under it too
  under 1.2 s            and no voice known that it was like
  long enough, none      1.2 s and more, and never a number: the ear can't be asked for more sound here
And the same for the line before it that was settled as said to a person; `no such line` where there is none: that is no fault of the ear's.
Set by Builder 4 before the run: one cause behind more than half of those without a number, and it goes to the laptop team as one ask; none, and it's left for the new ear.
Beside "the lamp sounded": how much of such a line lies behind the lamp's last sound in it. `asks_whose` (`ear.rs`) asks of no line that began before the lamp was silent, also where it goes on for seconds after.
Each line is counted once in that, however many lines had it before them: one short line with seven behind it is one that has no number, and not seven."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import by_which_door, changed, heard_unlifted, second_lines, what_it_was_told, why_it_took_them

TOPICS = (*by_which_door.TOPICS, "speaker/played")
SOUNDS = 0.02       # of speaker/played's level, as own_words.py
CAUSES = ("the lamp sounded", "under 0.5 s", "under 1.2 s, like none known", "long enough, none")


def lay_out(bus, every, at=None):
    lines, numbers, late, played = {}, {}, set(), []
    for one in heard_unlifted.lines_of(bus):
        lines[one["line"]] = one
    for _, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic == "hearing/line" and body.get("line"):
            if (body.get("sound") or {}).get("voice"):
                numbers[body["line"]] = body["sound"]["voice"]
            for known in body.get("voices") or []:
                name, voice = known.get("of") or known.get("line"), known.get("voice")
                if name and voice and name not in numbers:
                    late.add(name)
                if name and voice:
                    numbers[name] = voice
                elif name:      # contract 0.512: by all that was heard since it's like nobody's
                    numbers.pop(name, None)
                    late.discard(name)
        elif topic == "speaker/played" and (body.get("level") or 0) > SOUNDS and body.get("end_us"):
            played.append((body["start_us"], body["end_us"]))

    def cause(one):
        if one["line"] in numbers:
            return "known"
        if any(start < one["end"] and end > one["start"] for start, end in played):
            return "the lamp sounded"
        return "under 0.5 s" if one["ms"] < 500 else "under 1.2 s, like none known" if one["ms"] < 1_200 else "long enough, none"
    def behind(one):
        """How long the line went on once the lamp had sounded for the last time in it, in ms; None where it didn't sound."""
        ends = [end for start, end in played if start < one["end"] and end > one["start"]]
        return max(0, one["end"] - max(ends)) / 1000 if ends else None
    to = {body["line"]: body.get("said_to") for _, topic, body in bus if topic == "call/verdict" and body.get("line") and body.get("settled") and not (body.get("called") or {}).get("open")}
    order = sorted(lines.values(), key=lambda one: one["began"])
    if every:
        some = order
    else:
        its = what_it_was_told.lay_out(bus)
        if at:
            seconds = lambda text: sum(int(part) * by for part, by in zip(text.split(":"), (3600, 60, 1)))
            its = [one for one in its if any(abs(seconds(what_it_was_told.clock(one["at"])) - seconds(then)) <= 3 for then in at)]
        some = [lines[one["line"]] for one in its]
    out = []
    for one in some:
        theirs = next((other for other in reversed(order) if other["began"] < one["began"] and other is not one and to.get(other["line"]) == "person"), None)
        own, other = cause(one), "no such line" if theirs is None else cause(theirs)
        out.append({"line": one["line"], "before": theirs and theirs["line"], "free": behind(one), "free_before": theirs and behind(theirs), "own": own, "other": other, "late": one["line"] in late, "same": numbers[one["line"]] == numbers[theirs["line"]] if own == other == "known" else None})
    return out


def report(lists, out=print):
    every = [one for _, some in lists for one in some]
    for name, some in [*lists, ("**all**", every)]:
        its, theirs = collections.Counter(one["own"] for one in some), collections.Counter(one["other"] for one in some)
        out(f"{name}: {len(some)} lines, {its['known']} with a number, {sum(one['late'] for one in some)} of them only later; the line before to a person: {theirs['known']} with a number, {theirs['no such line']} times there is none; "
            f"both known {sum(one['same'] is not None for one in some)}, the same voice {sum(bool(one['same']) for one in some)}")
    out("")
    out("| without a number, each line once | the line itself | the one before, to a person | together |")
    out("|---|---:|---:|---:|")
    both = collections.Counter()
    for cause in CAUSES:
        own, other = ({(name, one[key]) for name, some in lists for one in some if one[kind] == cause} for key, kind in (("line", "own"), ("before", "other")))
        both[cause] = len(own | other)
        out(f"| {cause} | {len(own)} | {len(other)} | {both[cause]} |")
    free = {(name, one[key]): one[how] for name, some in lists for one in some for key, kind, how in (("line", "own", "free"), ("before", "other", "free_before")) if one[kind] == CAUSES[0]}
    if free:
        out(f"of the {len(free)} in which the lamp sounded, behind its last sound: 1.8 s of the line and more in {sum(ms >= 1_800 for ms in free.values())}, 1.2 s and more in {sum(ms >= 1_200 for ms in free.values())}, 0.5 s and more in {sum(ms >= 500 for ms in free.values())}")
    many = sum(both.values())
    if not many:
        return out("every line has its number")
    cause, most = both.most_common(1)[0]
    out(f"the most: {cause}, {most} of {many}: " + ("ONE CAUSE, more than half" if 2 * most > many else "no one cause"))


def test():
    base, bus = 1_798_509_600_000, []
    say = lambda at, topic, body: bus.append((base + at, topic, body))

    def line(name, at, ms, voice=None, why=None, to=None, voices=()):
        say(at - 300, "world/state", {"at_ms": at - 300, "conversation_open": False, "people_in_view": 0, "here": {}})
        say(at + ms + 300, "hearing/line", {"line": name, "start_us": at * 1000, "final": True, "words": "secret words", "person_sure": 95, "sound": {"for_ms": ms, "over_room_db": 9, **({"voice": voice} if voice else {})}, "voices": list(voices)})
        say(at + ms + 400, "call/verdict", {"line": name, "settled": True, "called": {"open": bool(why), **({"why": why} if why else {})}, **({"said_to": to} if to else {})})
        if why:
            say(at + ms + 900, "mind/decision", {"id": name, "cause": "line", "cause_id": name, "said": True, "acts": []})
    line("a", 1_000, 2_000, why="for_me")                                                   # nobody before it; known since the next line
    line("b", 5_000, 2_000, voice=7, to="person", voices=[{"of": "a", "voice": 7}])
    line("c", 9_000, 400, why="for_me")                                                     # too short
    line("d", 12_000, 900, to="person")
    line("e", 15_000, 3_000, why="for_me")                                                  # the lamp sounded
    say(16_000, "speaker/played", {"level": 0.3, "start_us": 16_000_000, "end_us": 17_000_000})
    line("f", 20_000, 1_500, to="person")
    line("g", 23_000, 1_600, voice=9, why="for_me")
    some = lay_out(bus, False)
    assert [(one["own"], one["other"]) for one in some] == [("known", "no such line"), ("under 0.5 s", "known"), ("the lamp sounded", "under 1.2 s, like none known"), ("known", "long enough, none")], some
    assert some[0]["late"] and len(lay_out(bus, True)) == 7
    lines = []
    report([("one", some)], lines.append)
    text = "\n".join(lines)
    assert "of the 1 in which the lamp sounded, behind its last sound: 1.8 s of the line and more in 0, 1.2 s and more in 0, 0.5 s and more in 1" in text, text
    assert "| the lamp sounded | 1 | 0 | 1 |" in text and "no one cause" in text and "secret" not in text, text
    bus.clear()
    line("h", 1_000, 2_000, voice=7, why="for_me")
    line("i", 5_000, 2_000, voice=8, to="person", voices=[{"of": "h"}])
    assert lay_out(bus, False)[0]["own"] == "long enough, none", "its number was taken back"
    # One short line to a person and seven of the lamp's behind it, three of them without a number: that's three against one, and not three against seven.
    bus.clear()
    line("p", 1_000, 900, to="person")
    for at in range(7):
        line(f"q{at}", 4_000 * (at + 1), 1_600, voice=at + 3 if at < 4 else None, why="for_me")
    lines.clear()
    report([("one", lay_out(bus, False))], lines.append)
    text = "\n".join(lines)
    assert "| under 1.2 s, like none known | 0 | 1 | 1 |" in text and "long enough, none, 3 of 4: ONE CAUSE" in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--every", action="store_true")
    asks.add_argument("--at")
    asks.add_argument("--from", dest="since", default="00:00")
    asks.add_argument("--to", default="24:00")
    asks.add_argument("bus", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.bus:
        asks.error("BUS")
    changed.WANTED = TOPICS
    lists = []
    for name in args.bus:
        bus = [row for row in why_it_took_them.rows([name]) if args.since <= what_it_was_told.clock(row[0])[:5] < args.to]
        missing = [topic for topic in ("hearing/line", "call/verdict", "speaker/played", "world/state", "mind/decision") if not any(row[1] == topic for row in bus)]
        if missing:
            sys.exit(f"**NO RESULT:** list {len(lists) + 1} has nothing of " + ", ".join(missing))
        lists.append((os.path.basename(os.path.normpath(name if os.path.isdir(name) else os.path.dirname(name))), lay_out(bus, args.every, args.at and args.at.split(","))))
    report(lists)


if __name__ == "__main__":
    main()
