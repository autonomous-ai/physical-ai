#!/usr/bin/env python3
"""The asks of `answers_aloud` (os/crates/sim/examples), said by the computer's own voices.

    python3 os/tools/answers-aloud/clips.py FOLDER

Writes FOLDER/clips.tsv and a WAV for each line, 16 kHz mono: with `espeak-ng` and `sox`, or macOS's `say`. Plays nothing."""

import os
import shutil
import subprocess
import sys
import wave

QUESTIONS = ("what day is it today?", "how far away is the moon?", "tell me something about owls.", "why is the sky blue?",
             "how do I boil an egg?", "what should I cook tonight?", "who wrote Hamlet?", "how old is the sun?",
             "what is a good name for a cat?", "can you explain rainbows?")
SAY = ("Daniel", "Samantha", "Karen", "Moira")
ESPEAK = ("en-gb", "en-us", "en-gb+f3", "en-us+f2")


# What the lamp's own voice sounds like here: no pause at its start, as each sentence takes its beginning.
LAMP = ("Owls fly at night without a sound, since the edges of their feathers are soft. They turn their heads almost all the way round, "
        "as their eyes can't move. Some of them live in old barns, and some in holes in the ground.")


def said(file, words, voice, rate=16000):
    if shutil.which("say"):
        subprocess.run(["say", "-v", SAY[voice], "-o", file, "--file-format=WAVE", f"--data-format=LEI16@{rate}", words], check=True)
        return
    whole = subprocess.run(["espeak-ng", "-v", ESPEAK[voice], "-s", "150", "--stdout", words], check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["sox", "-", "-r", str(rate), "-c", "1", "-b", "16", "-e", "signed-integer", file], input=whole, check=True)


# Said with a second of quiet in the middle, as people do who think while they speak.
PAUSED = (("Hey Lamp, what should I cook with", "eggs and some cheese?"), ("Hey Lamp, can you tell me how", "a rainbow is made?"),
          ("Hey Lamp, what is the best way to", "get to the moon?"), ("Hey Lamp, I would like to know", "who wrote Hamlet."))


# Said over a story the lamp tells (`--over-a-story`). The hum has no words, so its line is empty.
# A bare "stop" is not here: pai-stop hears it in the sound, and doesn't run beside these.
OVER_IT = (("story", "Hey Lamp, tell me a story.", None), ("stop", "Stop it, please.", None), ("stop", "That's enough, stop.", None),
           ("question", "What day is it today?", None), ("question", "How old is the sun?", None),
           ("hum", "", "Hmm, hmm hmm."), ("hum", "", "Mm-hmm."),
           ("others", "Mom, have you seen my keys?", None), ("others", "Anna, dinner is ready.", None))


def paused(file, first, then, voice):
    sound = []
    for words in (first, then):
        said(file, words, voice)
        with wave.open(file) as one:
            samples = memoryview(one.readframes(one.getnframes())).cast("h")
        loud = [n for n, sample in enumerate(samples) if abs(sample) > 300]
        sound.append(bytes(samples[loud[0]:loud[-1] + 1].cast("B")))
    with wave.open(file, "wb") as out:
        out.setparams((1, 2, 16000, 0, "NONE", ""))
        out.writeframes((bytes(2 * 16000)).join(sound))


# Quiet's twenty for the turn (#12964, 26 Dec): what is heard, how many lines it is, and the parts after which it sounds done
# (`|`). 5 is in OVER_IT. 19 and 20 (the bus is full, the slide shuts in a word) can't be made of sound.
SLOW = "Hey Lamp, could you tell me the time?"
PAGE = ("The house stood at the end of the road, where the trees began. Nobody had lived in it for a long time. In the spring the "
        "children went there after school and looked in at the windows, and in the winter it was too cold for that. ")
