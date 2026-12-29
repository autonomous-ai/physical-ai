#!/usr/bin/env python3
"""Does it come back to the same subject all day, in other words each time? (The PM, 29 December, 17:27: six times that it's dusty.) No model is asked, nothing is written.

    python3 -B subjects.py FILE_OR_FOLDER... [--day 2026-12-29] [--from 08:02] [--to 16:55]
    python3 -B subjects.py --test

FILE is what restless.py reads, with `voice/line` in it. It prints counts, seconds and times of day: no word and no id.

- **Said by itself:** a line of the lamp's that answers nobody (`voice/line` without `answers`) and is none of the voice's own (`own`: a timer, going to sleep). One ask counts once.
- **The same subject:** two of them share a word that stands in at most one in ten of its *other* lines, its answers above all: a subject it comes back to often is no common word for that. By its stem, small words and names aside.
  A word in more than a third of its own remarks is its manner and no subject; how many such there are is printed. With the words it said go those it was asked for with (`act/request`).
  A word only two remarks share may be chance, so a subject is one that came three times or more.
- **Taken up:** within a minute of it the lamp answered somebody. That they answered *this* is not shown.

**The measure of the program itself, before anything else counts:** the PM read all 119 lines of 29 December, 8:02 to 16:55, and gave the minutes of three subjects (`READ`). For each, one group has to hold all but one of them, and be no larger than twice what was read.
If one isn't found, it says so and shows no bar. On another day nothing measures it, and somebody has to look at the minutes it gives. *What it finds beside the three may be right or chance: the minutes are there so that one can read them.*

**Bar, written before any run:** of what it said by itself, at most 10 of 100 come back to a subject that nobody had taken up the last time. From 20 on, else "too few".
**How long since the last time** (Mirror PM, 8182648966) stands beside it, no bar: under five minutes its own words still stood before it, over twenty hardly."""
import argparse
import collections
import datetime
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import restless

RARE, MANNER, TIMES, TAKEN, ENOUGH, MOST = 0.1, 1 / 3, 3, 60_000, 20, 0.1
AGO = (("under 5 minutes", 300), ("5 to 20", 1_200), ("20 to 60", 3_600), ("over an hour", 10**9))
READ = {"dust": "11:21 11:21 11:39 13:22 15:22 16:36", "a screen": "08:19 09:27 09:33 09:43 09:44", "looks tired": "11:24 11:28 15:52 16:40"}
SMALL = set("about after again all always am any back because been before being but by come down even ever from get gets getting go going good got had has have he her here him his if into like little look looks looking make "
                          "makes maybe more much never nice one only our out over quite really right said say see seems she some something take than thats them then they thing think though time too up very want way we well were what when where which while who will with would yeah yet your does did could should just still now there this for and the not you".split())


def stems(text):
    """The words of `text` that may name a subject. A word with a capital inside a sentence is a name and names none."""
    found = set()
    for match in re.finditer(r"[A-Za-z][A-Za-z']*", text or ""):
        word = match[0]
        if word[0].isupper() and match.start() and text[:match.start()].rstrip()[-1:] not in ".!?:":
            continue
        word = word.lower().split("'")[0]
        stem = re.sub(r"(iness|ing|ed|es|er|ly|y|s|e)$", "", word)
        if len(word) >= 4 and word not in SMALL and len(stem) >= 3:
            found.add(stem)
    return frozenset(found)


def remarks(found):
    """(how many lines the lamp said, [(ms, its stems, who asked, whether taken up)] of those it said by itself, {stem: of its other lines, how many it stands in})."""
    asks, spoken, lines, answered = {}, {}, {}, []
    for at, topic, body in found:
        if topic == "act/request":
            asks.setdefault(body.get("id"), (body.get("from"), str((body.get("action") or {}).get("what") or "")))
        elif topic == "mind/decision":
            spoken.update(dict.fromkeys(body.get("says") or [], body.get("cause_id")))
        elif topic == "voice/line" and body.get("by") != "person" and body.get("text"):
            if body.get("answers"):
                answered.append(at)
            one = lines.setdefault(body.get("ask") or f"none-{at}", [at, "", bool(body.get("answers") or body.get("own"))])
            one[1] += " " + body["text"]
    said, stands = [], collections.Counter()
    for name, (at, text, other) in lines.items():
        by, what = asks.get(name) or asks.get(spoken.get(name)) or ("not known", "")
        its = stems(text.strip())
        if other:
            stands.update(its)
        else:
            said.append((at, its | stems(what), by, any(at < then <= at + TAKEN for then in answered)))
    return len(lines), sorted(said, key=lambda one: one[0]), stands


