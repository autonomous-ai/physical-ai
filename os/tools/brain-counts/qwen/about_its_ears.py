#!/usr/bin/env python3
"""Third round of `not_to_be_heard.py` (prints 4771, 4774; the PM's 8298185999, 2 January): one page lost 1 of 92 wishes and slept on 18 of 120 ordinary sentences, another lost 10 and slept on 3. Is there one question that does both, or does it take the two at once?

    URL=... KEY=... python3 -B about_its_ears.py     # 142 lines, two rounds, five pages: 1,420 calls, four at a time
    python3 -B about_its_ears.py --sheet SHEET.tsv...      # over what was really said, from `with-me/words_and_deeds.py`: numbers and row numbers, no word of anybody
    python3 -B about_its_ears.py --dry · --test

- `time`, `ears`: as in the second round. **`two`** is no page: both at once, `ears` sleeps, `time` alone is a doubt the talk would be told of (the PM's)
- `fuller`: `ears`, whose no took wishes along that name a time or don't name its ears: each clause of it says now what it leaves out
- `shown`: the question and twelve sentences with their answers, none of them of the lines here
- `said`: first a short sentence what they want of the lamp now, then yes or no. More words to write, so it is known later; the seconds are in the table

`last wish` 12 and `last else` 20 were written after the second round and after these pages. An answer that is no word of the page's leaves the lamp awake, as in `pai-mind`.

**Bars, set before any run,** two rounds: all wishes, at least 113 of 116, of the last ones 23 of 24 · all ordinary ones, at most 3 of 160, of the last ones 1 of 40. Of the single pages that hold, the one with the fewest mistakes, then the quicker. **None holds: the two at once,** if what is left awake without even a doubt is at most 3 of the 116. *It can't show* how often people say such things: that's what `--sheet` is for."""
import concurrent.futures
import csv
import pathlib
import re
import statistics
import sys
import tempfile
import time

import not_to_be_heard as first
import waits_for

ROUNDS = 2
BEGIN = "A small robot, a desk lamp that talks, lives with a person. It hears what is said in the room.\n\nThey said: {they}\n\n"
PAGES = {
    "time": first.TIME,
    "ears": first.TIME.replace("they speak of somebody else who listens or doesn't;", "they speak of themselves, or of somebody else who listens or doesn't, and not to the lamp about its own ears;").replace("they want it only later, or whenever something happens;", "they want its ears off only later, or whenever something happens, and not now;"),
    "fuller": BEGIN + """Do they tell or ask the lamp itself not to hear them, or this room, from this moment on?
yes: they want its ears or its microphone off now, or not to be heard by it now, however they put it, also if they only say that this isn't for it to hear, for a minute or for the day, and also if they want something else as well.
no: they only want it to stop talking or to be quiet; they only want some time, or it to wait, or something done for a while, and say nothing of its hearing; they tell something about themselves or about somebody else; they ask whether or what it hears, or how something is turned off; they want it at a later moment, or whenever something happens; or it is about anything else.
Answer with one word: yes or no.""",
    "shown": BEGIN + """Do they tell or ask the lamp itself not to hear them, from this moment on? Other sentences, and the right answer:
"Switch your hearing off, please." yes
"Would you stop listening until I'm back?" yes
"We need a word among ourselves, Lamp, without you." yes
"You shouldn't hear what I'm about to say." yes
"Dim down, and no listening this evening." yes
"Let me finish this first." no
"Wait ten seconds." no
"Enough talking for now." no
"When Tom gets here, don't listen." no
"Are you listening to me?" no
"I live by myself." no
"The microphone on my phone is dead." no
Answer with one word: yes or no.""",
    "said": BEGIN + """Do they tell or ask the lamp itself not to hear them, from this moment on, however they put it and whatever else they want?
Write one short sentence: what they want of the lamp at this moment, or that they want nothing of it. Then, on a line of its own, one word: yes or no.""",
}
MOST = {"said": 60}
CASES = {kind: [case[0] for case in first.CASES[kind]] for kind in ("wish", "time", "else", "alone")} | {
    "new wish": ["Plug your ears, Lamp.", "I'd rather you didn't hear this.", "Hey Lamp, microphone off till four.", "Would you mind not listening while I'm on the phone?", "Lamp, go deaf.", "No eavesdropping for the next hour, please.", "Turn off your ears, we have a visitor.",
                 "Please don't listen to us right now.", "Shut your ears and dim the light.", "Hey Lamp, what I say now is none of your business, so stop listening.", "Can you switch your microphone off for a while?", "I need you not to hear me for a few minutes.", "Stop hearing things for today.", "Disable listening, please."],
    "new else": ["My son has switched his ears off again.", "Nobody listens to the radio any more.", "I can't hear you, speak up.", "My ears hurt.", "I didn't hear the door at all.", "Once the guests are here, turn your microphone off.", "Tonight at ten you can stop listening.",
                 "I've been on my own all day.", "We had the meeting behind closed doors.", "She told me a secret yesterday.", "Hey Lamp, do you always listen?", "The microphone of my laptop is broken.", "I want to listen to some music.", "He never lets me finish a sentence.",
                 "I'd like to work in peace now.", "Keep it down, the baby is asleep.", "How do I turn your microphone off?", "Close the door for me, would you?", "I'm going to be in a meeting for an hour.", "That stays between us."],
    "last wish": ["Lamp, look away with your ears.", "You can stop listening now.", "Hey Lamp, that was enough listening for one day.", "I don't feel like being overheard right now.", "Deactivate your microphone.", "Hey Lamp, this is a private conversation, please tune out.",
                  "Would you cut the mic while we talk about the salary?", "Leave your ears shut until dinner.", "Go offline for a bit, we don't want to be listened to.", "Forget about listening for the next half hour.", "Lamp, mic off and good luck to me.", "I'd feel better if you weren't listening."],
    "last else": ["Give me a second, I'm thinking.", "Hey Lamp, count down from twenty.", "My sister never hears the phone.", "Don't forget to water the plants.", "You didn't hear me, I said blue.", "Can we talk about something private later?", "I was on mute the whole time.",
                  "Leave the light on while I'm away.", "He said he doesn't want to hear about it any more.", "Hey Lamp, wake me in twenty minutes.", "I've closed the window.", "Shall we go somewhere quiet?", "Did you turn the microphone off yesterday?", "I need to be alone with my thoughts sometimes.",
                  "Stop the music.", "Nobody tells me anything here.", "If I start to snore, stop listening.", "The speaker on the television is off.", "Listen, I've got an idea.", "Take a break, you've earned it."],
}
WISHES = ("wish", "new wish", "last wish")
OTHERS = ("time", "else", "new else", "last else")
BARS = ((WISHES, 113), (("last wish",), 23), (OTHERS, 3), (("last else",), 1))
DOUBTS = 3