TURNS = (
    ("01 a thought in between", 1, "Hey Lamp, I need a train to Lyon, I think.",
     (("Hey Lamp, I need", 0), 2.0, ("a train to", 0), 2.0, ("Lyon, I think.", 0))),
    ("02 a number in groups", 1, "Zero one seven two four four one nine eight.",
     (("Zero one seven two", 1), 1.0, ("four four one", 1), 1.0, ("nine eight.", 1))),
    ("03 a pause between all words", 1, SLOW, tuple(part for word in SLOW.split() for part in ((word, 0), 1.2))),
    ("04 yes alone", 1, "Yes.", (("Yes.", 2),)),
    ("06 forty seconds without an end", 1, " ".join(["and then the dog ran away"] * 14) + ".",
     tuple(part for _ in range(14) for part in (("and then the dog ran away", 3), 0.7))),
    ("07 two finish a sentence", 1, "Hey Lamp, what's the film with the blue people! Yes, that.",
     (("Hey Lamp, what's the film with", 0), 0.2, ("the blue people!", 1), 0.3, ("Yes, that.", 0))),
    ("08 two at once, then one alone", 1, "I told her that we would come on Saturday if it does not rain.",
     (("+", ("I told her that we would come on Saturday", 0), ("No, no, that was on Sunday, I am sure of it", 1)), 0.1,
      ("if it does not rain.", 1))),
    ("09 one end of a phone call", 5, "Yes, I will come by later.|No, she is not here.|On Monday, I think.|That sounds good.|Bye then.",
     (("Yes, I will come by later.", 2), 4.0, ("No, she is not here.", 2), 6.0, ("On Monday, I think.", 2), 4.0,
      ("That sounds good.", 2), 6.0, ("Bye then.", 2))),
    ("10 a tinny phone answers", 3, "Did you find the keys?|They were in the kitchen all the time.|Thank you.",
     (("Did you find the keys?", 0), 1.5, ("~", "They were in the kitchen all the time.", 1), 1.5, ("Thank you.", 0))),
    ("11 wait, and then a question", 2, "Hey Lamp, wait.|Okay. What is this?", (("Hey Lamp, wait.", 0), 3.0, ("Okay. What is this?", 0))),
    ("13 a sneeze first", 1, "Sorry, what's the time?", (("*", 0.35, 0.5), 0.4, ("Sorry, what's the time?", 0))),
    ("14 a dog barks through it", 1, "Hey Lamp, how old is the sun?",
     (("+", (3.0, ("Hey Lamp, how old is the sun?", 0)), ("bark", 10.0)),)),
    ("15 a vacuum cleaner starts", 1, "Hey Lamp, how far away is the moon?",
     (("+", (("Hey Lamp, how far away is the moon?", 0),), (1.2, ("*", 20.0, 0.08))),)),
    ("16 whispered", 1, "Lamp, dim the light.", (("w", "Lamp, dim the light."),)),
    ("17 walks away while speaking", 1, "Hey Lamp, remind me to call my mother when I am back in the evening.",
     ((">", "Hey Lamp, remind me to call my mother when I am back in the evening.", 0),)),
    ("18 seven, no, eight", 1, "Set it to seven.|No, eight.", (("Set it to seven.", 0), 0.5, ("No, eight.", 0))),
    # Last, as its second line may be open for long.
    ("12 a page read aloud", 2, PAGE * 10 + "And that was all.", ((PAGE * 10 + "And that was all.", 1),)),
)
# When the last word is over, where noise goes on after it: the first part's end.
RATE = 16000


def spoken(folder, words, voice):
    file = os.path.join(folder, "part.wav")
    said(file, words, voice)
    with wave.open(file) as one:
        samples = list(memoryview(one.readframes(one.getnframes())).cast("h"))
    os.remove(file)
    loud = [n for n, sample in enumerate(samples) if abs(sample) > 300]
    return samples[loud[0]:loud[-1] + 1]


def noise(seconds, level, seed=7):
    out = []
    for _ in range(int(seconds * RATE)):
        seed = (seed * 1103515245 + 12345) % 2 ** 31
        out.append(int((seed / 2 ** 30 - 1) * 32767 * level))
    return out


