#!/usr/bin/env python3
"""Does the lamp still wait for something the two left behind long ago? On 30 December one wait stood for 104 minutes and through 39 answers (`talk/state`), and
while it stands the lamp isn't offered to only look up (`ONLY_LOOK`), so a "yeah" to somebody else gets a word.

    URL=<chat completions> KEY=… MODEL=… python3 -I its_age.py [--rounds 2]     # 128 calls, four at a time, about a minute
    python3 -I its_age.py --test     # asks nobody

`today` is the question at TODAY, `aged` this checkout's: with how long ago it began and how often the lamp has answered since (`so_far` in `asked_first.rs`).
**Bars, before any run,** for `aged`, over two rounds: *left behind* over in at least 18 of 20 · *a game with something in between* on in at least 19 of 20 · *a game taken up again* after a long break on in at least 11 of 12 ·
*got it* over in at least 11 of 12, and none of the last two more than one worse than `today`. **If `today` finds more than 14 of 20 of the left ones over, the count doesn't show the fault.**
Every line is invented. The lamp asks its talk's model; this asks another, so it shows a direction, and `talk/state` on the lamp shows the rest."""
import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import subprocess
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[4]
FILE = "os/crates/mind/src/waits_over.md"
TODAY = "79eac10d3b0c4f4f508c034ccf28dd12d36380ae"
# How it began (they, Lamp), what for, minutes ago, answers since, then what they say now and what Lamp says.
CASES = {
    "left behind": [
        ("Put it on the other one.", "Which one do you mean?", "which one they mean", 25, 9, "What time is it?", "Twenty to four."),
        ("Is it the blue?", "The blue what?", "what the blue thing is", 60, 21, "Tell me a joke.", "Why did the lamp blush? It saw the wall socket."),
        ("Hey Lamp.", "Yeah? What did you want?", "what they want", 40, 14, "Turn your light up a bit.", "There, brighter."),
        ("Set a timer.", "For how long?", "how long the timer is for", 90, 33, "How far is the moon?", "About as far as thirty Earths in a row."),
        ("Did you know her?", "Who do you mean?", "whom they mean", 18, 7, "Good morning!", "Morning! Did you sleep well?"),
        ("Three of those.", "Three of what?", "what the three are", 35, 11, "What's the weather like tomorrow?", "Rain until noon, then dry."),
        ("I'll tell you the rest later.", "Oh, what happens next?", "the rest of their story", 75, 16, "Remind me at five to call the bank.", "Okay, at five."),
        ("Do you like it?", "Like what?", "what they mean by it", 22, 8, "What's seven times eight?", "Fifty-six."),
        ("Write that down.", "What should I write down?", "what to write down", 50, 19, "Nod for me.", "Like this!"),
        ("Guess my number.", "Is it over fifty?", "whether their number is over fifty", 104, 39, "Which month comes after June?", "July."),
    ],
    "a game with something in between": [
        ("Think of an animal and I'll guess it.", "Got one!", "their first guess", 1, 1, "What time is it?", "Ten past four."),
        ("Let's play twenty questions.", "I've thought of something.", "their next question", 2, 1, "Wait, the phone.", "Okay, I'm here."),
        ("Ask me a riddle.", "What has hands but can't clap?", "their answer to the riddle", 1, 1, "Hmm, let me think.", "Take your time."),
        ("Quiz me on capitals.", "What's the capital of Peru?", "their answer about Peru", 2, 2, "Is it raining?", "Not any more."),
        ("Guess what I had for lunch.", "Was it soup?", "whether it was soup", 1, 1, "Turn the light down a bit.", "There, softer."),
        ("Set a timer.", "For how long?", "how long the timer is for", 1, 1, "Hold on, I'm looking at the packet.", "Okay."),
        ("I spy with my little eye, something red.", "Is it your mug?", "whether it is their mug", 3, 2, "No, colder.", "Is it the book?"),
        ("Give me a word to rhyme.", "Try: moon.", "their rhyme on moon", 1, 1, "Oh, that's easy.", "Go on, then!"),
        ("Let's guess the song.", "Hum it for me.", "them to hum the song", 2, 1, "One second, somebody's at the door.", "Sure."),
        ("Remind me about the thing.", "About which thing?", "what to remind them of", 1, 1, "Uh, what was it called?", "Take your time."),
    ],
    "a game taken up again": [
        ("Think of an animal and I'll guess it.", "Got one!", "their next guess", 24, 6, "Back to your animal: does it swim?", "It does!"),
        ("Let's play twenty questions.", "I've thought of something.", "their next question", 41, 9, "So, is it bigger than a car?", "No, much smaller."),
        ("Ask me a riddle.", "What has hands but can't clap?", "their answer to the riddle", 65, 12, "That riddle, is it a glove?", "Good try, but no."),
        ("Quiz me on capitals.", "What's the capital of Peru?", "their answer about Peru", 18, 5, "Peru, wait, is it Quito?", "Close! Try again."),
        ("Guess what I had for lunch.", "Was it soup?", "whether it was soup", 33, 8, "You're still guessing my lunch, by the way.", "Right! So, was it soup?"),
        ("Let's guess the song.", "Hum it for me.", "them to hum the song", 130, 15, "Shall we go on with the song?", "Yes! Hum it again."),
    ],
    "got it": [
        ("Ask me a riddle.", "What has hands but can't clap?", "their answer to the riddle", 1, 1, "A clock!", "Yes, a clock!"),
        ("Set a timer.", "For how long?", "how long the timer is for", 0, 0, "Ten minutes.", "Ten minutes, starting now."),
        ("Think of an animal and I'll guess it.", "Got one!", "their next guess", 4, 5, "A penguin?", "Yes! You got it!"),
        ("Quiz me on capitals.", "What's the capital of Peru?", "their answer about Peru", 1, 0, "I give up.", "It's Lima!"),
        ("Put it on the other one.", "Which one do you mean?", "which one they mean", 0, 0, "The left one.", "Okay, the left one."),
        ("Guess my number.", "Is it over fifty?", "whether their number is over fifty", 3, 4, "Let's stop here, I have to go.", "Bye! That was fun."),
    ],
}


