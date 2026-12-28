#!/usr/bin/env python3
"""At a pause the reader is asked for the last words, and only then the mind whether they have finished. Are the words here before that, and the same?

    python3 -B early.py make FOLDER                                          48 finished questions, by this Mac's own voices, into files; nothing is heard
    EAR_SETTINGS=second.json EAR_KEY=FILE python3 -B early.py play FOLDER    each to both live readers, as fast as it is said: some 50 s, 7 min of sound

All sentences are invented. It prints counts and times. `had`: at the moment of the pause the reader had listened to all of their speech. `right`: its words then
are, letter for letter, the ones it settled a moment later. `first`: when it first had listened so far; `settled`: when the words were there as today."""
import array, os, pathlib, random, re, subprocess, sys, wave
from concurrent.futures import ThreadPoolExecutor

OS = pathlib.Path(__file__).resolve().parents[3]
RATE = 16_000
VOICES = ("Daniel", "Karen", "Moira", "Samantha", "Rishi", "Tessa")
ASKED = ("Hey Lamp, what do bees make?", "Hey Lamp, set a timer for ten minutes.", "Hey Lamp, how many legs has a spider?", "Hey Lamp, turn your light down, please.",
         "What's the capital of Peru?", "Why?", "How long does rice take?", "Is it going to rain tomorrow?", "Hey Lamp, what did I ask you before?",
         "Can you play something quiet?", "Yes, please.", "Remind me at six to water the plants.", "Hey Lamp, who wrote the book about the white whale?",
         "What time is it?", "And how far away is that?", "Hey Lamp, tell me something about owls.")


def make(folder):
    folder.mkdir(parents=True, exist_ok=True)
    listed = subprocess.run(["say", "-v", "?"], capture_output=True, text=True, check=True).stdout
    voices = [name for name in VOICES if re.search(rf"(?m)^{name}\s", listed)]
    if len(voices) < 3:
        sys.exit("this Mac lacks the voices")

    def one(number):
        text, voice = ASKED[number % len(ASKED)], voices[(number // len(ASKED) + number) % len(voices)]
        path = folder / f"{number:02}.wav"
        subprocess.run(["say", "-v", voice, "-o", str(path), "--data-format=LEI16@16000", text], check=True)
        with wave.open(str(path)) as file:
            said = array.array("h", file.readframes(file.getnframes()))
        path.unlink()
        draw = random.Random(number)
        sound = array.array("h", [0] * (RATE // 2)) + said + array.array("h", [0] * (RATE * 2))
        (folder / f"{number:02}.raw").write_bytes(array.array("h", (max(-32768, min(32767, one // 2 + draw.randint(-20, 20))) for one in sound)).tobytes())
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(one, range(3 * len(ASKED))))
    print(f"{3 * len(ASKED)} questions in {folder}")


def at(values, of):
    values = sorted(values)
    return values[min(int(len(values) * of), len(values) - 1)] if values else "none"


def tell(text):
    rows = [line.split("\t")[1:] for line in text.splitlines() if line.startswith("EARLY\t")]
    out = ["| reader | played | had, at the pause | and right | first had, ms: middle, nine in ten | right then | settled, ms: middle, nine in ten |", "|---|---:|---:|---:|---:|---:|---:|"]
    for reader in sorted({row[0] for row in rows}):
        its = [row[3:] for row in rows if row[0] == reader and row[2] == "paused"]
        numbers = lambda n: [int(row[n]) for row in its if row[n] != "never"]
        had = [row for row in its if row[0] == "true"]
        out.append(f"| {reader} | {len(its)} | {len(had)} | {sum(row[1] == 'true' for row in had)} | {at(numbers(2), .5)}, {at(numbers(2), .9)} | {sum(row[3] == 'true' for row in its)} | {at(numbers(4), .5)}, {at(numbers(4), .9)} |")
        others = [row[2] + (": " + row[3] if row[3] else "") for row in rows if row[0] == reader and row[2] != "paused"]
        if others:
            out.append(f"\n{reader}: {len(others)} not counted: {', '.join(sorted(set(others)))}\n")
    return "\n".join(out)


def play(folder):
    paths = [str(pathlib.Path(one).resolve()) for one in (folder, os.environ["EAR_SETTINGS"], os.environ["EAR_KEY"])]
    done = subprocess.run(["cargo", "run", "-q", "-p", "pai-hear", "--example", "early_words", "--", *paths], cwd=OS, capture_output=True, text=True)
    if "EARLY\t" not in done.stdout:
        sys.exit("nothing was played:\n" + done.stderr[-1500:])
    print(tell(done.stdout))


if __name__ == "__main__":
    if sys.argv[1:2] == ["make"] and len(sys.argv) == 3:
        make(pathlib.Path(sys.argv[2]))
    elif sys.argv[1:2] == ["play"] and len(sys.argv) == 3 and os.environ.get("EAR_SETTINGS") and os.environ.get("EAR_KEY"):
        play(sys.argv[2])
    elif sys.argv[1:] == ["--test"]:
        text = tell("EARLY\ta\t00\tpaused\ttrue\ttrue\t0\ttrue\t250\nEARLY\ta\t01\tpaused\tfalse\tfalse\t120\tfalse\t240\nEARLY\ta\t02\tfailed\tgone")
        assert "| a | 2 | 1 | 1 | 120, 120 | 1 | 250, 250 |" in text and "1 not counted" in text, text
        print("ok")
    else:
        sys.exit(__doc__)