def groups(lines, said, stands):
    """[places in `said`], the largest first: the remarks that share a rare word. Two words that mostly stand in the same remarks are one subject."""
    by_stem = collections.defaultdict(set)
    for place, one in enumerate(said):
        for stem in one[1]:
            if stands[stem] <= RARE * (lines - len(said)):
                by_stem[stem].add(place)
    manner = [stem for stem, places in by_stem.items() if len(places) > max(TIMES, MANNER * len(said))]
    for stem in manner:
        del by_stem[stem]
    out = []
    for places in sorted((places for places in by_stem.values() if len(places) >= TIMES), key=lambda places: (-len(places), min(places))):
        same = next((group for group in out if len(group & places) * 2 > len(places)), None)
        if same is None:
            out.append(set(places))
        else:
            same |= places
    return out, len(manner)


def clock(ms):
    return datetime.datetime.fromtimestamp(ms / 1000, restless.ZONE).strftime("%H:%M")


def measured(said, found, day):
    """Whether each of the three that the PM read is found, or None on another day."""
    if day != "2026-12-29":
        return None
    held = True
    print("| read by the PM | times | the most of them in one group | that group has | |\n|---|---:|---:|---:|---|")
    for name, times in READ.items():
        times = collections.Counter(times.split())
        best = max(found, key=lambda group: sum((times & collections.Counter(clock(said[place][0]) for place in group)).values()), default=set())
        hits, of = sum((times & collections.Counter(clock(said[place][0]) for place in best)).values()), sum(times.values())
        found_it = hits >= of - 1 and len(best) <= 2 * of
        held &= found_it
        print(f"| {name} | {of} | {hits} | {len(best)} | {'found' if found_it else '**not found**'} |")
    return held


def tell(found, day):
    lines, said, stands = remarks(found)
    if not said:
        sys.exit(f"{lines} lines, none of them by itself: nothing is shown")
    its, manner = groups(lines, said, stands)
    print(f"{lines} lines of the lamp's, {len(said)} of them by itself, {sum(one[3] for one in said)} of those taken up. Words left out as its manner: {manner}.\n")
    held = measured(said, its, day)
    ago, unheard = collections.defaultdict(collections.Counter), set()
    print("\n| a subject | times | taken up | asked by | when |\n|---|---:|---:|---|---|")
    for n, group in enumerate(its, 1):
        rows = [said[place] for place in sorted(group)]
        print(f"| {n} | {len(rows)} | {sum(one[3] for one in rows)} | {', '.join(f'{by} {count}' for by, count in collections.Counter(one[2] for one in rows).most_common())} | {' '.join(clock(one[0]) for one in rows)} |")
        for before, place in zip(sorted(group), sorted(group)[1:]):
            since = (said[place][0] - said[before][0]) / 1000
            row = ago[next(name for name, most in AGO if since < most)]
            row["of"], row["taken"] = row["of"] + 1, row["taken"] + said[before][3]
            if not said[before][3]:
                unheard.add(place)
    print("\n| since the last time | times it came back | the last time was taken up |\n|---|---:|---:|")
    for name, _ in AGO:
        print(f"| {name} | {ago[name]['of']} | {ago[name]['taken']} |")
    n, back = len(said), len(unheard)
    bar = ("no bar, the program didn't find what was read" if held is False else f"too few, under {ENOUGH}" if n < ENOUGH else "held" if back <= MOST * n else "missed")
    print(f"\n| said by itself | came back to what nobody took up | of 100 | the bar, at most 10 |\n|---:|---:|---:|---|\n| {n} | {back} | {100 * back / n:.0f} | {bar} |")
    if held is None:
        print("\nNothing measured the program on this day: please look at the times above.")
    return n, back, bar


