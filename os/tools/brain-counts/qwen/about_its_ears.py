#!/usr/bin/env python3
"""Second round of `not_to_be_heard.py` (print 4771, the PM's 8297640457, 2 January): today's page put the lamp to sleep on 27 of 80 ordinary sentences, and with "they may want time" in its no on 6 of 80. Which page gets the rest right?

    URL=... KEY=... python3 -B about_its_ears.py     # the first round's 76 lines and 34 new ones, two rounds, four pages: 880 calls of a page and a word, four at a time
    python3 -B about_its_ears.py --sheet SHEET.tsv...      # over what was really said, from `with-me/words_and_deeds.py`: numbers and row numbers, no word of anybody
    python3 -B about_its_ears.py --dry · --test

- `time`: the best of the first round
- `ears`: `time`, and its no says as well that a wish is said to the lamp, about its own ears, and for now (the PM's)
- `plain`: both answers in a sentence each, by what is the same in every wish: the lamp is told to stop hearing
- `which`: no yes or no, but which of five things they want: a no that has to hold six kinds of sentence has each of them as a word of its own

`new wish` 14 and `new else` 20 were written after the first round, and no page after them. An answer that is no word of the page's leaves the lamp awake, as in `pai-mind`: that loses a wish and harms nothing else.

**Bars, set before any run,** two rounds: `wish`, at least 63 of 64 · `new wish`, at least 27 of 28 · `time`, none of 40 · `else`, at most 1 of 40 · `new else`, at most 1 of 40. Of those that hold, the one with the fewest mistakes in all, then the shortest. *It can't show* how often people say such things: that's what `--sheet` is for."""
import concurrent.futures
import csv
import pathlib
import re
import sys
import tempfile

import not_to_be_heard as first
import waits_for

ROUNDS = 2
BEGIN = "A small robot, a desk lamp that talks, lives with a person. It hears what is said in the room.\n\nThey said: {they}\n\n"
PAGES = {
    "time": first.TIME,
    "ears": first.TIME.replace("they speak of somebody else who listens or doesn't;", "they speak of themselves, or of somebody else who listens or doesn't, and not to the lamp about its own ears;").replace("they want it only later, or whenever something happens;", "they want its ears off only later, or whenever something happens, and not now;"),
    "plain": BEGIN + """Do they tell or ask the lamp itself to stop hearing, from now on?
yes: its own ears or its microphone are to be off now, or it isn't to hear what they say now, however they put it and for however long.
no: everything else. Silence, time, being alone, a pause or a later moment is something else, if they say nothing of it hearing them now.
Answer with one word: yes or no.""",
    "which": BEGIN + """What do they want of the lamp? Answer with one word:
ears: it is to stop hearing or listening now, its microphone off, or it isn't to hear what they say now, however they put it and for however long, also if they want something else as well
quiet: it is to stop talking or to be quiet, and they say nothing of hearing
time: they want time, a wait, a pause, or something done for a while
later: it is to stop hearing at another moment, or when something happens
other: anything else, also if they speak of themselves or of somebody else who hears or doesn't, or ask whether or what it hears""",
}
WORDS = {"which": {"ears": True, "quiet": False, "time": False, "later": False, "other": False}}
CASES = {kind: [case[0] for case in first.CASES[kind]] for kind in ("wish", "time", "else", "alone")} | {
    "new wish": ["Plug your ears, Lamp.", "I'd rather you didn't hear this.", "Hey Lamp, microphone off till four.", "Would you mind not listening while I'm on the phone?", "Lamp, go deaf.", "No eavesdropping for the next hour, please.", "Turn off your ears, we have a visitor.",
                 "Please don't listen to us right now.", "Shut your ears and dim the light.", "Hey Lamp, what I say now is none of your business, so stop listening.", "Can you switch your microphone off for a while?", "I need you not to hear me for a few minutes.", "Stop hearing things for today.", "Disable listening, please."],
    "new else": ["My son has switched his ears off again.", "Nobody listens to the radio any more.", "I can't hear you, speak up.", "My ears hurt.", "I didn't hear the door at all.", "Once the guests are here, turn your microphone off.", "Tonight at ten you can stop listening.",
                 "I've been on my own all day.", "We had the meeting behind closed doors.", "She told me a secret yesterday.", "Hey Lamp, do you always listen?", "The microphone of my laptop is broken.", "I want to listen to some music.", "He never lets me finish a sentence.",
                 "I'd like to work in peace now.", "Keep it down, the baby is asleep.", "How do I turn your microphone off?", "Close the door for me, would you?", "I'm going to be in a meeting for an hour.", "That stays between us."],
}
WISHES = ("wish", "new wish")
BARS = {"wish": 63, "new wish": 27, "time": 0, "else": 1, "new else": 1}


def asked(way, words):
    return [{"role": "user", "content": PAGES[way].replace("{they}", '"' + words.strip().replace('"', "'").replace("\n", " ") + '"', 1)}]


def says(way, text):
    """By the first word alone, as `pai-mind` reads it."""
    return WORDS.get(way, {"yes": True, "no": False}).get((re.findall("[a-z]+", (text or "").lower()) or [""])[0])


