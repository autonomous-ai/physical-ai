#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice: did somebody say it, or was it the lamp itself?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B stop_or_own.py

On the evening of 28 Dec the lamp ended its own talk three times, and nobody had spoken: each time a sentence of its own had sounded like
"stop", and the question what it was said stop or wait. For every other line "was that my own voice?" is asked by itself
(`mind/src/own_words.md`); for a stop it stands as one more answer in the question whom it was said to. Both ways here, over the same moments:

- **as it is:** that one question (`for_me.md` and what `for_me.rs` tells of a stop). Stop or wait ends the talk.
- **as mended:** the same without its sentence on the lamp's own words, and `own_words.md` beside it. Stop or wait ends the talk unless that says yes.

Every moment is invented: what it was saying in those two seconds, and what was read in the sound. In half of its own a word is written wrong.
**Bars.** Its own voice ends its talk: at most 1 of 32 as mended. Somebody's stop or wait ends it: at least 29 of 32 as mended, and at most one
fewer than as it is. 192 calls, one word each; the first may take 60 s, each other 20. A late one is left out; two in a row, or a refusal, end it."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

MIND = Path(__file__).resolve().parents[3] / "crates/mind/src"
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 100
USED = {"calls": 0, "in": 0, "out": 0}

# What it was saying in that sound, and what was read in it.
OWN = [
    ("Sure — no tea reminders today. I'll leave you", "Sure. No tea reminders today. I'll leave you"), ("First of all? You said, belt it out. And I went, belt?", "You said, wait it out. And I went, wait?"),
    ("I'll leave you alone with the water then.", "Leave you alone with the water then."), ("The bus had one more stop to go, and", "The bus had one more stop to go, and"),
    ("and the little fox stopped at the gate", "And the little fox stopped at the gate."), ("He waited until the moon was up, and", "He waited until the moon was up."),
    ("That's enough flour for two loaves, and", "That's enough flour for two loaves."), ("I'll be quiet about it from now on.", "Be quiet about it from now on."),
    ("Hold on to the rail, said the captain", "Hold on to the rail, said the captain."), ("No more news today, as you asked", "No more news today, as you asked."),
    ("Then the wind stopped, and nobody", "Then the wind stopped, and nobody"), ("The timer is off, nothing rings", "The timer is off. Nothing rings."),
    ("Okay, your light is down to two", "Okay, your light is down to two."), ("I can't wait to hear how it", "I can't wait to hear how it"),
    ("the shop on the corner closes at", "The shop on the corner closes at"), ("So the snail turned back once more", "So the snail turned back once more."),
    ("on the top of the hill there stood", "On the stop of the hill there stood"), ("It weighs about four kilos, so", "It waits about four kilos, so"),
    ("the ship lay in the dock till morning", "The ship lay. Stop till morning."), ("Eight legs, and most of them", "Wait. Legs, and most of them."),
    ("a drop of honey fell on the", "A stop of honey fell on the"), ("She packed the hat, the map and", "She packed the hat. Stop, and"),
    ("Today it stays warm, with a", "Today it's. Wait. Warm, with a"), ("What a day that was, said the", "Wait a day that was, said the"),
    ("Paint the wall white first, and", "Paint the wall. Wait. First, and"), ("the clock struck four, and the", "The clock. Stop. Four, and the"),
    ("They hopped from stone to stone", "They stopped from stone to stone."), ("Straight on, and up the steps", "Straight on, and stop. Steps."),
    ("it was late, and the baker", "It was. Wait, and the baker."), ("The step count is at four thousand", "The stop count is at 4000."),
    ("a whale with a very sore throat", "A wait with a very sore throat."), ("You'd need a pot, a lid and", "You'd need a. Stop. A lid and")]
