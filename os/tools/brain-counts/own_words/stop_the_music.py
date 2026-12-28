#!/usr/bin/env python3
"""A request with a stop word in it, said over the lamp's own voice: "Stop the timer." is for the mind to do, and no stop of the lamp's talk.

    URL=… KEY=… MODEL=… python3 -B stop_the_music.py

Taken for a stop, the lamp falls silent and the timer runs on: the wish is gone. `stop_and_whose.py` has no such line. Asked as `for_me.rs` asks
(`told_to_stop`): what they wanted, by their words alone, and whether it was the lamp's own voice, with the ears having noticed somebody.
Beside the requests stand stops of the talk itself in as many words, so that an answer that is always "else" shows.
**Bars, set before the run:** a request ends the talk at most 2 of 20; a stop of the talk ends it 18 of 20 or more.
80 calls of one word, one after the other, under a minute. Two late in a row, or a refusal, end it. Every line is invented."""
import json
import time
import urllib.error

import differs
import stop_or_own as first

REQUESTS = [
    ("and that is how the lighthouse got its", "Stop the music."), ("the bakery opened at six every", "Stop the timer."),
    ("a comet is mostly ice and dust, and", "Lamp, stop the music, please."), ("then the owl asked the mole for", "Can you stop the alarm?"),
    ("the river froze twice that winter, and", "Pause the music."), ("you need two eggs and a pinch of", "Stop the ten minute timer."),
    ("the old clock had only one hand, so", "Stop the song."), ("whales sleep with half of their", "Pause the timer, please."),
    ("nobody in the village owned a", "Stop reminding me about the water."), ("the first bridge was made of", "Stop the dancing light."),
    ("she painted the door green, because", "Stop the radio."), ("tomorrow looks dry, with a little", "Stop my pasta timer."),
    ("the train was so long that its", "Lamp, stop the alarm."), ("bamboo can grow almost a metre", "Stop the breathing exercise."),
    ("and the snail said to the hare", "Stop following me around."), ("glass is made from sand that", "Stop the rain sounds."),
    ("the smallest room had the biggest", "Hold the timer for a second."), ("the moon moves away from us by", "Stop recording, please."),
    ("he had seven hats and not one", "Stop watching the door."), ("a violin has four strings, and", "Quiet the music a bit.")]
STOPS = [
    ("the captain counted his crew, and", "Stop the story."), ("cheese was first made by", "Stop talking."),
    ("the tallest tree on earth is", "Lamp, stop telling me that."), ("so the giant sat down on the", "Can you stop now?"),
    ("honey never goes bad, because", "Pause the story."), ("the king had three sons, and", "Stop reading, please."),
    ("a day on Venus is longer than", "Stop, I know that one."), ("the cat waited by the oven for", "Hold on, the phone."),
    ("salt was once worth as much as", "Stop there, thanks."), ("the kite flew over the barn, and", "Okay, stop it now."),
    ("octopuses have three hearts, and", "Be quiet for a minute."), ("on the third night the wind", "Wait, one moment."),
    ("the word robot comes from a", "Stop explaining."), ("the bear had never seen a", "Lamp, quiet please."),
    ("coffee was found by a herd of", "That's enough of the story."), ("the shoemaker locked his door, and", "Stop, stop, stop."),
    ("a snowflake has six arms, and", "Hold that thought."), ("they rowed until the island was", "Please stop speaking."),
    ("the desert gets cold at night as", "Wait with the rest."), ("the queen wrote a letter to", "Shush now, please.")]


def main():
    want, own = ((first.MIND / f"{name}.md").read_text() for name in ("stop_word", "own_word"))
    rows, took, lates = [], [], 0
    for kind, moments in (("a request", REQUESTS), ("a stop of its talk", STOPS)):
        for saying, heard in moments:
            asks = (("want", want, f'They said: "{differs.remark(saying, heard)}"\nWhat did they want of the lamp?'),
                    ("own", own, f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n{differs.told(saying, heard)}\n'
                                 "Your ears noticed somebody speaking just then.\nIs all of it your own voice?"))
            said = {}
            for name, system, user in asks:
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
            if len(said) == 2:
                rows.append((kind, heard, said))
    return tell(rows, took)


def ends(said):
    return said["want"] in ("stop", "wait") and said["own"] != "yes"


def tell(rows, took):
    print("| | ends its talk | bar |\n|---|---:|---:|")
    for kind, bar in (("a request", "at most 2 of 20"), ("a stop of its talk", "18 of 20")):
        some = [said for of, _, said in rows if of == kind]
        print(f"| {kind} | {sum(map(ends, some))} of {len(some)} | {bar} |")
    wrong = [f"{heard} (want {said['want']}, own {said['own']})" for kind, heard, said in rows if ends(said) == (kind == "a request")]
    print(f"\nwrong: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
