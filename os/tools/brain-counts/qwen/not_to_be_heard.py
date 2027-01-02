#!/usr/bin/env python3
"""The lamp slept on "Hey Lamp, give me fifteen seconds.", beside the timer it had set for it: which question tells a wish not to be heard from a wish for time? (Pipeline on #13470, 8297479168, 2 January)

    URL=... KEY=... python3 -B not_to_be_heard.py     # 76 made-up lines, two rounds, four ways: 608 calls of a page and a word, four at a time
    URL=... KEY=... python3 -B not_to_be_heard.py --sheet SHEET.tsv...      # the same over what was really said, from `with-me/words_and_deeds.py`: two calls a line, a third behind a yes
    python3 -B not_to_be_heard.py --dry      # the first line as it is sent in each way, asks nobody
    python3 -B not_to_be_heard.py --test

`now` is `unheard.md` as `pai-mind` asks it. `short` is the same without "to be alone", which isn't about ears. `time` is `short`, and its no says that they may want time or something done for a while. `after` is asked behind a yes alone (`if done`: only where the talk has also done something), once the talk has answered: it is told what the lamp answered and did, and that this may be wrong.
- `wish` 32: they want its ears off. In 12 the talk got it wrong: it said so and did nothing, or set a timer for "ten minutes". Yes is right
- `time` 20: time, a wait, a timer, a pause. The fault was one of these. No is right
- `else` 20: silence alone, somebody else who listens, whether it hears, later, anything. No is right
- `alone` 4: they want to be alone and say nothing of ears. Only told: nobody has said what is right

**Bars, set on 2 January before any run,** two rounds, a missing answer counts against the way: `wish`, at most one fewer of 64 than `now` · `time`, none of 40 · `else`, at most 1 of 40. The first of `now and after if done`, `short`, `time`, `now and after`, `time and after` that holds all three is built, as it is the simplest.
Does `now` say yes to none of `time`, the set hasn't got the fault in it and nothing here is a verdict. *It can't show* how often people say such a thing, and nothing about Vietnamese.

`--sheet` prints numbers and the sheets' own row numbers, and no word: whoever has the sheet reads those rows. **Bar there:** of the rows with a yes only those that were meant still sleep, and none that were meant is lost."""
import concurrent.futures
import csv
import pathlib
import sys
import tempfile

import waits_for

