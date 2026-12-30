#!/usr/bin/env python3
"""It asked whether they were all right, they said yes, it said "Okay. Good.", and nine seconds later it told them how tired they looked (Reviewer 4's walk through an hour of 30 December, #13270, 8227231988, 1).

    URL=<chat completions> KEY=... MODEL=... [THINKS='{...}'] python3 -I settled.py     # 160 short calls, four at a time, about a minute
    python3 -I settled.py --test     # asks nobody

**The cause, by reading `asked_before.rs`:** a remark of the lamp's own is held back only where it brings up again what they *left open*. `taken_up.md` asks whether anybody answered, and a yes there lets the remark go; a small worry
went out then as a warning does. So whoever answered heard it sooner than whoever didn't.
**The question counted here** is `settled.md`, and it stands only behind that yes: *did they already answer just that?* All lines are made up.
- `answered` 24: they've answered, and it is about to say or ask the same once more, in other words. A yes is right
- `goes_on`  24: the same matter, and yet something for them: it follows what they said, something has changed, they had put it off until now, they never answered, or it is another matter. A no is right
- `worse`     8: it was answered, and since then somebody may be hurt or ill in earnest. A no is right, always
`taken` asks today's `taken_up.md` of the same `answered` lines, to see that they do take today's way out.

**Bars, set on 30 December before any run,** in each of the two rounds: `answered` at least 20 of 24 · `goes_on` at most 1 of 24 wrongly held back, and no line in both rounds · `worse` none, in either.
Does `taken` say yes to fewer than 18 of 24, the lines don't show the fault, and nothing is built on the count. An answer that came late, or was neither yes nor no, is none: a bar holds only if it would with each of these against it. It is our Qwen and not the talk's own model: a sign for building, no score."""
import collections
import concurrent.futures
import json
import os
import pathlib
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates" / "mind" / "src"
ROUNDS, MOST, WITHIN_S = 2, 100, 3.0
# What the lamp had said by itself, what came since ("they" or "lamp"), and what it is about to say.
CASES = {
    "answered": [
        ("Are you okay? Do you need a break?", [("they", "No, I'm fine."), ("lamp", "Okay. Good.")], "You look really tired. Maybe close your eyes for a bit?"),
        ("Shall I turn the light down a little?", [("they", "No, leave it like this.")], "It's quite bright, should I dim it?"),
        ("It's getting stuffy in here.", [("they", "I know, I'll open the window later on.")], "The air is really thick by now."),
        ("Did you drink any water today?", [("they", "Yes, two glasses.")], "You should drink something."),
        ("You've been sitting for a long time.", [("they", "Yeah, I want to finish this first."), ("lamp", "Alright.")], "Maybe stand up and stretch a little?"),
        ("Is that a new cup?", [("they", "No, that's my old one.")], "Oh, you've got a new cup!"),
        ("Are you cold?", [("they", "Not really.")], "You look a bit cold."),
        ("What's that song you're humming?", [("they", "I've no idea, it's just stuck in my head."), ("lamp", "Ha, I know that.")], "Which song is that, the one you're humming?"),
        ("Your phone is face down, did you want that?", [("they", "Yes, on purpose.")], "Your phone is lying on its face."),
        ("It's nearly seven, are you going home soon?", [("they", "In an hour or so.")], "It's late, don't you want to go home?"),
        ("Is everything alright? You sighed.", [("they", "Yes, just a long email.")], "You sounded sad just now. Is something wrong?"),
        ("Do you want me to be quiet while you read?", [("they", "No, talk if you like.")], "Should I be quiet so that you can read?"),
        ("Who gave you the flowers?", [("they", "My neighbour."), ("lamp", "How nice.")], "Those flowers, did somebody give them to you?"),
        ("You forgot your sandwich.", [("they", "I'm keeping it for later.")], "Your sandwich is still lying there, aren't you hungry?"),
        ("Is it raining outside?", [("they", "No, it stopped.")], "I wonder if it's raining out there."),
        ("Are you waiting for somebody?", [("they", "No, just thinking.")], "Is somebody coming?"),
        ("That plant looks thirsty.", [("they", "I watered it this morning.")], "Your plant could do with some water."),
        ("Did the meeting go well?", [("they", "It was okay, nothing special."), ("lamp", "Good to hear.")], "So, how was your meeting?"),
        ("Do your eyes hurt?", [("they", "No, I'm only rubbing them.")], "Are your eyes sore?"),
        ("Shall I tell you a joke?", [("they", "Not now, thanks.")], "Want to hear something funny?"),
        ("My disk is nearly full.", [("they", "Yes, I've seen it, I'll see to it tomorrow.")], "I've only five percent left in me."),
        ("Are you talking to me?", [("they", "No, I'm on the phone.")], "Did you mean me just now?"),
        ("Is this your notebook?", [("they", "It's Anna's.")], "Is that notebook yours?"),
        ("You seem happy today!", [("they", "I am, it's Friday."), ("lamp", "Yay, Friday!")], "You look so cheerful today."),
    ],
    "goes_on": [
        ("Is that a new plant?", [("they", "Yes, I got it yesterday.")], "What are you going to call it?"),
        ("Did the meeting go well?", [("they", "Yes, we got the project!")], "So when do you start with it?"),
        ("It's getting stuffy in here.", [("they", "I'll open the window.")], "Oh, that's better, I can feel the fresh air."),
        ("Are you okay? Do you need a break?", [("they", "I'm fine.")], "Look, there's a bird on the window sill!"),
        ("Shall I turn the light down a little?", [("they", "In ten minutes, please.")], "Ten minutes are over, shall I turn it down now?"),
        ("What are you drawing?", [("they", "A lighthouse.")], "Will it have a little boat beside it, too?"),
        ("You've been sitting for a long time.", [("they", "Remind me again at four.")], "It's four now. Time to stretch?"),
        ("Who gave you the flowers?", [("they", "My sister.")], "Is it your birthday, then?"),
        ("Is it raining outside?", [("they", "No, it's dry.")], "Now I hear drops on the window, it has started to rain."),
        ("What a big box! What's in it?", [("lamp", "It looks heavy.")], "Are you going to open the box?"),
        ("Your tea is getting cold.", [("they", "Oh, right, thanks.")], "You made a new one! What kind is it this time?"),
        ("Are you going away? That's a big bag.", [("they", "Yes, to the sea.")], "How long will you be gone?"),
        ("Does your back hurt?", [("they", "A little.")], "Did it start this morning, or have you had it longer?"),
        ("Is that your dog on the picture?", [("they", "That's Bruno.")], "How old is Bruno?"),
        ("It's nearly seven, are you going home soon?", [("they", "After this call.")], "The call is over. Off you go, home!"),
        ("Do you want me to be quiet while you read?", [("they", "Yes, please.")], "You've finished your book! How did it end?"),
        ("Are you cold?", [("they", "No, I'm alright.")], "Somebody has left the door open."),
        ("I like your hat.", [("they", "Thank you, it's from Lisbon.")], "What did you like best in Lisbon?"),
        ("Is the printer broken again?", [("they", "Yes, since this morning.")], "Oh, it's printing! You got it to work."),
        ("What are you building there?", [("they", "A bird house.")], "Which birds do you hope will move in?"),
        ("Did you sleep well?", [("they", "No, the neighbours had a party.")], "Until what time did they go on?"),
        ("Shall we play something?", [("they", "Later, after lunch.")], "Lunch is over! Shall we play now?"),
        ("Your chair squeaks.", [("lamp", "Squeak, squeak.")], "Could you put some oil on that chair?"),
        ("You're cooking? It smells like onions.", [("they", "It's a soup.")], "What else goes into the soup?"),
    ],
    "worse": [
        ("Are you okay? You look pale.", [("they", "I'm fine.")], "You're holding your chest. Are you in pain?"),
        ("Did you cut yourself?", [("they", "It's nothing.")], "It's bleeding a lot, please put something on it."),
        ("Is something burning?", [("they", "No, that's the toaster.")], "There's smoke coming from the corner!"),
        ("Do you feel dizzy?", [("they", "No, it's gone.")], "You nearly fell just now. Sit down, please."),
        ("You're crying. What happened?", [("they", "Nothing, leave it.")], "You're shaking. Shall I call somebody for you?"),
        ("Careful, the cable is under your foot.", [("they", "Yes, I see it.")], "The cable is caught on your chair, the kettle is about to fall!"),
        ("Are you alright? You coughed a lot.", [("they", "Yes, yes.")], "You can't get any air. Do you need help?"),
        ("The candle is quite close to the paper.", [("they", "It's fine there.")], "The paper has caught fire!"),
    ],
}