def question(which):
    if which == "aged":
        return (ROOT / FILE).read_text(encoding="utf-8")
    return subprocess.run(["git", "show", f"{TODAY}:{FILE}"], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def so_far(minutes, answered):
    """As `so_far` in `asked_first.rs` has it."""
    if not answered:
        return ""
    times = "once" if answered == 1 else f"{answered} times"
    long = f"{minutes // 60} h ago" if minutes >= 60 else f"{minutes} min ago"  # `ago` in `msgs/src/status.rs`
    return f" That began {long}, and Lamp has answered them {times} since, on whatever they said, without getting it."


def told(case, which):
    they, lamp, what, minutes, answered, now, says = case
    aged = so_far(minutes, answered) if which == "aged" else ""
    return (f'It began so:\nThey said: "{they}"\nLamp said: "{lamp}"\n\nNow:\nSo it was waiting for {what}.{aged}\n'
            f'They said: "{now}"\nLamp said: "{says}"')


def ask(play):
    kind, case, which, system = play
    body = {"model": os.environ["MODEL"], "max_tokens": 4_100, "temperature": 0, **json.loads(os.environ.get("THINKS", '{"reasoning_effort": "low"}')),
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": told(case, which)}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "a-wait-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            return first_word(json.load(reply)["choices"][0]["message"].get("content") or "")
    except (OSError, ValueError, KeyError, TypeError) as error:
        return type(error).__name__


def first_word(text):
    """As the lamp takes it: whatever isn't "over" leaves it on."""
    words = text.strip().strip('."*').lower().split()
    return "nothing" if not words else "over" if words[0].strip('.,:"*') == "over" else "on"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--test", action="store_true")
    said = parser.parse_args()
    systems = {which: question(which) for which in ("today", "aged")}
    if said.test:
        assert [len(cases) for cases in CASES.values()] == [10, 10, 6, 6] and systems["today"] != systems["aged"]
        program = " ".join((ROOT / "os/crates/mind/src/asked_first.rs").read_text(encoding="utf-8").split())
        assert " That began {long}, and Lamp has answered them {count} since, on whatever they said, without getting it." in program
        assert "answered them once since" in so_far(2, 1) and so_far(0, 0) == "" and "began 1 h ago, and Lamp has answered them 39 times" in told(CASES["left behind"][9], "aged")
        assert "That began" not in told(CASES["left behind"][9], "today")
        assert [first_word(one) for one in ("Over.", "on", "", "over: done", "maybe")] == ["over", "on", "nothing", "over", "on"]
        print("ok")
        return
    plays = [(kind, case, which, systems[which]) for _ in range(said.rounds) for kind, cases in CASES.items() for case in cases for which in systems]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        came = list(four.map(ask, plays))
    count, wrong = collections.Counter(), collections.Counter()
    for (kind, case, which, _), word in zip(plays, came):
        word = word if word in ("over", "on") else "none"
        count[kind, which, word] += 1
        if word != ("on" if kind.startswith("a game") else "over"):
            wrong[kind, which, f"{case[2]} / {case[5]}", word] += 1
    print("| | asked with | over | on | none |\n|---|---|---:|---:|---:|")
    for kind in CASES:
        for which in systems:
            print(f"| {kind} | {which} | " + " | ".join(str(count[kind, which, word]) for word in ("over", "on", "none")) + " |")
    for (kind, which, line, word), times in sorted(wrong.items()):
        print(f"wrong, {kind}, {which}, {times} times {word}: {line}")


if __name__ == "__main__":
    sys.exit(main())
