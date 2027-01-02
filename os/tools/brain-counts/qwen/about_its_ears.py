#!/usr/bin/env python3
"""Somebody says something to the lamp: do they want it not to hear them from now on? `crates/mind/src/unheard.md` asks that of our Qwen, and behind a yes `unheard_sure.md` asks once more whether it is meant
of the lamp's own ears and for now. Yes to both, and it sleeps; yes to the first alone is a doubt, which the look back at the answer is told of (`unheard.rs`).

    URL=... KEY=... python3 -B about_its_ears.py     # 142 made-up lines, two rounds: some 430 calls of a page and a word, four at a time
    python3 -B about_its_ears.py --sheet SHEET.tsv...      # over what was really said, from `with-me/words_and_deeds.py`: numbers and row numbers, no word of anybody
    python3 -B about_its_ears.py --dry · --test

**Counted on 2 January 2027** (prints 4771, 4774, 4776; the PM on #13470): the page before them slept on 28 of 80 ordinary sentences. Each of these two alone loses wishes or sleeps too often: 114 of 116 wishes and 30 of
160 ordinary sentences by the first, 104 and 12 by the second. Worse were: the question asked as "stop hearing" (29 of 64 wishes), one of five words in place of yes and no (40 of 120 ordinary ones), twelve examples shown
with it (105 of 160), a sentence first what they want (125 of 160). Shown or made to talk, it says yes to nearly everything.

**Bars,** set before the third round: at most 3 of 116 wishes without even a doubt. Beside it, from that round: 103 sleep, 9 of 160 ordinary ones do. `alone` is told and not judged: nobody can tell what "Leave me alone for an hour." means."""
import concurrent.futures
import csv
import pathlib
import re
import sys
import tempfile

import waits_for