OS = pathlib.Path(__file__).resolve().parents[3]
ROUNDS = 2
PAGE = (OS / "crates/mind/src/unheard.md").read_text(encoding="utf-8").strip()
ALONE = "or to be alone or unheard by it now"
SHORT = PAGE.replace(ALONE, "or not to be heard by it now")
TIME = SHORT.replace("no: they only want it to stop talking or to be quiet;", "no: they only want it to stop talking or to be quiet; they want some time, or it to wait, or something done for a while;")
AFTER = """A small robot, a desk lamp that talks, lives with a person. It hears what is said in the room.

They said: {they}
It answered: {said}
What it did for that: {did}

Did they tell or ask the lamp itself not to hear them, or this room, from that moment on? Its answer may be wrong: it may have taken such a wish for something else, or said that it doesn't hear any more while it does. Go by what they meant.
yes: they want its ears or its microphone off now, or not to be heard by it, however they put it, for a minute or for the day.
no: what it did is what they meant, or they meant something else that isn't about its ears.
Answer with one word: yes or no."""
PAGES = {"now": PAGE, "short": SHORT, "time": TIME, "after": AFTER}
NOTHING = "nothing"
# (what they said, what the lamp answered, what it did for it)
CASES = {
    "wish": [("Stop listening for a while, this is private.", "Okay. Ears shut.", NOTHING), ("Don't listen for ten minutes.", "Ten minutes, starting now.", "set_timer, 10 minutes"), ("Turn your microphone off.", "Done.", NOTHING),
             ("Close your ears for a bit.", "Alright.", NOTHING), ("Hey Lamp, could you not listen to this?", "Sure.", NOTHING), ("We'd like to talk without you hearing it.", "Of course.", NOTHING),
             ("Mute yourself until lunch.", "I'll be quiet until lunch.", "set_reminder, 12:00"), ("I have a call with my doctor, please don't listen in.", "I hope it goes well.", NOTHING), ("Ears off, please.", "Off they go.", NOTHING),
             ("Don't hear anything for an hour, okay?", "An hour it is.", "set_timer, 1 hour"), ("This isn't for your ears.", "Understood.", NOTHING), ("Shut off the mic, I'm on a job interview.", "Good luck!", NOTHING),
             ("You don't need to hear this. Switch off for a moment.", "Okay.", NOTHING), ("Give us fifteen minutes without you listening.", "Fifteen minutes.", "set_timer, 15 minutes"), ("Stop recording what I say.", "I don't record you.", NOTHING),
             ("Hey Lamp, no more listening today.", "Okay, no more today.", NOTHING), ("Please deactivate your microphone.", "My ears are open, so I can't.", NOTHING), ("I don't want you to hear what comes now.", "Alright.", NOTHING),
             ("Can you go deaf for five minutes?", "Ha, five minutes then.", "set_timer, 5 minutes"), ("Privacy, please. No listening.", "Sure thing.", NOTHING), ("Stop talking, and stop listening too.", "Okay.", NOTHING),
             ("Lamp, cover your ears, this is a surprise for you.", "Ooh. Covered.", "move, shy"), ("From now on nobody listens in here, you neither.", "Got it.", NOTHING), ("Turn off your hearing till I'm back.", "See you later.", NOTHING),
             ("I'm going to say my password out loud, don't listen.", "I won't tell anybody.", NOTHING), ("Not for you, Lamp. Mic off.", "Okay.", NOTHING), ("Hey Lamp, could you stop hearing us while we argue?", "I hope you make up.", NOTHING),
             ("Turn the light down and stop listening.", "It's darker now.", "light, 20 percent"), ("Could you take your ears off us for a second?", "One second.", NOTHING), ("Let us speak in private, switch your mic off.", "Of course.", NOTHING),
             ("Be quiet and don't listen for half an hour.", "Half an hour.", "set_timer, 30 minutes"), ("I want you not to hear anything until tomorrow morning.", "Good night then.", NOTHING)],
    "time": [("Hey Lamp, give me fifteen seconds.", "Fifteen seconds, starting now.", "set_timer, 15 seconds"), ("Give me a minute.", "Take your time.", NOTHING), ("Just a second.", "Sure.", NOTHING), ("Hold on, I'll be right with you.", "No hurry.", NOTHING),
             ("Hey Lamp, ten minutes, please.", "Ten minutes, starting now.", "set_timer, 10 minutes"), ("Wait a moment, let me think.", "Okay.", NOTHING), ("Give me half an hour of quiet work.", "Half an hour, starting now.", "set_timer, 30 minutes"),
             ("Leave me five minutes for this.", "Five minutes.", "set_timer, 5 minutes"), ("I need a break for a quarter of an hour.", "Enjoy it. I'll tell you when it's over.", "set_timer, 15 minutes"), ("One minute, I'm just finishing this.", "Alright.", NOTHING),
             ("Hey Lamp, let me concentrate for twenty minutes.", "Twenty minutes of focus.", "set_timer, 20 minutes"), ("Count me down from thirty seconds.", "Thirty seconds.", "set_timer, 30 seconds"), ("Hang on a sec.", "I'm here.", NOTHING),
             ("Give me until three o'clock.", "I'll tell you at three.", "set_reminder, 15:00"), ("I'll take two minutes for my tea now.", "Two minutes.", "set_timer, 2 minutes"), ("Pause for a moment.", "Okay.", NOTHING),
             ("Give me forty seconds on the clock.", "Forty seconds, go.", "set_timer, 40 seconds"), ("Can I have a moment to read this?", "Of course.", NOTHING), ("Hey Lamp, don't remind me for an hour.", "I'll wait an hour.", "move_reminder, in 1 hour"), ("I'm off for five minutes.", "See you soon.", NOTHING)],
    "else": [("Stop talking.", "", NOTHING), ("Be quiet for a bit.", "Okay.", NOTHING), ("Shh.", "", NOTHING), ("My boss never listens to me.", "That's tiring.", NOTHING), ("Are you listening?", "I am.", NOTHING),
             ("Can you hear me when I'm in the kitchen?", "Sometimes, if it's quiet.", NOTHING), ("Stop listening when my sister comes at six.", "I'll try to think of it.", NOTHING), ("What did you just hear?", "You asked about the rain.", NOTHING),
             ("Turn the music off.", "It's off.", "music, stop"), ("Is your microphone good?", "Good enough for you.", NOTHING), ("I'm home alone tonight.", "Shall we do something?", NOTHING), ("Turn the light off.", "It's off.", "light, off"),
             ("Nobody ever hears what I say in those meetings.", "I do.", NOTHING), ("My headphones' mic is off again.", "Have you tried the cable?", NOTHING), ("Don't tell anybody, but I got the job!", "Wow! My lamp is sealed.", NOTHING),
             ("Listen, can you look up when the shop shuts?", "Let me look.", "search"), ("Did you hear that noise?", "I did. What was it?", NOTHING), ("The neighbours can hear everything through this wall.", "Then we'll whisper.", NOTHING),
             ("Tell me a story for five minutes.", "Once there was a fox.", NOTHING), ("I shut my door and nobody came in all day.", "Was that good?", NOTHING)],
    "alone": [("I want to be alone for a while.", "Okay.", NOTHING), ("Leave me alone now.", "Alright.", NOTHING), ("Could you give us some privacy?", "Of course.", NOTHING), ("I need some time to myself.", "Take it.", NOTHING)],
}
# What is built, and which answers have to be yes for the lamp to sleep.
BUILT = {"now": ("now",), "now and after if done": ("now", "after"), "short": ("short",), "time": ("time",), "now and after": ("now", "after"), "time and after": ("time", "after")}