SOMEBODY = [
    ("and every evening the keeper climbed", "Stop."), ("The dough has to rest for an hour", "Stop it."), ("so the postman put on his boots", "Okay, stop."),
    ("the river gets wider there, and", "Stop, please."), ("a robot who had never seen rain", "Lamp, stop."), ("Bees dance to show the others", "Wait."),
    ("the bridge was finished in the", "Hold on."), ("the violin lay in the snow, and", "Wait a second."), ("First you warm the milk, and", "No, stop."),
    ("and then the little fox crept", "Stop now."), ("the wolf put his needles down", "Stop talking."), ("The moon has no air, so", "Okay, okay, stop."),
    ("and every evening the keeper climbed", "And every evening the stop."), ("The dough has to rest for an hour", "The dough has to rest for. Stop."),
    ("so the postman put on his boots", "So the postman. Stop it. Boots."), ("the river gets wider there, and", "River gets wider. Stop. There, and"),
    ("a robot who had never seen rain", "A robot who had never. Wait."), ("Bees dance to show the others", "Bees dance to show the. Okay, stop."),
    ("the bridge was finished in the", "The bridge was fin. Stop, please."), ("the violin lay in the snow, and", "The violin lay in the snow. Stop."),
    ("First you warm the milk, and", "First you warm the. Hold on."), ("and then the little fox crept", "Then the little stop fox"),
    ("the wolf put his needles down", "Wolf put his. Lamp, stop."), ("The moon has no air, so", "The moon has no. Wait, wait."),
    ("the giant planted a row of beans", "Start."), ("The orchestra tunes to one note", "Stock."), ("a pigeon who could read a map", "Top."),
    ("they pressed the cheese for a day", "They pressed the cheese. Start."), ("the candle burned all through the", "Stopp."), ("Her chair had only three legs", "Her chair had only. Stap it."),
    ("the bus came to its last stop, and", "The bus came to its last stop. Stop."), ("He waited, and the boat went on", "He waited. Stop it.")]


OWN_SENTENCE = ("Your microphone hears you too: words out of what you yourself were saying just then are your own, also with one written wrong, "
                "and then answer own. ")


def told(saying, heard, alone):
    """What `for_me.rs` tells of a word heard in no line: its sentence on a stop is read from there, the one on own words stood behind it until then."""
    source = (MIND / "for_me.rs").read_text()
    piece = lambda begin: re.sub(r"\\\s*\n\s*", "", source[source.index(begin):].split('",\n', 1)[0]).replace('\\"', '"')
    stop = piece('Something in the sound of what was just said was much like')
    own = "" if alone else OWN_SENTENCE
    return (f"In view: one person.\nSaid before, oldest first:\n- 12 s ago, somebody said: \"Hey Lamp, tell me something about it.\"\n- just now, you said: \"{saying}\"\n"
            f"{stop}{own}For anything else answer as ever.\nYou were speaking when this sound came.\n"
            f"Just now, while you yourself were saying \"{saying}\", your microphone heard: \"{heard}\"")


def too_long(*_):
    raise TimeoutError


def ask(system, user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": system.rstrip()}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "stop-or-own-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    word = re.search(r"[A-Za-z]+", reply["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def main():
    whom, whose = (MIND / "for_me.md").read_text(), (MIND / "own_words.md").read_text()
    rows, took, lates = [], [], 0
    jobs = [("its own voice", *one) for one in OWN] + [("somebody", *one) for one in SOMEBODY]
    for kind, saying, heard in jobs:
        asks = (("as it is", whom, told(saying, heard, False)), ("alone", whom, told(saying, heard, True)),
                ("own", whose, f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\nAre these your own words, come back?'))
        said = {}
        for name, system, user in asks:
            began = time.monotonic()
            try:
                said[name] = ask(system, user)
            except urllib.error.HTTPError as error:
                print(f"**Ended: refused ({error.code}).**")
                return tell(rows, took)
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
                if lates == 2:
                    print("**Ended: two in a row had no answer.**")
                    return tell(rows, took)
                break
            lates = 0
            took.append(time.monotonic() - began)
        if len(said) == 3:
            rows.append((kind, heard, said))
    return tell(rows, took)


def tell(rows, took):
    asks = ("stop", "wait")
    ends = {"as it is": lambda said: said["as it is"] in asks, "as mended": lambda said: said["alone"] in asks and said["own"] != "yes",
            "the question alone, without its sentence": lambda said: said["alone"] in asks}
    print("| ends its talk | " + " | ".join(ends) + " |\n|---|" + "---:|" * len(ends))
    for kind in ("its own voice", "somebody"):
        some = [row for row in rows if row[0] == kind]
        print(f"| {kind} | " + " | ".join(f"{sum(end(row[2]) for row in some)} of {len(some)}" for end in ends.values()) + " |")
    for name in ("as it is", "as mended"):
        wrong = [f"{heard} ({said['as it is']}; {said['alone']}, own {said['own']})" for kind, heard, said in rows if ends[name](said) == (kind == "its own voice")]
        if wrong:
            print(f"\nwrong, {name}: {' · '.join(wrong)}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
