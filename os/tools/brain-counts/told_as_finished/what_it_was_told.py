#!/usr/bin/env python3
"""Lines taken for the lamp's that somebody has read and found not meant for it: what stood there for the judge, and which one fact would have told it otherwise (Builder 4, #13196, 8209165654)?

    python3 -B -I what_it_was_told.py --at HH:MM:SS,... --from HH:MM --to HH:MM BUS      the lines whose answers were decided then, to 3 s; no model, no word printed
    python3 -B -I what_it_was_told.py --all [--rows] [--from HH:MM --to HH:MM] BUS                every line taken without its name written: for lists in which all of those were meant, and it's the harm side
    python3 -B -I what_it_was_told.py --test

BUS as `why_it_took_them.py`. Told of each line, as it stood as it was settled:
  told the judge already   its way in, faces in view, the sound of its name, how many lines stood before it in the last minute, how many of those were the lamp's own
  not told it, facts that some program has
    others    how long before it began the line of somebody else before it had ended, if that one was settled as said to a person: it lies in people's talk
    voice     whether the ear gave it the same voice's number as that line: the very one who had just been talking to somebody else
    noise     whether the ear's hearing of the unlifted sound, together with how sure it is of a person, makes it nobody's (`heard_unlifted.py`)
    unseen    how long nobody had been in view
  the piece whether the room's own reader wrote a call by its name when it was given the piece up to the sound and no more (contract 0.547): then the name counts as written, though no reading of the whole line has it
  greeted   whether the words open with "hey", "hi" or "hello": then a sound of the name from 0.8 on calls also where another word than its name is written
Then for each fact how many of the lines it would have marked. `others` counts up to 10 s: longer and the talk may be over; the row for 30 s stands beside it.
Set before the run: one fact that marks at least 6 of the 8 not meant, and at most 1 in 10 of the meant ones by `--all` over `its-story20`, `friend24` and `begins-20`, is worth asking the judge about. None, and there is no one fact."""
import argparse, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import by_which_door, changed, heard_unlifted, second_lines, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")


def lay_out(bus):
    lines = {one["line"]: one for one in heard_unlifted.lines_of(bus)}
    voices, to, written, piece, nobody_read = {}, {}, collections.defaultdict(bool), collections.defaultdict(bool), collections.defaultdict(bool)
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name:
            piece[name] |= bool((body.get("sound") or {}).get("named"))
            nobody_read[name] |= bool(body.get("words_unknown"))
            voices[name] = (body.get("sound") or {}).get("voice") or voices.get(name)
            written[name] |= any("lamp" in second_lines.plain(words) for words in (body.get("words"), (body.get("other_reading") or {}).get("words")))
        elif topic == "call/verdict" and name and body.get("settled"):
            to[name] = "lamp" if (body.get("called") or {}).get("open") else body.get("said_to") or "?"
    doors, order, out = by_which_door.doors(bus), sorted(lines.values(), key=lambda one: one["began"]), []
    for name, door in doors.items():
        one = lines.get(name)
        if one is None or door["way"] == "typed" or written[name]:
            continue
        before = [other for other in order if other["began"] < one["began"] and other is not one]
        minute = [other for other in before if other["at"] >= one["began"] - 60_000]
        theirs = next((other for other in reversed(before) if to.get(other["line"]) == "person"), None)
        gap = None if theirs is None else max(0, one["began"] - (theirs["began"] + theirs["ms"]))
        voice = None if theirs is None or None in (voices.get(name), voices.get(theirs["line"])) else voices[name] == voices[theirs["line"]]
        noise = one["sure"] is not None and heard_unlifted.both(one["sure"] / 100, one["heard"]) < 0.5
        out.append({**door, "ms": one["ms"], "words": len(one["words"].split()), "minute": len(minute), "to_people": sum(to.get(other["line"]) == "person" for other in minute), "gap": gap, "voice": voice, "noise": noise, "piece": piece[name], "nobody_read": nobody_read[name],
                    "greeted": bool(re.match(r"\W*(hey|hi|hello)\b", one["words"], re.I))})
    return sorted(out, key=lambda one: one["at"])