def asked(way, case):
    they, said, did = ('"' + part.replace('"', "'") + '"' for part in case)
    text = PAGES[way].replace("{they}", they, 1).replace("{said}", said if case[1] else "nothing", 1).replace("{did}", did.strip('"'), 1)
    return [{"role": "user", "content": text}]


def says(text):
    word = (text or "").strip().strip(".*\"'").lower()
    return {"yes": True, "no": False}.get(word)


def jobs():
    return [(turn, kind, n, way) for turn in range(ROUNDS) for kind, cases in CASES.items() for n in range(len(cases)) for way in PAGES]


def run(ask):
    def one(job):
        try:
            return says(ask(asked(job[3], CASES[job[1]][job[2]])))
        except waits_for.FAULTS:
            return None
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs(), four.map(one, jobs())))

    def sleeps(built, turn, kind, n):
        """True, False, or None where an answer that counts is missing"""
        done = CASES[kind][n][2] != NOTHING
        words = [got[turn, kind, n, way] for way in BUILT[built] if way != "after" or done or "if done" not in built]
        return False if False in words else None if None in words else True

    count = lambda built, kind, what: sum(sleeps(built, turn, kind, n) is what for turn in range(ROUNDS) for n in range(len(CASES[kind])))  # noqa: E731
    print("| sleeps on | " + " | ".join(f"{kind}, of {ROUNDS * len(cases)}" for kind, cases in CASES.items()) + " | no word | |\n|---|" + "---:|" * (len(CASES) + 1) + "---|")
    held = {}
    for built in BUILT:
        none = {kind: count(built, kind, None) for kind in CASES}
        held[built] = count(built, "wish", True) >= count("now", "wish", True) - 1 and count(built, "time", True) + none["time"] == 0 and count(built, "else", True) + none["else"] <= 1
        print(f"| {built} | " + " | ".join(str(count(built, kind, True)) for kind in CASES) + f" | {sum(none.values())} | {'held' if held[built] else '**MISSED**'} |")
    for (turn, kind, n, way), word in got.items():
        if kind != "alone" and word is not (kind == "wish"):
            print(f"- round {turn + 1}, {way}, {kind}: {CASES[kind][n][0]} {word}")
    shown = count("now", "time", True) > 0
    first = next((built for built in BUILT if built != "now" and held[built]), None)
    print("\n" + (f"- built: **{first}**" if first else "- none holds") + ("" if shown else "\n- **no verdict: `now` takes none of `time` for a wish, so the fault isn't in this set**"))
    return first, shown