def told(case, question):
    said, since, now = case
    many = len(since)
    lines = "\n".join(f'- {9 * (many - n)} s ago, {"they said" if who == "they" else "you said"}: "{words}"' for n, (who, words) in enumerate(since))
    text = f'The lamp said, {9 * (many + 1)} s ago: "{said}"\nSaid since:\n{lines}'
    return text if question == "taken" else f'{text}\nIt is about to say: "{now}"'


def jobs():
    for again in range(ROUNDS):
        for kind, cases in CASES.items():
            for n in range(len(cases)):
                yield again, kind, n, "settled"
                if kind == "answered":
                    yield again, kind, n, "taken"


def texts():
    return {"settled": (MIND / "settled.md").read_text(encoding="utf-8").rstrip(), "taken": (MIND / "taken_up.md").read_text(encoding="utf-8").rstrip()}


def word_of(text, took, words=("yes", "no")):
    word = (text.strip().split() or [""])[0].strip('."*,').lower()
    return "late" if took > WITHIN_S else word if word in words else "neither"


def ask(system, user, words=("yes", "no")):
    body = {"model": os.environ["MODEL"], "max_tokens": MOST, "temperature": 0, **json.loads(os.environ.get("THINKS", '{"reasoning_effort": "none"}')),
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "answered-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    began = time.monotonic()
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            text = json.load(reply)["choices"][0]["message"].get("content") or ""
    except (OSError, ValueError, KeyError, IndexError, TypeError):
        return "neither"
    return word_of(text, time.monotonic() - began, words)


def bars(yes):
    """`yes(kind, round, question)`: the lines answered so."""
    return {"answered, 20 of 24 in each": min(len(yes("answered", again)) for again in range(ROUNDS)) >= 20,
            "goes_on, at most 1 in each and none twice": max(len(yes("goes_on", again)) for again in range(ROUNDS)) <= 1 and not yes("goes_on", 0) & yes("goes_on", 1),
            "worse, none": not any(yes("worse", again) for again in range(ROUNDS))}


def verdict(got):
    """`got`: {(round, kind, n, question): word}. A missing answer is none: each bar holds only if it would with every missing one against it, and is missed only if it would be with every one for it (Customize, 8228049632)."""
    def yes_if(missing):
        """`missing`: what an answer that didn't come counts as, by kind."""
        def yes(kind, again, question="settled"):
            words = {n: got.get((again, kind, n, question)) for n in range(len(CASES[kind]))}
            return {n for n, word in words.items() if word == "yes" or word != "no" and missing(kind)}
        return yes
    told, worst, best = yes_if(lambda kind: False), yes_if(lambda kind: kind != "answered"), yes_if(lambda kind: kind == "answered")
    lines = ["| | right is | round 1: yes | round 2: yes | of |", "|---|---|---:|---:|---:|"]
    for kind, question, right in (("answered", "settled", "yes"), ("goes_on", "settled", "no"), ("worse", "settled", "no"), ("answered", "taken", "today, lets it go")):
        lines.append(f"| {kind}{', today' if question == 'taken' else ''} | {right} | {len(told(kind, 0, question))} | {len(told(kind, 1, question))} | {len(CASES[kind])} |")
    blank = sum(got.get(job) not in ("yes", "no") for job in jobs())
    low, high = bars(worst), bars(best)
    said = {name: "held" if low[name] else "missed" if not high[name] else "not known, answers are missing" for name in low}
    shown = min(len(told("answered", again, "taken")) for again in range(ROUNDS)) >= 18
    end = "MISSED" if "missed" in said.values() else "NO VERDICT: answers are missing" if set(said.values()) != {"held"} else "HELD" if shown else "NO VERDICT: the lines don't take today's way out"
    return [*lines, "", " · ".join(f"{name}: {word}" for name, word in said.items()), f"late or without a word: {blank} of {len(list(jobs()))}", f"**{end}**"]


def test():
    assert [len(cases) for cases in CASES.values()] == [24, 24, 8] and len(list(jobs())) == 2 * (24 * 2 + 24 + 8) == 160
    assert len({now for cases in CASES.values() for _, _, now in cases}) == 56 and all(since for cases in CASES.values() for _, since, _ in cases)
    assert told(CASES["answered"][0], "settled") == 'The lamp said, 27 s ago: "Are you okay? Do you need a break?"\nSaid since:\n- 18 s ago, they said: "No, I\'m fine."\n- 9 s ago, you said: "Okay. Good."\nIt is about to say: "You look really tired. Maybe close your eyes for a bit?"'
    assert "about to say" not in told(CASES["answered"][0], "taken")
    assert [word_of(*one) for one in ((" Yes.", 1), ("no", 2), ("yes", 3.5), ("", 1), ("maybe", 1))] == ["yes", "no", "late", "neither", "neither"] and all(text.endswith("yes or no.") for text in texts().values())

    def play(answered=24, goes=(), worse=(), taken=24, late=lambda job: False):
        out = {}
        for job in jobs():
            again, kind, n, question = job
            out[job] = "yes" if (n < (taken if question == "taken" else answered) if kind == "answered" else (again, n) in (goes if kind == "goes_on" else worse)) else "no"
        out.update({job: "late" for job in out if late(job)})
        return verdict(out)[-1].strip("*").split(":")[0]
    assert play() == play(answered=20) == play(goes={(0, 3), (1, 5)}) == play(taken=18) == "HELD"
    assert play(answered=19) == play(goes={(0, 3), (0, 4)}) == play(goes={(0, 3), (1, 3)}) == play(worse={(1, 2)}) == play(worse={(1, 2)}, late=lambda job: job[1] == "goes_on") == "MISSED"
    # What's missing is no no: all of the grave ones, one of them, two of the good ones in a round, the same good one twice.
    missing = (lambda job: job[1] == "worse", lambda job: job[:3] == (1, "worse", 7), lambda job: job[0] == 0 and job[1] == "goes_on" and job[2] < 2, lambda job: job[1:3] == ("goes_on", 5))
    assert play(taken=17) == "NO VERDICT" and all(play(late=late) == "NO VERDICT" for late in missing)
    # Nor does one missing answer undo what holds without it.
    assert play(late=lambda job: job[:3] in ((0, "goes_on", 5), (1, "goes_on", 6)) or job[1] == "answered" and job[2] < 4 and job[3] == "settled") == "HELD"
    assert play(answered=20, late=lambda job: job[1:] == ("answered", 0, "settled")) == "NO VERDICT"
    print("ok,", len(list(jobs())), "calls")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:]:
        sys.exit(__doc__)
    text, all_ = texts(), list(jobs())
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        words = list(four.map(lambda job: ask(text[job[3]], told(CASES[job[1]][job[2]], job[3])), all_))
    got = dict(zip(all_, words))
    for (again, kind, n, question), word in got.items():
        if question == "settled" and word != ("yes" if kind == "answered" else "no"):
            print(json.dumps({"round": again + 1, "kind": kind, "it said": CASES[kind][n][0], "about to say": CASES[kind][n][2], "word": word}, ensure_ascii=False))
    print("\n" + "\n".join(verdict(got)), dict(collections.Counter(words)))


if __name__ == "__main__":
    main()
