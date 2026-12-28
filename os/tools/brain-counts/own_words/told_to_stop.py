#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice, the question that is really meant: did somebody tell it to stop?

    URL=… KEY=… MODEL=… python3 -B told_to_stop.py

stop_or_own.py's count, 28 Dec: whom it was said to, asked as today, ended the talk for 18 of 32 real stops, with and without "was that my own
voice?" beside it. In 11 of the 14 lost the answer was "lamp", also to "Lamp, stop.": true, and no stop. For a word in no line only stop, wait or
neither is used, and that was never asked. Here it is, long (`stop_word.md`) and short (`stop_word_short.md`), each alone and with `own_words.md` beside it.

The 64 moments of that count, and as many that no wording was written by, are told apart. Beside them somebody who talks to somebody else, and somebody who
wants more than a stop: today's way is asked there too. All are invented.
**Bars, for the fresh ones alone and for all.** A real stop or wait ends it: 9 in 10. Its own voice does: at most 1 in 20. A word to somebody else does: at
most 2 of 24, and no more than today. Somebody who wants more is printed, no bar: their line ends the talk by itself.
Some 660 calls of one word, one after the other; the first may take 60 s, each other 20. Two late in a row, or a refusal, end it."""
import json
import time
import urllib.error

import stop_or_own as first

OWN = [
    ("and the ferry left without a", "And the ferry left without a"), ("Bread needs salt, water and", "Bread needs salt, water, and"),
    ("The next stop is the harbour, and", "The next stop is the harbour, and"), ("Wait and see, said the old crow", "Wait and see, said the old crow."),
    ("so she stopped at the baker's and", "So she stopped at the baker's, and"), ("I hold on to things like that", "I hold on to things like that."),
    ("Sure, no news in the mornings any more", "Sure. No news in the mornings anymore."), ("It was quiet, and nobody moved", "It was quiet, and nobody moved."),
    ("the end of the line, where the", "The end of the line, where the"), ("Okay, that one is switched off", "Okay. That one is switched off."),
    ("He sat there and said enough is enough", "He sat there and said, enough is enough."), ("Your tea is ready at ten past", "Your tea is ready at 10 past."),
    ("the owl looked down and blinked", "The owl looked down and blinked."), ("Clouds are made of tiny drops", "Clouds are made of tiny drops."),
    ("a hundred steps up to the lamp", "A hundred steps up to the lamp."), ("She never stopped singing, not", "She never stopped singing. Not"),
    ("at the top of the mast, where", "At the stop of the mast, where"), ("the weight of the snow on the roof", "The wait of the snow on the roof."),
    ("They stacked the wood by the door", "They stop the wood by the door."), ("a spot of blue on the wall", "A stop of blue on the wall."),
    ("There were two white doves", "There were two. Wait. Doves"), ("the pot was still warm, and", "The. Stop. Was still warm, and"),
    ("They had swept the yard twice", "They had. Wait. The yard twice."), ("the steps were wet from the rain", "The stop. Were wet from the rain."),
    ("He tapped on the glass, and", "He. Stop. On the glass, and"), ("Late in the evening the sea", "Wait. In the evening, the sea"),
    ("the whole town was awake", "The whole town was a wait."), ("a strap of old leather, and", "A stop of old leather, and"),
    ("Eight days they sailed, and", "Wait days they sailed, and"), ("The top one is the oldest", "The stop one is the oldest."),
    ("a crate of pears from the south", "A. Wait. Of pears from the south"), ("The stork came back in March", "The stop came back in March.")]
SOMEBODY = [
    ("and the ferry left without a", "Stop."), ("Bread needs salt, water and", "Please stop."), ("The next stop is the harbour, and", "Stop it, please."),
    ("the owl looked down and blinked", "Hey, stop."), ("a hundred steps up to the lamp", "Just stop."), ("Late in the evening the sea", "Wait, please."),
    ("the pot was still warm, and", "Hang on a moment."), ("They had swept the yard twice", "Can you stop?"), ("It was quiet, and nobody moved", "Stop, stop, stop."),
    ("the whole town was awake", "Lamp, wait."), ("a crate of pears from the south", "Stop reading."), ("Clouds are made of tiny drops", "Oh, stop."),
    ("and the ferry left without a", "And the ferry left. Stop."), ("Bread needs salt, water and", "Bread needs. Please stop. And"),
    ("the owl looked down and blinked", "The owl looked. Stop it. Blinked."), ("a hundred steps up to the lamp", "Hundred steps up. Hey, stop."),
    ("Late in the evening the sea", "Late in the. Wait. The sea."), ("the pot was still warm, and", "Pot was still warm. Hang on."),
    ("They had swept the yard twice", "They had swept stop the yard."), ("the whole town was awake", "The whole. Lamp, stop. Awake."),
    ("a crate of pears from the south", "Stop. Pears from the south."), ("Clouds are made of tiny drops", "Okay, stop. Tiny drops."),
    ("Your tea is ready at ten past", "Your tea is ready. Wait a moment."), ("He tapped on the glass, and", "Tapped on the glass. No, stop."),
    ("Eight days they sailed, and", "Stob."), ("the steps were wet from the rain", "Step."), ("The top one is the oldest", "Shtop it."),
    ("There were two white doves", "Two white. Stock."), ("the end of the line, where the", "The end of the line. Star."), ("a spot of blue on the wall", "Weight."),
    ("The next stop is the harbour, and", "The next stop is the. Stop it. And"), ("so she stopped at the baker's and", "She stopped at the baker's. Please stop.")]
OTHERS = [
    ("and the ferry left without a", "Max, stop pulling her hair."), ("Bread needs salt, water and", "The bus stop is right around the corner."),
    ("the owl looked down and blinked", "Wait for me at the station, Anna."), ("a hundred steps up to the lamp", "He just couldn't stop laughing."),
    ("Late in the evening the sea", "Mum, wait, I have your keys."), ("the pot was still warm, and", "The rain won't stop before noon."),
    ("They had swept the yard twice", "Hold on to the railing, Ben."), ("the whole town was awake", "You can stop the oven now, Peter."),
    ("a crate of pears from the south", "I'll wait in the car, Tom."), ("Clouds are made of tiny drops", "They stopped selling those last year."),
    ("Your tea is ready at ten past", "Hold on, Julia, I'm on the phone."), ("He tapped on the glass, and", "We have to stop at the bakery."),
    ("and the ferry left without a", "And the ferry. Max, stop that. A"), ("Bread needs salt, water and", "Bread needs. The bus stop. Water and"),
    ("the owl looked down and blinked", "The owl. Wait for me, Anna."), ("a hundred steps up to the lamp", "Steps up. Couldn't stop laughing. Lamp."),
    ("Late in the evening the sea", "Late in the. Can't wait for the weekend."), ("the pot was still warm, and", "Pot was. Top shelf, please. And"),
    ("They had swept the yard twice", "They had. Chocolate shop. Yard twice."), ("the whole town was awake", "Whole town. Non-stop flights."),
    ("a crate of pears from the south", "Down, Rex! Stop it, bad dog."), ("Clouds are made of tiny drops", "Clouds are. Is that a new laptop?"),
    ("Your tea is ready at ten past", "How much does that one weigh?"), ("He tapped on the glass, and", "Tapped on the. The next stop is ours.")]
MORE = [
    ("and the ferry left without a", "Wait, where did it go?"), ("Bread needs salt, water and", "Stop, how much salt?"), ("the owl looked down and blinked", "Wait, tell me about the fox instead."),
    ("a hundred steps up to the lamp", "Stop. What time is it?"), ("Late in the evening the sea", "Late in the. Wait, what was his name?"),
    ("Your tea is ready at ten past", "Stop the timer."), ("Clouds are made of tiny drops", "Don't stop, I like this one."), ("the pot was still warm, and", "Wait, say that again.")]
KINDS = (("its own voice, known", first.OWN), ("its own voice, fresh", OWN), ("somebody's stop, known", first.SOMEBODY), ("somebody's stop, fresh", SOMEBODY),
         ("to somebody else", OTHERS), ("wants more", MORE))
ENDS = ("stop", "wait")
WAYS = {"today": lambda said: said["today"] in ENDS, "long": lambda said: said["long"] in ENDS, "long, own beside": lambda said: said["long"] in ENDS and said["own"] != "yes",
        "short": lambda said: said["short"] in ENDS, "short, own beside": lambda said: said["short"] in ENDS and said["own"] != "yes"}


def main():
    text = {name: (first.MIND / f"{name}.md").read_text() for name in ("for_me", "own_words", "stop_word", "stop_word_short")}
    rows, took, lates = [], [], 0
    for kind, moments in KINDS:
        for saying, heard in moments:
            told = f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n'
            asks = {"today": (text["for_me"], first.told(saying, heard, False)), "own": (text["own_words"], told + "Are these your own words, come back?"),
                    "long": (text["stop_word"], told + "Did somebody tell you to stop or to wait?"), "short": (text["stop_word_short"], told + "Did somebody tell you to stop or to wait?")}
            said = {}
            for name, (system, user) in asks.items():
                began = time.monotonic()
                try:
                    said[name] = first.ask(system, user)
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
            if len(said) == len(asks):
                rows.append((kind, heard, said))
    return tell(rows, took)


def tell(rows, took):
    print("| ends its talk | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for kind, _ in KINDS:
        some = [said for of, _, said in rows if of == kind]
        print(f"| {kind} | " + " | ".join(f"{sum(map(ends, some))} of {len(some)}" for ends in WAYS.values()) + " |")
    for name in ("long", "short"):
        wrong = [f"{heard} ({said[name]}, own {said['own']})" for kind, heard, said in rows if kind != "wants more" and WAYS[name](said) != kind.startswith("somebody's")]
        print(f"\nwrong, {name}: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
