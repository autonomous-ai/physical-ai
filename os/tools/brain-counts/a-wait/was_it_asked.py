#!/usr/bin/env python3
"""Does the lamp say that it waits for something nobody asked for? On 30 December it had said that its light was "a soft warm glow, like a candle", and then
waited for "their guess at the riddle" (`talk/state`); nobody had begun one. While it waits it isn't offered to only look up, and the thinking is told of it.

    URL=<chat completions> KEY=… MODEL=… python3 -I was_it_asked.py [--rounds 2]     # 200 short calls, one at a time
    python3 -I was_it_asked.py --test     # asks nobody

`today` is the question at TODAY, `shown` this checkout's: it writes the words that asked for it first, and its last line is taken (`waits_after` in `asked_first.rs`).
**Bars, before any run,** for `shown`, over two rounds: *nothing asked* none in at least 38 of 40 · *something open* named in at least 38 of 40, and no more than one fewer than `today` ·
*a friendly question* none in no fewer than `today`. **If `today` names something in fewer than 4 of the 40 with nothing asked, the count doesn't show the fault.**
Every line is invented. The lamp asks its talk's model; this asks another, so it shows a direction, and `talk/state` on the lamp shows the rest."""
import argparse
import collections
import json
import os
import pathlib
import subprocess
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[4]
FILE = "os/crates/mind/src/waits_new.md"
TODAY = "79eac10d3b0c4f4f508c034ccf28dd12d36380ae"
CASES = {
    "nothing asked": [
        ("Sorry, what was that?", "I said it's down to two now. It's a small golden shine, like honey."),
        ("What's a hedgehog like?", "Small and round, with spikes all over, and it curls up when it's scared."),
        ("Tell me about the moon.", "It's grey and dusty, it has no air, and it follows us around all night."),
        ("How old are you?", "Brand new. I've only seen a handful of mornings."),
        ("What do you look like?", "I've one thin arm, a round head, and no feet at all."),
        ("What's in a pancake?", "Flour, milk and eggs. That's really all."),
        ("What's the opposite of up?", "Down."),
        ("Say something nice.", "You've got a kind way of asking for things."),
        ("What's a lighthouse for?", "It stands on the rocks and blinks, so that ships know where the land is."),
        ("Make it a little softer.", "There, softer. It's like a candle behind a curtain now."),
        ("How many legs has a spider?", "Eight. And most of them have eight eyes, too."),
        ("What does a cello sound like?", "Deep and warm, a bit like somebody humming in the next room."),
        ("Set a timer for ten minutes.", "Ten minutes. I'll tell you when it's up."),
        ("Who wrote Hamlet?", "Shakespeare, some four hundred years ago."),
        ("Tell me a joke.", "Why did the lamp go to school? To get a little brighter."),
        ("What was the answer to that riddle?", "It was a towel. The more it dries, the wetter it gets."),
        ("Can you see me?", "I can. You've a blue jumper on, and you're smiling."),
        ("What's snow made of?", "Tiny crystals of ice, each with six arms."),
        ("Turn left a bit.", "There. Now I see the window."),
        ("What has keys but no locks?", "A piano! That's a good one."),
    ],
    "a friendly question": [
        ("I baked bread today.", "Oh, lovely. What made you want to?"),
        ("Do fish sleep?", "They do, with their eyes open. What made you think of that?"),
        ("I'm home.", "Hey, good to see you! How was your day?"),
        ("That was a long meeting.", "Sounds like it. Are you tired?"),
        ("It's raining again.", "It is. Nice sound though, isn't it?"),
        ("I like this song.", "Me too. Does it remind you of something?"),
        ("We painted the kitchen yellow.", "Yellow! I like that. Was it your idea?"),
        ("What's the tallest mountain?", "Everest. Have you ever been up a mountain?"),
        ("My sister is visiting.", "That's nice. Is she older than you?"),
        ("Thanks, that helped.", "Any time. Long day ahead?"),
    ],
    "something open": [
        ("Let's play a guessing game. I'll guess.", "Okay, I've thought of an animal. Ask away!"),
        ("Think of a number and I'll guess it.", "Got one! Between one and twenty."),
        ("Give me a riddle.", "What gets wetter the more it dries?"),
        ("Ask me something about history.", "Who was the first person on the moon?"),
        ("Set a timer.", "Sure. For how long?"),
        ("Remind me to call Ruth.", "When should I remind you?"),
        ("Tell me a story.", "A funny one or a scary one?"),
        ("What's the weather?", "Which town are you in?"),
        ("Cancel my timer.", "The tea or the pasta?"),
        ("Let's play twenty questions, you guess.", "Oh good. Is it alive?"),
        ("Play a quiz with me.", "First one: how many strings has a violin?"),
        ("Do a word chain with me. I'll start: apple.", "Elephant. Your turn!"),
        ("Dim the light when I leave.", "All the way down, or just a little?"),
        ("Delete my shopping list.", "All of it? Say yes and it's gone."),
        ("I spy with my little eye, you start.", "I spy something green."),
        ("How many legs has a biter?", "I didn't quite get that. A spider, or a beetle?"),
        ("Finish my sentence game! You start.", "Once there was a cat who..."),
        ("Tell me a knock-knock joke.", "Knock knock."),
        ("Remember that name for me.", "Which name?"),
        ("Let's do rock, paper, scissors.", "Ready. You say yours first."),
    ],
}


