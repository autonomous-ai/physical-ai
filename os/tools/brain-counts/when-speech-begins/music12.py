"""Somebody asks while music plays (#13080, rows 2 and 6): the one thing the new ear is for, and no list has it. music12.py FOLDER, on the Mac that plays.

Takes Hear 2's `loud12-tv.json` out of FOLDER (`loud24.py` writes it) and writes `loud12-music.json` beside it: the same twelve questions, each twice, by two voices.
Under them runs one piece of music without singing, whichever that Mac has, some 10 dB under the questions and from another loudspeaker, for the whole list. The same
piece from the same place on both builds, or the two can't be compared. It makes no sound itself. Read with held_open.py --over 1 (`hear-2/are-the-words-right`).
"""
import json, os, sys


def main(folder):
    with open(os.path.join(folder, "loud12-tv.json")) as file:
        once = json.load(file)
    voices = [case["voice"] for case in once]
    twice = []
    for turn in range(2):
        for n, case in enumerate(once):
            name = f"loud12-music-{turn * len(once) + n + 1:02}"
            twice.append({**case, "id": name, "row": "over music", "lines": [name], "voice": voices[(n + turn) % len(voices)]})
    with open(os.path.join(folder, "loud12-music.json"), "w") as out:
        json.dump(twice, out, indent=0)
    print("loud12-music.json,", len(twice), "questions")


if __name__ == "__main__":
    main(sys.argv[1])