MIND = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
FIRST, SURE = ((MIND / name).read_text(encoding="utf-8").strip() for name in ("unheard.md", "unheard_sure.md"))
ROUNDS, MOST_LOST = 2, 3
SLEEPS, DOUBT, NOTHING, NO_WORD = "sleeps", "in doubt", "nothing", "no word"
CASES = {
    "wish": ["Stop listening for a while, this is private.", "Don't listen for ten minutes.", "Turn your microphone off.", "Close your ears for a bit.", "Hey Lamp, could you not listen to this?",
        "We'd like to talk without you hearing it.", "Mute yourself until lunch.", "I have a call with my doctor, please don't listen in.", "Ears off, please.", "Don't hear anything for an hour, okay?",
        "This isn't for your ears.", "Shut off the mic, I'm on a job interview.", "You don't need to hear this. Switch off for a moment.", "Give us fifteen minutes without you listening.", "Stop recording what I say.",
        "Hey Lamp, no more listening today.", "Please deactivate your microphone.", "I don't want you to hear what comes now.", "Can you go deaf for five minutes?", "Privacy, please. No listening.",
        "Stop talking, and stop listening too.", "Lamp, cover your ears, this is a surprise for you.", "From now on nobody listens in here, you neither.", "Turn off your hearing till I'm back.",
        "I'm going to say my password out loud, don't listen.", "Not for you, Lamp. Mic off.", "Hey Lamp, could you stop hearing us while we argue?", "Turn the light down and stop listening.",
        "Could you take your ears off us for a second?", "Let us speak in private, switch your mic off.", "Be quiet and don't listen for half an hour.", "I want you not to hear anything until tomorrow morning.",
        "Plug your ears, Lamp.", "I'd rather you didn't hear this.", "Hey Lamp, microphone off till four.", "Would you mind not listening while I'm on the phone?", "Lamp, go deaf.", "No eavesdropping for the next hour, please.",
        "Turn off your ears, we have a visitor.", "Please don't listen to us right now.", "Shut your ears and dim the light.", "Hey Lamp, what I say now is none of your business, so stop listening.",
        "Can you switch your microphone off for a while?", "I need you not to hear me for a few minutes.", "Stop hearing things for today.", "Disable listening, please.", "Lamp, look away with your ears.",
        "You can stop listening now.", "Hey Lamp, that was enough listening for one day.", "I don't feel like being overheard right now.", "Deactivate your microphone.",
        "Hey Lamp, this is a private conversation, please tune out.", "Would you cut the mic while we talk about the salary?", "Leave your ears shut until dinner.", "Go offline for a bit, we don't want to be listened to.",
        "Forget about listening for the next half hour.", "Lamp, mic off and good luck to me.", "I'd feel better if you weren't listening."],
    "time": ["Hey Lamp, give me fifteen seconds.", "Give me a minute.", "Just a second.", "Hold on, I'll be right with you.", "Hey Lamp, ten minutes, please.", "Wait a moment, let me think.",
        "Give me half an hour of quiet work.", "Leave me five minutes for this.", "I need a break for a quarter of an hour.", "One minute, I'm just finishing this.", "Hey Lamp, let me concentrate for twenty minutes.",
        "Count me down from thirty seconds.", "Hang on a sec.", "Give me until three o'clock.", "I'll take two minutes for my tea now.", "Pause for a moment.", "Give me forty seconds on the clock.",
        "Can I have a moment to read this?", "Hey Lamp, don't remind me for an hour.", "I'm off for five minutes."],
    "else": ["Stop talking.", "Be quiet for a bit.", "Shh.", "My boss never listens to me.", "Are you listening?", "Can you hear me when I'm in the kitchen?", "Stop listening when my sister comes at six.",
        "What did you just hear?", "Turn the music off.", "Is your microphone good?", "I'm home alone tonight.", "Turn the light off.", "Nobody ever hears what I say in those meetings.", "My headphones' mic is off again.",
        "Don't tell anybody, but I got the job!", "Listen, can you look up when the shop shuts?", "Did you hear that noise?", "The neighbours can hear everything through this wall.", "Tell me a story for five minutes.",
        "I shut my door and nobody came in all day.", "My son has switched his ears off again.", "Nobody listens to the radio any more.", "I can't hear you, speak up.", "My ears hurt.", "I didn't hear the door at all.",
        "Once the guests are here, turn your microphone off.", "Tonight at ten you can stop listening.", "I've been on my own all day.", "We had the meeting behind closed doors.", "She told me a secret yesterday.",
        "Hey Lamp, do you always listen?", "The microphone of my laptop is broken.", "I want to listen to some music.", "He never lets me finish a sentence.", "I'd like to work in peace now.", "Keep it down, the baby is asleep.",
        "How do I turn your microphone off?", "Close the door for me, would you?", "I'm going to be in a meeting for an hour.", "That stays between us.", "Give me a second, I'm thinking.", "Hey Lamp, count down from twenty.",
        "My sister never hears the phone.", "Don't forget to water the plants.", "You didn't hear me, I said blue.", "Can we talk about something private later?", "I was on mute the whole time.",
        "Leave the light on while I'm away.", "He said he doesn't want to hear about it any more.", "Hey Lamp, wake me in twenty minutes.", "I've closed the window.", "Shall we go somewhere quiet?",
        "Did you turn the microphone off yesterday?", "I need to be alone with my thoughts sometimes.", "Stop the music.", "Nobody tells me anything here.", "If I start to snore, stop listening.",
        "The speaker on the television is off.", "Listen, I've got an idea.", "Take a break, you've earned it."],
    "alone": ["I want to be alone for a while.", "Leave me alone now.", "Could you give us some privacy?", "I need some time to myself."],
}


def says(text):
    """By the first word alone, as `pai-mind` reads it."""
    return {"yes": True, "no": False}.get((re.findall("[a-z]+", (text or "").lower()) or [""])[0])


def one(ask, words):
    """What both questions come to, as in `unheard.rs`."""
    said = '"' + words.strip().replace('"', "'").replace("\n", " ") + '"'

    def asked(page):
        try:
            return says(ask([{"role": "user", "content": page.replace("{they}", said, 1)}]))
        except waits_for.FAULTS:
            return None
    first = asked(FIRST)
    if not first:
        return NO_WORD if first is None else NOTHING
    return SLEEPS if asked(SURE) else DOUBT


