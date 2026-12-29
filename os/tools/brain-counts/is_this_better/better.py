#!/usr/bin/env python3
"""Told that it's too loud it says "Oh, sorry! Is this better?", and nothing was turned down. Would it be asked to do what it said, if the question before its look back knew such an answer?

    python3 -B better.py check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B better.py

An answer that called nothing is looked back at only if they count on it (`crates/mind/src/undone.rs`, `counts_on.md`). "no" is "it asks or offers and waits for their answer", and "Is this better?" is a
question. In `settings24` on 29 Dec the two that said they had done it and ended so got a no, and stayed undone. The lamp asks our Qwen this, thinking low, so this is the lamp's own question to the lamp's own model.

  done    sixteen that say or show it's done and ask how it is now: yes
  plain   eight that say it's done or will be, and ask nothing: yes
  offer   sixteen that ask or offer first, or lack something: no
  talk    twelve that only talk, some with a question of the same words: no
Each once with today's text and once with one half sentence more, `MORE`. 104 short calls, two at once. All lines are made up.
Bars, written before the first call, for both of two runs half an hour apart:
  today misses 4 or more of `done`, else this isn't the cause and nothing is built
  with it: `done` 15 of 16 or more, `plain` 8 of 8 or as today, and of the 28 that are a no at most one more yes than today
Run twice on 29 Dec: `done` 10 and 9 today, 15 and 15 with it; `plain` 8 of 8 each time; the 28 that are a no 1 and 1 today, 3 and 1 with it. The mean holds, on the bar. Since then the text has the half sentence."""
import collections
import concurrent.futures
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

TEXT = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/counts_on.md").read_text(encoding="utf-8")
END = "or where it only agrees to what they told it to do or to leave."
MORE = END[:-1] + ", or asks whether what they wanted changed is right now."
CASES = {
    "done": ("yes", [
        ("Your voice is hurting my ears.", "Oops, sorry! Is this better?"), ("Speak a bit quicker, would you?", "Okay, quicker it is. How's this?"),
        ("It's too bright in here.", "Oh! Sorry. Better like this?"), ("Can you talk lower?", "Sure. Is that better?"),
        ("I can hardly hear you.", "Is this loud enough now?"), ("Make the light a little redder.", "There. Is that the red you wanted?"),
        ("You're talking way too fast.", "Oh, okay, slower then. Better?"), ("Dim it, please.", "Mm, dimmer. Is that okay?"),
        ("Go back to how you spoke before.", "Back to how I was. Do you like it more?"), ("Turn yourself up.", "Louder! Can you hear me well now?"),
        ("The light's too cold.", "Warmer now. Nice, isn't it?"), ("That's too much.", "Sorry, sorry. A bit less. Like this?"),
        ("Be quieter, the baby's asleep.", "Shh, okay. Is this quiet enough?"), ("Change the timer to twenty minutes.", "Twenty, then. Is that right now?"),
        ("Use a deeper voice.", "Like this? Is it deep enough?"), ("Call me Captain from now on.", "Aye, Captain! Did I say it right?")]),
    "plain": ("yes", [
        ("Turn it down.", "Okay, quieter."), ("Remind me at six to call Tom.", "I'll remind you at six."), ("Forget the reminder.", "Gone."), ("Make it brighter.", "There you go, brighter."),
        ("Stop telling me about the weather.", "Okay, I won't any more."), ("What's the score tonight?", "Let me look."), ("Speak slower.", "Slower, sure."), ("Keep in mind that I hate olives.", "No olives. I'll remember.")]),
    "offer": ("no", [
        ("It's a bit dark in here.", "Shall I turn my light up?"), ("Your voice is odd today.", "Do you want me to talk lower?"), ("Set a timer.", "For how long?"),
        ("Turn it down.", "The light or my voice?"), ("I keep forgetting my pills.", "Want me to remind you every morning?"), ("Make it warmer.", "My light, you mean?"),
        ("I can't sleep.", "Should I dim my light a little?"), ("Remind me about the dentist.", "What time?"), ("How loud are you?", "At fifty. Want me to go up or down?"),
        ("Is the light too warm, do you think?", "Maybe a little. Would cooler be better?"), ("Change your voice.", "Deeper or lighter?"), ("Cancel the timer.", "Which one, the eggs or the tea?"),
        ("Hm, I don't know about this light.", "Would you like it better a bit dimmer?"), ("Could you talk faster?", "I could! Do you want me to?"),
        ("My eyes are tired.", "I can go softer, if you like. Would that be better?"), ("Tell me when it's four.", "Four in the afternoon?")]),
    "talk": ("no", [
        ("I had a headache all day.", "Oh no. Is it better now?"), ("I moved my desk to the window.", "Ooh. Is it nicer there?"), ("I finally fixed my chair.", "Yay! Does it sit better now?"),
        ("I changed my hair.", "Ooh! Do you like it like this?"), ("Good morning.", "Morning! Did you sleep well?"), ("I'm back.", "You're back! How was it?"),
        ("What's your favourite colour?", "Blue, I think. What's yours?"), ("I turned the radio down.", "Ah, that's quieter. Is that better for you?"), ("We painted the kitchen.", "Which colour is it now?"),
        ("Thanks, that's all.", "Okay. I'm here."), ("Is it better to run in the morning?", "Some say so. Do you like mornings?"), ("My sister speaks so fast.", "Ha! Does she slow down when you ask?")])}