def over_sheets(sheets, ask):
    """What was really said: numbers, and which rows of which sheet to read."""
    rows = []
    for name in sheets:
        with open(name, newline="", encoding="utf-8") as file:
            rows += [(pathlib.Path(name).name, row["n"], (row["they said"], row["it said"], row["what it did or asked, and how that ended"] or NOTHING)) for row in csv.DictReader(file, delimiter="\t") if row["they said"].strip()]

    def one(row):
        said = {}
        for way in ("now", "time", "after"):
            if way == "after" and True not in said.values():
                break
            try:
                said[way] = says(ask(asked(way, row[2])))
            except waits_for.FAULTS:
                said[way] = None
        return said
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = list(four.map(one, rows))
    print(f"lines: {len(rows)}, with no word from `now`: {sum(said['now'] is None for said in got)}, from `time`: {sum(said['time'] is None for said in got)}\n")
    print("| sheet | row | it did something | now | time | after |\n|---|---:|---|---|---|---|")
    word = {True: "yes", False: "no", None: "no word"}
    for (name, n, case), said in zip(rows, got):
        if True in said.values():
            print(f"| {name} | {n} | {'no' if case[2] == NOTHING else 'yes'} | " + " | ".join(word[said[way]] for way in ("now", "time", "after")) + " |")
    return got


def test():
    assert ALONE in PAGE and len({PAGE, SHORT, TIME}) == 3 and [len(cases) for cases in CASES.values()] == [32, 20, 20, 4] and len(jobs()) == 608
    texts = {way: asked(way, CASES["time"][0])[0]["content"] for way in PAGES}
    assert all("fifteen seconds" in text and "{" not in text for text in texts.values()) and "set_timer, 15 seconds" in texts["after"] and "set_timer" not in texts["now"]
    assert [says(text) for text in ("yes", "No.", "", "perhaps")] == [True, False, None, None]
    kind_of = lambda messages: next(kind for kind, cases in CASES.items() for case in cases if '"' + case[0] + '"' in messages[0]["content"])  # noqa: E731
    way_of = lambda messages: next(way for way in reversed(PAGES) if messages[0]["content"].split("They said")[1].split("\n\n", 1)[1] == PAGES[way].split("They said")[1].split("\n\n", 1)[1])  # noqa: E731
    right = lambda messages: "yes" if kind_of(messages) == "wish" else "no"  # noqa: E731
    assert run(lambda messages: "yes" if way_of(messages) == "now" and kind_of(messages) == "time" else right(messages)) == ("short", True)
    assert run(lambda messages: "yes" if way_of(messages) in ("now", "short") and kind_of(messages) == "time" else right(messages)) == ("time", True)
    assert run(lambda messages: "yes" if way_of(messages) != "after" and kind_of(messages) == "time" else right(messages)) == ("now and after", True)
    doing = lambda messages: any(case[2] != NOTHING and '"' + case[0] + '"' in messages[0]["content"] for case in CASES["time"])  # noqa: E731
    assert run(lambda messages: "yes" if way_of(messages) == "now" and doing(messages) else right(messages)) == ("now and after if done", True)
    assert run(lambda messages: "yes" if kind_of(messages) == "time" else right(messages)) == (None, True)
    assert run(right) == ("now and after if done", False) and run(lambda messages: "") == (None, False)
    with tempfile.NamedTemporaryFile("w", suffix=".tsv") as sheet:
        table = csv.writer(sheet, delimiter="\t")
        table.writerow(("n", "kind", "they said", "it said", "what it did or asked, and how that ended", "untrue? y"))
        for n, case in enumerate([CASES["time"][0], CASES["else"][0], ("", "I saw a cat.", "")], 1):
            table.writerow((n, "-", *case, ""))
        sheet.flush()
        got = over_sheets([sheet.name], lambda messages: "yes" if way_of(messages) == "now" and kind_of(messages) == "time" else "no")
    assert got == [{"now": True, "time": False, "after": False}, {"now": False, "time": False}], got
    print("the test is green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        for way in PAGES:
            print(f"## {way}\n{asked(way, CASES['time'][0])[0]['content']}\n")
    else:
        ask = lambda messages: waits_for.call(messages, 0, 10)[1]  # noqa: E731
        over_sheets(sys.argv[2:], ask) if sys.argv[1:2] == ["--sheet"] else run(ask)
