"""The two kinds of `pai-hear` that no list has: a call over a television, and one beside people who talk (#13080). loud24.py FOLDER, on the Mac that plays.

Writes for the lists' runner `loud12-tv.json` and `loud12-many.json`, the same twelve calls, six voices, and `murmur.wav`: four other voices who talk all the
time, made with `say`, all of it invented. Beside `loud12-tv` runs the television's own file, beside `loud12-many` this murmur, each some 10 dB under the calls and
from another loudspeaker where there is one. Some six minutes each. Read with words_right.py: it knows the two by their ids.
"""
import json, os, random, subprocess, sys, tempfile, wave
import audioop  # python3.12 at the most

# Questions alone: nothing that is still there when the next list plays, as a timer or a light would be.
CALLS = ["what is the capital of New Zealand?", "how many minutes are twenty five hours?", "how do you spell necessary?", "what do bees do in the winter?",
         "who painted the Mona Lisa?", "how many legs does a spider have?", "what should I cook with eggs and spinach?", "which planet is the largest?",
         "what is seventeen times four?", "is it going to rain in Hanoi tomorrow?", "tell me something about whales.", "how far away is the moon?"]
VOICES = ["Samantha", "Daniel", "Rishi", "Karen", "Moira", "Tessa"]
OTHERS = {"Fred": 175, "Kathy": 170, "Ralph": 165, "Junior": 180}
TALK = ["The train was late again, so we walked the last part of the way.", "I put the boxes in the kitchen, next to the old table.", "She said the meeting moved to Friday, not Thursday.",
        "There is a new bakery on the corner, and the bread is very good.", "We painted the fence twice and it still looks grey.", "He forgot his keys and had to wait outside for an hour.",
        "My sister is learning to swim, and she likes the deep end best.", "They sold the old car and bought two bicycles.", "The garden needs water, but the hose has a hole.",
        "I read half of that book and then lost it on the bus."]
RATE = 16_000


def said(voice, words, speed):
    with tempfile.TemporaryDirectory() as folder:
        file = os.path.join(folder, "one.wav")
        subprocess.run(["say", "-v", voice, "-r", str(speed), "--file-format=WAVE", f"--data-format=LEI16@{RATE}", "-o", file, words], check=True)
        with wave.open(file) as sound:
            return sound.readframes(sound.getnframes())


def murmur(chance):
    whole = b""
    for voice, speed in OTHERS.items():
        one = said(voice, " ".join(chance.sample(TALK, len(TALK))), speed)
        one = audioop.mul(one, 2, 2_000 / audioop.rms(one, 2))
        size = max(len(whole), len(one))
        # Whoever is through begins again, so that all four talk to the end.
        whole, one = ((part * (size // len(part) + 1))[:size] if part else bytes(size) for part in (whole, one))
        whole = audioop.add(whole, one, 2)
    return whole


def listed(beside):
    return [{"id": f"loud12-{beside}-{n:02}", "row": f"over {'a television' if beside == 'tv' else 'others who talk'}", "kind": "asks", "lines": [f"loud12-{beside}-{n:02}"],
             "say": [[12.0, "Hey Lamp, " + words]], "voice": VOICES[(n + (beside == "many")) % len(VOICES)], "max": 30, "quiet": 2} for n, words in enumerate(CALLS, 1)]


def main(folder):
    for beside in ("tv", "many"):
        with open(os.path.join(folder, f"loud12-{beside}.json"), "w") as out:
            json.dump(listed(beside), out, indent=0)
    with wave.open(os.path.join(folder, "murmur.wav"), "wb") as out:
        out.setnchannels(1), out.setsampwidth(2), out.setframerate(RATE)
        out.writeframes(murmur(random.Random(29)) * 12)
    print("loud12-tv.json, loud12-many.json, murmur.wav")


if __name__ == "__main__":
    main(sys.argv[1])