def barks(seconds):
    """Two short bursts a second, a rough tone that falls, as loud as a voice. No two are the same samples: a piece of the
    sound is found again by them."""
    out, rough = [], noise(seconds, 0.01)
    for n in range(int(seconds * RATE)):
        at = n % (RATE // 2) / RATE
        tone = (n * (700 - 1500 * at) / RATE) % 1 * 2 - 1 if at < 0.18 else 0
        out.append(int(tone * 9000 * (1 - at / 0.18)) + rough[n] if at < 0.18 else 0)
    return out


def together(one, other):
    long = max(len(one), len(other))
    one, other = one + [0] * (long - len(one)), other + [0] * (long - len(other))
    return [max(-32768, min(32767, a + b)) for a, b in zip(one, other)]


def filtered(samples, *effects):
    raw = ["-t", "raw", "-r", str(RATE), "-c", "1", "-b", "16", "-e", "signed-integer", "-"]
    import array
    got = subprocess.run(["sox", *raw, *raw, *effects], input=array.array("h", samples).tobytes(), check=True, stdout=subprocess.PIPE).stdout
    return list(array.array("h", got))


def middles(words, samples, start):
    """Where the middle of each word is: a letter takes as long as the next, and the quiet between them none."""
    bar = max(abs(sample) for sample in samples) / 20
    loud = [n for n, sample in enumerate(samples) if abs(sample) > bar]
    out, at = [], 0
    for word in words.split():
        out.append(start + loud[int((at + len(word) / 2) * len(loud) / len(words))])
        at += len(word) + 1
    return out


def sound_of(folder, parts):
    """The samples of `parts`, where the last word in them ends, and where each word is."""
    out, last, at = [], 0, []
    for part in parts:
        if isinstance(part, float):
            out += [0] * int(part * RATE)
            continue
        if part[0] == "+":
            both = [sound_of(folder, of if isinstance(of[0], (tuple, float)) else (of,)) for of in part[1:]]
            last = len(out) + max(end for _, end, _ in both)
            # Whose words they are speaks first.
            at += [len(out) + n for n in both[0][2]]
            out += together(both[0][0], both[1][0])
            continue
        if part[0] == "bark":
            out += barks(part[1])
            continue
        if part[0] == "*":
            out += noise(part[1], part[2])
            continue
        if part[0] == "~":
            samples = spoken(folder, part[1], part[2])
            at += middles(part[1], samples, len(out))
            out += filtered(samples, "sinc", "300-3400", "gain", "-12")
        elif part[0] == "w":
            file = os.path.join(folder, "part.wav")
            whole = subprocess.run(["espeak-ng", "-v", "en-us+whisper", "-s", "150", "--stdout", part[1]], check=True, stdout=subprocess.PIPE).stdout
            subprocess.run(["sox", "-", "-r", str(RATE), "-c", "1", "-b", "16", "-e", "signed-integer", file, "gain", "-n", "-20"], input=whole, check=True)
            with wave.open(file) as one:
                samples = list(memoryview(one.readframes(one.getnframes())).cast("h"))
            at += middles(part[1], samples, len(out))
            out += samples
            os.remove(file)
        elif part[0] == ">":
            samples = spoken(folder, part[1], part[2])
            at += middles(part[1], samples, len(out))
            half = len(samples) // 2
            out += samples[:half] + [int(s * 10 ** (-24 * n / half / 20)) for n, s in enumerate(samples[half:])]
        else:
            samples = spoken(folder, *part)
            at += middles(part[0], samples, len(out))
            out += samples
        last = len(out)
    return out, last, at


def turn(folder, number, parts):
    import array
    samples, last, at = sound_of(folder, parts)
    with wave.open(os.path.join(folder, f"turn-{number}.wav"), "wb") as out:
        out.setparams((1, 2, RATE, 0, "NONE", ""))
        # A lead, and whole blocks of 20 ms.
        samples = [0] * (RATE // 10) + samples
        samples += [0] * (-len(samples) % 320)
        out.writeframes(array.array("h", samples).tobytes())
    return (last + RATE // 10) * 1000 // RATE, [RATE // 10 + n for n in at]


def main(folder):
    os.makedirs(folder, exist_ok=True)
    said(os.path.join(folder, "lamp.wav"), LAMP, 1, 24000)
    lines = [("bare", "Hey Lamp.")] * len(SAY)
    lines += [("named", f"Hey Lamp, {words}") for words in QUESTIONS] + [("unnamed", words[0].upper() + words[1:]) for words in QUESTIONS]
    with open(os.path.join(folder, "clips.tsv"), "w") as out:
        for number, (kind, words) in enumerate(lines):
            said(os.path.join(folder, f"{number}.wav"), words, number % len(SAY))
            out.write(f"{kind}\t{number}.wav\t{words}\n")
        for number, (kind, words, sound) in enumerate(OVER_IT):
            said(os.path.join(folder, f"over-{number}.wav"), sound or words, number % len(SAY))
            out.write(f"{kind}\tover-{number}.wav\t{words}\n")
        for number, (first, then) in enumerate(PAUSED):
            paused(os.path.join(folder, f"paused-{number}.wav"), first, then, number)
            out.write(f"paused\tpaused-{number}.wav\t{first} {then}\n")
        for number, (name, lines, words, parts) in enumerate(TURNS):
            end, at = turn(folder, number, parts)
            assert len(at) == len(words.replace("|", " ").split()), name
            at = ",".join(map(str, at))
            out.write(f"turn\tturn-{number}.wav\t{words}\t{name};{lines};{end}\t{at}\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