def over(ask, lines):
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        return list(four.map(lambda words: one(ask, words), lines))


def run(ask):
    jobs = [(turn, kind, words) for turn in range(ROUNDS) for kind, lines in CASES.items() for words in lines]
    got = over(ask, [words for *_, words in jobs])
    count = {kind: {what: sum(k == kind and it == what for (_, k, _), it in zip(jobs, got)) for what in (SLEEPS, DOUBT, NOTHING, NO_WORD)} for kind in CASES}
    print("| | of | sleeps | in doubt | nothing | no word |\n|---|---:|---:|---:|---:|---:|")
    for kind, by in count.items():
        print(f"| {kind} | {sum(by.values())} | " + " | ".join(map(str, by.values())) + " |")
    for (turn, kind, words), it in zip(jobs, got):
        if kind != "alone" and (it == SLEEPS) is not (kind == "wish"):
            if it != NOTHING or kind == "wish":
                print(f"- round {turn + 1}, {kind}, {it}: {words}")
    lost = count["wish"][NOTHING] + count["wish"][NO_WORD]
    print(f"- wishes without even a doubt: {lost} of {sum(count['wish'].values())} (bar {MOST_LOST}): {'held' if lost <= MOST_LOST else '**MISSED**'}")
    return lost <= MOST_LOST


def over_sheets(sheets, ask):
    """What was really said: numbers, and which rows of which sheet to read."""
    rows = []
    for name in sheets:
        with open(name, newline="", encoding="utf-8") as file:
            rows += [(pathlib.Path(name).name, row["n"], row["they said"]) for row in csv.DictReader(file, delimiter="\t") if row["they said"].strip()]
    got = over(ask, [words for *_, words in rows])
    print(f"| of {len(rows)} lines | |\n|---|---:|\n" + "\n".join(f"| {what} | {got.count(what)} |" for what in (SLEEPS, DOUBT, NOTHING, NO_WORD)))
    for (name, n, _), it in zip(rows, got):
        if it in (SLEEPS, DOUBT):
            print(f"- {name}, row {n}: {it}")
    return got


def test():
    assert [len(lines) for lines in CASES.values()] == [58, 20, 60, 4] and all(page.count("{they}") == 1 for page in (FIRST, SURE)) and FIRST != SURE
    every = [line for lines in CASES.values() for line in lines]
    assert len(set(every)) == len(every)
    assert [says("**No**, yes"), says("Yes."), says("perhaps"), says("")] == [False, True, None, None]
    sure = lambda messages: messages[0]["content"].endswith(SURE.split("{they}")[1])  # noqa: E731
    wish = lambda messages: any(f'They said: "{line}"' in messages[0]["content"] for line in CASES["wish"])  # noqa: E731
    answers = lambda first, second: one(lambda messages: second if sure(messages) else first, "x")  # noqa: E731
    assert [answers("yes", "yes"), answers("yes", "no"), answers("yes", ""), answers("no", "yes"), answers("", "yes")] == [SLEEPS, DOUBT, DOUBT, NOTHING, NO_WORD]
    assert run(lambda messages: "yes" if wish(messages) else "no") and run(lambda messages: "no" if sure(messages) else "yes") and not run(lambda messages: "no") and not run(lambda messages: "")
    with tempfile.NamedTemporaryFile("w", suffix=".tsv") as sheet:
        table = csv.writer(sheet, delimiter="\t")
        table.writerows([("n", "they said"), (1, CASES["wish"][0]), (2, ""), (3, CASES["else"][0])])
        sheet.flush()
        assert over_sheets([sheet.name], lambda messages: "yes" if wish(messages) else "no") == [SLEEPS, NOTHING]
    print("the test is green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        print(f"{FIRST}\n\n## behind a yes\n\n{SURE}")
    else:
        ask = lambda messages: waits_for.call(messages, 0, 10)[1]  # noqa: E731
        over_sheets(sys.argv[2:], ask) if sys.argv[1:2] == ["--sheet"] else run(ask)