def report(some, each, out=print):
    say = lambda flag: "?" if flag is None else "yes" if flag else ""
    ago = lambda ms: "" if ms is None else f"{ms / 1000:.0f} s"
    if each:
        out("| at | way in | called by | name's sound | written in the piece up to it | a reading failed | greeted | words | lines in the minute, of them to people | faces | nobody seen for | **others** just before | the same **voice** | a **noise** |")
        out("|---|---|---|---:|---|---|---|---:|---:|---:|---:|---:|---|---|")
        for one in some:
            out(f"| {clock(one['at'])} | {one['way']} | {one['why'] or '?'} | {'' if one['score'] is None else round(one['score'], 2)} | {say(one['piece'])} | {say(one['nobody_read'])} | {say(one['greeted'])} | {one['words']} | {one['minute']}, {one['to_people']} | {one['faces']} | {ago(one['unseen'])} | "
                f"{ago(one['gap'])} | {say(one['voice'])} | {say(one['noise'])} |")
        out("")
    many = len(some)
    out(f"{many} lines. Marked by each fact:")
    for name, has in (("others' talk within 10 s before it", lambda one: one["gap"] is not None and one["gap"] <= 10_000), ("others' talk within 30 s before it", lambda one: one["gap"] is not None and one["gap"] <= 30_000), ("the voice that had just talked to somebody else", lambda one: bool(one["voice"])),
                      ("a noise by the ear's own way", lambda one: one["noise"]), ("no talk open", lambda one: one["way"] == "no talk open"), ("nobody in view", lambda one: one["faces"] == 0), ("called by the name's sound behind a greeting", lambda one: one["why"] == "name" and one["greeted"])):
        out(f"  {name}: {sum(has(one) for one in some)} of {many}")
    out(f"  (whose voice it was isn't known for {sum(one['voice'] is None for one in some)})")
    return some


def test():
    base, bus = 1_798_509_600_000, []
    say = lambda at, topic, body: bus.append((base + at, topic, body))

    def line(name, at, words, why=None, to=None, voice=7, speech=0.9, talk=False, sure=95):
        say(at - 400, "world/state", {"at_ms": at - 400, "conversation_open": talk, "people_in_view": 0, "here": {}})
        say(at + 100, "ears/classes", {"status": "scored", "window": {"start_us": (at - 500) * 1000, "end_us": (at + 460) * 1000}, "scores": {"speech": speech}})
        say(at + 700, "hearing/line", {"line": name, "start_us": at * 1000, "final": True, "words": words, "person_sure": sure, "sound": {"for_ms": 400, "over_room_db": 9, "voice": voice}})
        say(at + 800, "call/verdict", {"line": name, "settled": True, "called": {"open": bool(why), **({"why": why} if why else {})}, **({"said_to": to} if to else {})})
        if why:
            say(at + 1_500, "mind/decision", {"id": name, "cause": "line", "cause_id": name, "said": True, "acts": []})
    line("a", 10_000, "secret one", to="person")
    line("b", 13_000, "secret two", why="for_me")
    line("c", 60_000, "Hey secret three", why="name", voice=8, speech=0.01, sure=70)
    line("d", 90_000, "Hey Lamp, secret", why="name")
    some = lay_out(bus)
    assert [(round(one["gap"]), one["voice"], one["noise"], one["greeted"], one["to_people"]) for one in some] == [(2_600, True, False, False, 1), (49_600, False, True, True, 1)], some
    lines = []
    report(some, True, lines.append)
    text = "\n".join(lines)
    assert "within 10 s before it: 1 of 2" in text and "somebody else: 1 of 2" in text and "own way: 1 of 2" in text and "behind a greeting: 1 of 2" in text and "secret" not in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--at")
    asks.add_argument("--all", action="store_true")
    asks.add_argument("--rows", action="store_true", help="with --all, each line too")
    asks.add_argument("--from", dest="since", default="00:00")
    asks.add_argument("--to", default="24:00")
    asks.add_argument("bus", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.bus or bool(args.at) == args.all:
        asks.error("BUS, and either --at or --all")
    changed.WANTED = by_which_door.TOPICS
    bus = [row for row in why_it_took_them.rows(args.bus) if args.since <= clock(row[0])[:5] < args.to]
    missing = [topic for topic in by_which_door.TOPICS if not any(row[1] == topic for row in bus)]
    if missing:
        sys.exit("**NO RESULT:** nothing in it of " + ", ".join(missing))
    some = lay_out(bus)
    if args.at:
        wanted = args.at.split(",")
        seconds = lambda text: sum(int(part) * by for part, by in zip(text.split(":"), (3600, 60, 1)))
        found = {at: min((one for one in some if abs(seconds(clock(one["at"])) - seconds(at)) <= 3), key=lambda one: abs(seconds(clock(one["at"])) - seconds(at)), default=None) for at in wanted}
        for at, one in found.items():
            if one is None:
                print(f"{at}: no line taken without its name written within 3 s")
        some = [one for one in found.values() if one]
    if not some:
        sys.exit("**NO RESULT:** no such line")
    report(some, args.rows or not args.all)


if __name__ == "__main__":
    main()