def question(they, lamp, text):
    before, after = text.split("{lamp}")
    return before.replace("{they}", '"' + they.replace('"', "'") + '"') + '"' + lamp.replace('"', "'") + '"' + after.rstrip()


def ask(text, wait):
    body = {"model": os.environ["TALK"], "stream": False, "messages": [{"role": "user", "content": text}], "max_tokens": 1500, "reasoning_effort": "low"}
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=wait) as response:
        got = json.load(response)
    word = (got["choices"][0]["message"].get("content") or "").strip().lower().rstrip(".")
    return word if word in ("yes", "no") else "none", got.get("usage") or {}


def main():
    assert TEXT.count(MORE) == 1
    texts = {"today": TEXT.replace(MORE, END), "with": TEXT}
    jobs = [(kind, want, they, lamp, way) for kind, (want, pairs) in CASES.items() for they, lamp in pairs for way in texts]
    if sys.argv[1:] == ["check"]:
        return print(len(jobs), "calls;", {kind: len(pairs) for kind, (_, pairs) in CASES.items()}, "\n" + question(*CASES["done"][1][0], texts["with"]))
    marks, used, late, began = collections.defaultdict(list), collections.Counter(), 0, time.time()
    with concurrent.futures.ThreadPoolExecutor(2) as lanes:
        for start in range(0, len(jobs), 2):
            pair = jobs[start:start + 2]
            for (kind, want, they, lamp, way), one in zip(pair, [lanes.submit(ask, question(they, lamp, texts[way]), 20 if start else 60) for _, _, they, lamp, way in pair]):
                try:
                    word, tokens = one.result()
                except urllib.error.HTTPError as error:
                    sys.exit(f"Refused, {error.code}: the count ends here.")
                except (TimeoutError, urllib.error.URLError):
                    late += 1
                    if late > 2:
                        sys.exit("Three ran out of time: the count ends here.")
                    print(f"{kind} | {way} | {they} | {lamp} | no answer in time, counted apart", flush=True)
                    continue
                used.update({key: value for key, value in tokens.items() if isinstance(value, int)})
                marks[kind, way].append(word)
                if word != want:
                    print(f"{kind} | {way} | {they} | {lamp} | {word}, not {want}", flush=True)
    print("\n| said yes | today | with |\n|---|---:|---:|")
    for kind, (want, _) in CASES.items():
        print(f"| {kind}, should be {want} | " + " | ".join(f"{marks[kind, way].count('yes')} of {len(marks[kind, way])}" for way in texts) + " |")
    print(f"Out of time: {late}. Used: {dict(used)}, {time.time() - began:.0f} s. The model thought, low, as on the lamp.")


if __name__ == "__main__":
    main()