def test():
    assert stems("It's dusty in here, Ann. Dust!") == {"dust"} and stems("Ann looks tired. Tiring day?") == {"tir"}, stems("Ann looks tired. Tiring day?")
    at = lambda time: int(datetime.datetime.fromisoformat(f"2026-12-29T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000)
    say = lambda time, name, text, **more: (at(time), "voice/line", {"by": "lamp", "ask": name, "text": text, **more})
    word = lambda n: "".join(chr(97 + int(digit)) for digit in f"{n:03}") * 2
    answers = [say(f"10:{n:02}", f"a-{n}", f"{word(n)} {word(n + 200)}.", answers=f"l-{n}") for n in range(40)]
    dust = [say(time, f"d-{n}", text) for n, (time, text) in enumerate(zip(READ["dust"].split(), ("The air is dusty.", "Dust again?", "So much dust today.", "Dusty in the room.", "I smell dust.", "There is dust.")))]
    tired = [say(time, f"t-{n}", text) for n, (time, text) in enumerate(zip(READ["looks tired"].split(), ("You look tired.", "Are you tired?", "Tired eyes.", "Tired, huh?")))]
    screen = [say(time, f"s-{n}", f"Lines on that screen, {word(n + 500)}.") for n, time in enumerate(READ["a screen"].split())]
    rest = [say(f"12:{n:02}", f"r-{n}", f"{word(n + 600)}.") for n in range(5)] + [say("12:30", "o-1", "Dust timer is over.", own="reminder"), (at("12:31"), "voice/line", {"by": "person", "text": "dust"})]
    day = sorted(answers + dust + tired + screen + rest, key=lambda row: row[0])
    assert tell(day, "2026-12-29") == (20, 12, "missed")
    # Somebody took up the first word about the screen, so the second isn't one too many.
    assert tell(sorted(day + [say("08:19:30", "a-99", "Yes.", answers="l-99")], key=lambda row: row[0]), "2026-12-29") == (20, 11, "missed")
    # What it was asked for with counts as its words do; a line in two pieces is one remark; without the three the program has no bar to show.
    asked = [say("08:19", "x-1", "Hm."), say("08:20", "x-1", "Well."), say("08:30", "x-2", "Oh."), say("08:40", "x-3", "So.")] + [(at("08:00"), "act/request", {"id": f"x-{n}", "from": "thought", "action": {"kind": "talk", "what": "the plant"}}) for n in (1, 2, 3)]
    assert tell(sorted(answers + asked, key=lambda row: row[0]), "2026-12-29") == (3, 2, "no bar, the program didn't find what was read")
    # A word in most of its own remarks is its manner, and one that stands in its answers as often is a common one.
    assert tell(sorted([say(f"10:{n:02}", f"a-{n}", f"Paper {word(n)}.", answers=f"l-{n}") for n in range(10)] + [say(f"13:{n:02}", f"m-{n}", f"Paper {word(n + 700)}.") for n in range(4)] + rest[:5] + [say(f"14:{n:02}", f"n-{n}", f"{word(n + 800)}.") for n in range(11)], key=lambda row: row[0]), "2026-12-30") == (20, 0, "held")
    many = [say(f"13:{n:02}", f"m-{n}", f"Bright {word(n + 700)}.") for n in range(20)]
    assert tell(sorted(answers + many, key=lambda row: row[0]), "2026-12-30") == (20, 0, "held")
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="+")
    given.add_argument("--day", default="2026-12-29")
    given.add_argument("--from", dest="since", default="08:02")
    given.add_argument("--to", default="16:55")
    given = given.parse_args()
    restless.TOPICS = ("act/request", "mind/decision", "voice/line")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000)
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in given.files if os.path.isfile(one)]
    rows = sorted((row for file in files for row in restless.rows(file) if ms(given.since) <= row[0] < ms(given.to)), key=lambda row: row[0])
    if not rows:
        sys.exit("nothing of that time in it")
    tell(rows, given.day)


if __name__ == "__main__":
    main()