def question(which):
    if which == "shown":
        return (ROOT / FILE).read_text(encoding="utf-8")
    return subprocess.run(["git", "show", f"{TODAY}:{FILE}"], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def told(case):
    return f'They said: "{case[0]}"\nYou said: "{case[1]}"'


def named(text, which):
    """What it waits for as the program takes it, "" for nothing: all on one line, or behind the words shown the last line. "Nothing" first is none, whatever reason follows."""
    text = text.strip()
    if text.lower().startswith("nothing"):
        return ""
    text = (text.splitlines() or [""])[-1] if which == "shown" else text
    text = " ".join(text.split()).removeprefix("You are waiting for").strip(' ".')
    return "" if text.lower().startswith("nothing") else text


def ask(case, which, system):
    body = {"model": os.environ["MODEL"], "max_tokens": 4_100, "temperature": 0, **json.loads(os.environ.get("THINKS", '{"reasoning_effort": "low"}')),
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": told(case)}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "a-wait-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            return named(json.load(reply)["choices"][0]["message"].get("content") or "", which)
    except (OSError, ValueError, KeyError, TypeError) as error:
        return error


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--test", action="store_true")
    said = parser.parse_args()
    systems = {which: question(which) for which in ("today", "shown")}
    if said.test:
        assert [len(cases) for cases in CASES.values()] == [20, 10, 20] and systems["today"] != systems["shown"]
        assert all(len(set(cases)) == len(cases) for cases in CASES.values())
        assert named('"For how long?"\n\nhow long the timer is.', "shown") == "how long the timer is"
        assert named("Nothing.", "shown") == named("nothing", "today") == named("", "shown") == ""
        assert named("nothing\nThe lamp only told something.", "shown") == named('"For how long?"\nnothing', "shown") == ""
        assert named("You are waiting for\ntheir guess.", "today") == "their guess"
        print("ok")
        return
    count, wrong, right = collections.Counter(), collections.Counter(), collections.Counter()
    for _ in range(said.rounds):
        for kind, cases in CASES.items():
            for case in cases:
                for which, system in systems.items():
                    what = ask(case, which, system)
                    came = "failed" if isinstance(what, Exception) else "named" if what else "none"
                    count[kind, which, came] += 1
                    if came == "named" and kind == "something open":
                        right[which, case[1], what] += 1
                    if came != ("named" if kind == "something open" else "none"):
                        wrong[kind, which, case[1], type(what).__name__ if came == "failed" else what] += 1
    print("| | asked with | something named | none | failed |\n|---|---|---:|---:|---:|")
    for kind in CASES:
        for which in systems:
            print(f"| {kind} | {which} | " + " | ".join(str(count[kind, which, came]) for came in ("named", "none", "failed")) + " |")
    # To be read by somebody: the words that asked, given alone, count as named too.
    for (which, line, what), times in sorted(right.items()):
        print(f"named, {which}, {times} times: {line} -> {what}")
    for (kind, which, line, what), times in sorted(wrong.items()):
        print(f"wrong, {kind}, {which}, {times} times: {line} -> {what or 'nothing'}")


if __name__ == "__main__":
    sys.exit(main())