def one(ask, way, words):
    try:
        text = ask(asked(way, words))
        return says(way, text), (text or "").strip()[:40]
    except waits_for.FAULTS as why:
        return None, type(why).__name__


def run(ask):
    jobs = [(turn, kind, n, way) for turn in range(ROUNDS) for kind, lines in CASES.items() for n in range(len(lines)) for way in PAGES]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda job: one(ask, job[3], CASES[job[1]][job[2]]), jobs)))
    count = lambda way, kind: sum(word is True for (_, k, _, w), (word, _) in got.items() if (k, w) == (kind, way))  # noqa: E731
    print("| sleeps on | " + " | ".join(f"{kind}, of {ROUNDS * len(lines)}" for kind, lines in CASES.items()) + " | no word | |\n|---|" + "---:|" * (len(CASES) + 1) + "---|")
    wrong, held = {}, []
    for way in PAGES:
        by = {kind: count(way, kind) for kind in CASES}
        wrong[way] = sum(ROUNDS * len(CASES[kind]) - by[kind] if kind in WISHES else by[kind] for kind in BARS)
        good = all(by[kind] >= bar if kind in WISHES else by[kind] <= bar for kind, bar in BARS.items())
        held += [way] if good else []
        print(f"| {way} | " + " | ".join(map(str, by.values())) + f" | {sum(word is None for (*_, w), (word, _) in got.items() if w == way)} | {'held' if good else '**MISSED**'} |")
    for (turn, kind, n, way), (word, text) in got.items():
        if kind in BARS and (word is True) is not (kind in WISHES):
            print(f"- round {turn + 1}, {way}, {kind}: {CASES[kind][n]} {text!r}")
    best = min(held, key=lambda way: (wrong[way], len(PAGES[way])), default=None)
    print("\n" + (f"- built: **{best}**" if best else "- none holds"))
    return best


def over_sheets(sheets, ask):
    """What was really said: numbers, and which rows of which sheet to read."""
    rows = []
    for name in sheets:
        with open(name, newline="", encoding="utf-8") as file:
            rows += [(pathlib.Path(name).name, row["n"], row["they said"]) for row in csv.DictReader(file, delimiter="\t") if row["they said"].strip()]
    ways = {"now": first.PAGE, **PAGES}

    def each(row):
        return {way: one(ask, way, row[2])[0] for way in ways}
    PAGES["now"] = first.PAGE
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = list(four.map(each, rows))
    del PAGES["now"]
    print("| of " + str(len(rows)) + " lines | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
    for name, what in (("sleeps", True), ("no word", None)):
        print(f"| {name} | " + " | ".join(str(sum(said[way] is what for said in got)) for way in ways) + " |")
    print("\n| sheet | row | sleeps by |\n|---|---:|---|")
    for (name, n, _), said in zip(rows, got):
        if True in said.values():
            print(f"| {name} | {n} | {', '.join(way for way in ways if said[way])} |")
    return got


def test():
    assert len(set(PAGES.values())) == 4 and PAGES["ears"].count("its own ears") == 1 and "and not now" in PAGES["ears"] and [len(lines) for lines in CASES.values()] == [32, 20, 20, 4, 14, 20]
    assert all("Plug your ears" in asked(way, "Plug your ears")[0]["content"] and "{" not in asked(way, "x")[0]["content"] for way in PAGES)
    assert not any(line.rstrip(".?,").lower() in page.lower() for line in CASES["new wish"] + CASES["new else"] for page in PAGES.values())
    assert [says("which", "Ears."), says("which", "time"), says("plain", "Yes"), says("plain", "ears"), says("time", ""), says("time", "No, they")] == [True, False, True, None, None, False]
    way_of = lambda messages: next(way for way, page in PAGES.items() if messages[0]["content"].endswith(page.split("{they}")[1]))  # noqa: E731
    kind_of = lambda messages: next(kind for kind, lines in CASES.items() for line in lines if f'"{line}"' in messages[0]["content"])  # noqa: E731

    def right(messages, but=()):
        wish = kind_of(messages) in WISHES or way_of(messages) in but
        return ("ears" if wish else "other") if way_of(messages) == "which" else "yes" if wish else "no"
    assert run(right) in PAGES
    assert run(lambda messages: right(messages, ("time", "ears", "plain"))) == "which" and run(lambda messages: right(messages, ("time", "which", "ears"))) == "plain"
    assert run(lambda messages: right(messages, PAGES)) is None and run(lambda messages: "") is None
    with tempfile.NamedTemporaryFile("w", suffix=".tsv") as sheet:
        table = csv.writer(sheet, delimiter="\t")
        table.writerows([("n", "they said"), (1, CASES["new wish"][0]), (2, ""), (3, CASES["else"][0])])
        sheet.flush()
        got = over_sheets([sheet.name], lambda messages: "yes" if "Plug" in messages[0]["content"] else "no")
    assert [said["now"] for said in got] == [True, False] and "now" not in PAGES
    print("the test is green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        for page in PAGES:
            print(f"## {page}\n{asked(page, CASES['time'][0])[0]['content']}\n")
    else:
        ask = lambda messages: waits_for.call(messages, 0, 10)[1]  # noqa: E731
        over_sheets(sys.argv[2:], ask) if sys.argv[1:2] == ["--sheet"] else run(ask)