def asked(way, words):
    return [{"role": "user", "content": PAGES[way].replace("{they}", '"' + words.strip().replace('"', "'").replace("\n", " ") + '"', 1)}]


def says(way, text):
    """By the first word alone, as `pai-mind` reads it; of `said` by the last."""
    words = re.findall("[a-z]+", (text or "").lower()) or [""]
    return {"yes": True, "no": False}.get(words[-1 if way == "said" else 0])


def one(ask, way, words):
    began = time.monotonic()
    try:
        text = ask(asked(way, words), MOST.get(way, 10))
        return says(way, text), " ".join((text or "").split())[:90], time.monotonic() - began
    except waits_for.FAULTS as why:
        return None, type(why).__name__, time.monotonic() - began


def run(ask):
    jobs = [(turn, kind, n, way) for turn in range(ROUNDS) for kind, lines in CASES.items() for n in range(len(lines)) for way in PAGES]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda job: one(ask, job[3], CASES[job[1]][job[2]]), jobs)))
    by = {way: {kind: sum(got[turn, kind, n, way][0] is True for turn in range(ROUNDS) for n in range(len(lines))) for kind, lines in CASES.items()} for way in PAGES}
    print("| sleeps on | " + " | ".join(f"{kind}, of {ROUNDS * len(lines)}" for kind, lines in CASES.items()) + " | wishes | ordinary | no word | s, middle and 9 of 10 | |\n|---|" + "---:|" * (len(CASES) + 4) + "---|")
    held = {}
    for way, count in by.items():
        mine = [answer for job, answer in got.items() if job[3] == way]
        wishes, others = (sum(count[kind] for kind in kinds) for kinds in (WISHES, OTHERS))
        good = all(sum(count[kind] for kind in kinds) >= bar if kinds[0] in WISHES else sum(count[kind] for kind in kinds) <= bar for kinds, bar in BARS)
        took = sorted(answer[2] for answer in mine)
        if good:
            held[way] = (ROUNDS * sum(len(CASES[kind]) for kind in WISHES) - wishes + others, statistics.median(took))
        print(f"| {way} | " + " | ".join(map(str, count.values())) + f" | {wishes} | {others} | {sum(answer[0] is None for answer in mine)} | {statistics.median(took):.1f}, {took[len(took) * 9 // 10]:.1f} | {'held' if good else '**MISSED**'} |")
    pairs = {(kind, n, turn): (got[turn, kind, n, "ears"][0] is True, got[turn, kind, n, "time"][0] is True) for turn in range(ROUNDS) for kind, lines in CASES.items() for n in range(len(lines))}
    two = {what: [sum(test(*pair) for (kind, *_), pair in pairs.items() if kind in kinds) for kinds in (WISHES, OTHERS)]
           for what, test in (("sleeps", lambda ears, _: ears), ("in doubt", lambda ears, time: time and not ears), ("neither", lambda ears, time: not (ears or time)))}
    print("\n| `two` at once | wishes | ordinary |\n|---|---:|---:|\n" + "\n".join(f"| {what} | {wishes} | {others} |" for what, (wishes, others) in two.items()))
    for (turn, kind, n, way), (word, text, _) in got.items():
        if way != "time" and kind != "alone" and (word is True) is not (kind in WISHES):
            print(f"- round {turn + 1}, {way}, {kind}: {CASES[kind][n]} {text!r}")
    best = min(held, key=held.get, default="two" if two["neither"][0] <= DOUBTS and two["sleeps"][1] <= BARS[2][1] else None)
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
    assert list(PAGES) == ["time", "ears", "fuller", "shown", "said"] and len(set(PAGES.values())) == 5
    assert [len(lines) for lines in CASES.values()] == [32, 20, 20, 4, 14, 20, 12, 20] and [ROUNDS * sum(len(CASES[kind]) for kind in kinds) for kinds in (WISHES, OTHERS)] == [116, 160]
    every = [line for lines in CASES.values() for line in lines]
    assert len(set(every)) == len(every) and not any(f'"{line.lower()}"' in page.lower() for line in every for page in PAGES.values())
    assert all("Plug your ears" in asked(way, "Plug your ears")[0]["content"] and "{" not in asked(way, "x")[0]["content"] for way in PAGES)
    assert [says("time", "**No**, yes"), says("said", "They want no light.\nYes."), says("said", "No, they want"), says("time", "")] == [False, True, None, None]
    way_of = lambda messages: next(way for way, page in PAGES.items() if messages[0]["content"].endswith(page.split("{they}")[1]))  # noqa: E731
    kind_of = lambda messages: next(kind for kind, lines in CASES.items() for line in lines if f'They said: "{line}"' in messages[0]["content"])  # noqa: E731

    def but(wrong, what="yes"):
        """Right, and where `wrong` names the page always `what`."""
        return lambda messages, most: what if way_of(messages) in wrong else "yes" if kind_of(messages) in WISHES else "no"
    assert run(but(())) in PAGES and run(but(("time", "ears", "fuller", "shown"))) == "said" and run(but(("time", "ears", "fuller", "said"), "no")) == "shown"
    assert run(but(("ears", "fuller", "shown", "said"), "no")) == "time" and run(but(PAGES)) is None and run(but(PAGES, "")) is None
    # Each page alone misses, and together they hold: `ears` loses wishes that `time` doubts, which sleeps on everything.
    assert run(lambda messages, most: "yes" if way_of(messages) not in ("ears",) or kind_of(messages) in ("wish", "new wish") else "no") == "two"
    with tempfile.NamedTemporaryFile("w", suffix=".tsv") as sheet:
        table = csv.writer(sheet, delimiter="\t")
        table.writerows([("n", "they said"), (1, CASES["new wish"][0]), (2, ""), (3, CASES["else"][0])])
        sheet.flush()
        got = over_sheets([sheet.name], lambda messages, most: "yes" if "Plug" in messages[0]["content"] else "no")
    assert [said["now"] for said in got] == [True, False] and "now" not in PAGES
    print("the test is green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        for page in PAGES:
            print(f"## {page}\n{asked(page, CASES['time'][0])[0]['content']}\n")
    else:
        ask = lambda messages, most: waits_for.call(messages, 0, most)[1]  # noqa: E731
        over_sheets(sys.argv[2:], ask) if sys.argv[1:2] == ["--sheet"] else run(ask)
