#!/usr/bin/env python3
"""`whose-40` on two builds, read without a hand: is the pair fair, what do the bars say, and does the judge change its mind less?

  pair.py WITHOUT WITH    two folders. Ends with the lines for the thread; it posts nothing
  pair.py --test          the script by itself

First whether the two may be compared at all: every one of the forty in both, no program that decides begun anew in the middle, the lamp awake at each case, the volume the same,
and the room not much louder on one side (told, and no bar). Then the bars of `whose.py`, unchanged. Beside them two things that decide nothing:
how often the judge's answer on one line goes to or from the lamp, with a new word between and without (#13196, 30 Dec: 103 of 223 and 25 of 51 in a day among people),
and how many cases each side alone has right. A folder doesn't know its build: name it by hand beside the number. It prints no word of what was heard."""
import bisect
import collections
import json
import pathlib
import re
import statistics
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import whose  # noqa: E402

PRINT = re.compile(r"^(\w{3} +\d+ \S+) \S+ (pai-[\w-]+)\[(\d+)\]: (.*)$")
ASKED = re.compile(r"pai-call: line (\S+) was said to: (\w+) \(asked, (\d+) ms\)")
DECIDE = ("pai-mind", "pai-hear", "pai-world", "pai-gate")
bare = re.compile(r"[a-z0-9']+")


def text(folder):
    found = sorted(pathlib.Path(folder).glob("journal*")) or sorted(pathlib.Path(folder).parent.glob(pathlib.Path(folder).name + ".journal*"))
    if not found:
        raise SystemExit("no journal for " + pathlib.Path(folder).name)
    with (whose.gzip.open if found[0].suffix == ".gz" else open)(found[0], "rt", errors="replace") as lines:
        return list(lines)


def seconds(stamp):
    """Within one day: what the hours, minutes and seconds of a journal's line make. A list over midnight isn't read right here, and isn't played."""
    hours, minutes, rest = stamp.split()[-1].split(":")
    return int(hours) * 3600 + int(minutes) * 60 + float(rest)


def asked(journal):
    """Each line's answers in the order they were asked: (begun, the word)."""
    out = collections.defaultdict(list)
    for row in journal:
        if (found := PRINT.match(row)) and (one := ASKED.search(found[4])):
            out[one[1]].append((seconds(found[1]) - int(one[3]) / 1000, one[2]))
    return {line: sorted(answers) for line, answers in out.items()}


def changes(answers, words, shift):
    """Pairs of answers behind each other on one line: {a new word between: [pairs with the lamp in one of them, changed]}."""
    out = {True: [0, 0], False: [0, 0]}
    for line, of_it in answers.items():
        told = sorted(words.get(line, []))
        for (at, was), (then, now) in zip(of_it, of_it[1:]):
            # 30 ms: the print's time and the bus's aren't of one clock.
            before, behind = (bisect.bisect_right([when for when, _ in told], when - shift + 0.03) for when in (at, then))
            if "Lamp" not in (was, now) or not before:
                continue
            new = told[before - 1][1] != told[behind - 1][1]
            out[new][0] += 1
            out[new][1] += (was == "Lamp") != (now == "Lamp")
    return out


def look(folder, plan):
    """What makes a pair fair, and the words' times."""
    senses, level, volume, words = [], [], set(), collections.defaultdict(list)
    for row in whose.of(folder, "bus.jsonl"):
        if row.get("t") not in ("gate/senses", "ears/level", "speaker/volume", "hearing/line"):
            continue
        body = row["b"] if isinstance(row["b"], dict) else json.loads(row["b"])
        if row["t"] == "gate/senses":
            senses.append((row["at"], bool(body.get("open"))))
        elif row["t"] == "speaker/volume":
            volume.add(json.dumps({key: value for key, value in body.items() if key != "header"}, sort_keys=True))
        elif row["t"] == "ears/level":
            level += [value for key, value in body.items() if key in ("db", "dbfs", "level_db", "rms_db") and isinstance(value, (int, float))][:1]
        elif body.get("words") is not None:
            words[body["line"]].append((row["at"] / 1000, " ".join(bare.findall(body["words"].lower()))))
    senses.sort()
    asleep, played = [], []
    for case in whose.of(folder, "cases.jsonl"):
        if case.get("id") not in plan or not case.get("said"):
            continue
        played.append(case["id"])
        begun = min((clip["from"] for clip in case["said"] if clip.get("from")), default=None)
        now = [is_open for at, is_open in senses if begun is not None and at <= begun]
        if now and not now[-1]:
            asleep.append(case["id"])
    return {"played": played, "asleep": asleep, "volume": sorted(volume), "level": round(statistics.median(level), 1) if level else None, "words": words}


def anew(journal):
    """The programs that decide and had more than one process while the list played."""
    seen = collections.defaultdict(set)
    for row in journal:
        if found := PRINT.match(row):
            seen[found[2]].add(found[3])
    return sorted(name for name in DECIDE if len(seen[name]) > 1)


def unfair(sides, plan):
    """Why the two may not be compared, in words: none is fair."""
    why = []
    for name, side in zip(("without", "with"), sides):
        if missing := sorted(set(plan) - set(side["played"])):
            why.append(f"{name}: {len(missing)} of {len(plan)} not played")
        if len(set(side["played"])) != len(side["played"]):
            why.append(f"{name}: a case is in it twice")
        if side["anew"]:
            why.append(f"{name}: begun anew in the middle: " + ", ".join(side["anew"]))
        if len(side["asleep"]) > 2:
            why.append(f"{name}: asleep at {len(side['asleep'])} cases")
    if sides[0]["volume"] != sides[1]["volume"]:
        why.append("the lamp's volume isn't the same")
    return why


def hour_shift(journal, folder):
    """How far the journal's time of day lies before the bus's time: whole quarters of an hour, by the first line and the list's beginning."""
    first = next(seconds(found[1]) for row in journal if (found := PRINT.match(row)))
    began = next(row["at"] for row in whose.of(folder, "bus.jsonl") if row.get("t") == "ears/level") / 1000
    return round((first - began) / 900) * 900


def test():
    plan = {"a": 1, "b": 1}
    good = {"played": ["a", "b"], "asleep": [], "volume": ["60"], "level": -40, "anew": []}
    assert unfair([good, good], plan) == []
    for other, says in (({"played": ["a"]}, "1 of 2 not played"), ({"played": ["a", "a", "b"]}, "twice"), ({"anew": ["pai-mind"]}, "begun anew"), ({"asleep": ["a", "b", "c"]}, "asleep at 3"), ({"volume": ["75"]}, "volume")):
        for sides in ([good, {**good, **other}], [{**good, **other}, good]):
            assert says in " ".join(unfair(sides, plan)), says
    journal = [f"Dec 31 16:00:{second:02}.500000 lamp pai-mind[{pid}]: pai-call: line {line} was said to: {to} (asked, 500 ms)\n"
               for second, pid, line, to in ((2, 7, "x", "Person"), (4, 7, "x", "Lamp"), (6, 7, "x", "Lamp"), (8, 7, "x", "Person"), (3, 7, "y", "Person"), (5, 7, "y", "Phone"))]
    day = seconds("Dec 31 16:00:00.0")
    words = {"x": [(1, "one"), (3, "one two")], "y": [(1, "one")]}
    assert changes(asked(journal), words, day) == {True: [1, 1], False: [2, 1]}, changes(asked(journal), words, day)
    # Before any word of the line is known nothing is said of it.
    assert changes(asked(journal), {"x": [(9, "late")]}, day) == {True: [0, 0], False: [0, 0]}
    assert anew(journal) == [] and anew(journal + ["Dec 31 16:00:09.000000 lamp pai-mind[8]: up\n"]) == ["pai-mind"]
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if len(argv) != 2 or argv[0].startswith("-"):
        raise SystemExit(__doc__)
    plan = {case["id"]: case for case in json.loads(pathlib.Path(__file__).with_name("whose-40.json").read_text())}
    sides, plays, minds = [], [], []
    for folder in argv:
        journal, side = text(folder), look(folder, plan)
        side["anew"] = anew(journal)
        minds.append(changes(asked(journal), side.pop("words"), hour_shift(journal, folder)))
        sides.append(side)
        plays.append(whose.read(folder, plan))
    why = unfair(sides, plan)
    print("**May the two be compared?** " + ("no: " + " · ".join(why) if why else "yes") + f" · the room, middle level: {sides[0]['level']} and {sides[1]['level']}")
    both = whose.in_both(*plays)
    print("\n| told on both builds | without | with | of |\n|---|---:|---:|---:|")
    for kind in whose.KINDS:
        (old, of), (new, _) = (whose.counted(play)[kind] for play in both)
        print(f"| {kind}, taken | {old} | {new} | {of} |")
    for new, name in ((True, "a new word between"), (False, "no new word")):
        print(f"| the judge's answer goes to or from the lamp, {name} | " + " | ".join(f"{mind[new][1]} of {mind[new][0]}" for mind in minds) + " | |")
    old, now = ({name: got for _, name, got in play} for play in both)
    for name in sorted(name for name in old if old[name] != now.get(name)):
        print(f"- {name}: {whose.TOLD[old[name]]} -> {whose.TOLD[now.get(name)]}")
    print("\n" + ("NO VERDICT: the two can't be compared" if why else whose.verdict(*plays)))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
