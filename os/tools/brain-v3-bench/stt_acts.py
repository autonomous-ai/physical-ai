#!/usr/bin/env python3
"""What the acts' names win in the speech to text's list of words, and what they make it hear wrongly.

    stt_acts.py make SET_DIR                    # macOS: clips by its own voices, written to files, never played
    stt_acts.py terms                           # the names, as `--keyterm` arguments for stt_arm_deepgram.py
    stt_acts.py score SET_DIR WITHOUT.tsv WITH.tsv

The same set goes through `stt_arm_deepgram.py` twice, once with `--keyterm Lamp` alone and once with the names
too. A set cut from a played sitting (`stt_prep.py played`) is scored the same way: a line's act is the longest
name in its text. `score` prints two things for each side: of the lines that say an act's name, how many were
written with it; and in how many lines a name was written that nobody said. The names come from the acts' files.
"""
import csv
import re
import subprocess
import sys
import wave
from pathlib import Path

import stt_common

ACTS = Path(__file__).resolve().parents[2] / "acts/acts"
VOICES = ("Samantha", "Daniel", "Karen")
ASKS = ("Do your {} act.", "Show me {}, please.")
# Talk of a room, with no act's name in it: words near a name among them.
ROOM = ("Can you power down the big screen before you leave?", "I need a shower after that ride.",
        "The clock on the wall is ten minutes late.", "We should ship it on Friday, not on Monday.",
        "He showed me the report, and it was fine.", "Did you lock the door when you came in?",
        "The chart is on the second page.", "I read the whole thing on the train.",
        "She left her laptop in the car again.", "Let us talk about the budget after lunch.",
        "The coffee is cold, make a new one.", "That jacket is two sizes too big.",
        "My sister plays the piano on Sundays.", "They sold the house by the lake.",
        "Is the meeting at four or at half past?", "I sent you the file an hour ago.",
        "The music next door is far too loud.", "It rained the whole way home.",
        "We need more light over this table.", "Who took the good scissors?",
        "I would rather walk than take the bus.", "He bobbed his head to the radio.",
        "The shop on the corner is closed today.", "Put the box on the shelf, please.")


def names():
    return sorted(p.stem.replace("_", " ") for p in ACTS.glob("*.py"))


def words(text):
    """The words alone; a name written as one word or as two is the same name."""
    return " " + " ".join(re.findall(r"[a-z0-9]+", text.lower())) + " "


def has(name, text):
    joined = name.replace(" ", "")
    return f" {name} " in words(text) or f" {joined} " in words(text)


def said(text, known):
    """The names said in `text`: a name inside a longer one that is said there too isn't one of its own."""
    found = [n for n in known if has(n, text)]
    return {n for n in found if not any(n != other and f" {n} " in f" {other} " for other in found)}


def score(lines, heard, known):
    """(lines that say a name, those written with it, the lines with a name nobody said, the names lost)."""
    asked = got = 0
    wrong, lost = [], []
    for line in lines:
        meant, wrote = said(line["text"], known), said(heard[line["file"]], known)
        asked += len(meant)
        got += len(meant & wrote)
        lost += sorted(meant - wrote)
        # Part of a longer name that was said is no name nobody said.
        extra = {n for n in wrote - meant if not has(n, line["text"])}
        if extra:
            wrong += sorted(extra)
    return asked, got, wrong, lost


def make(folder):
    folder.mkdir(parents=True)
    lines = [(ask.format(n), "act") for n in names() for ask in ASKS] + [(t, "room") for t in ROOM]
    with open(folder / "manifest.tsv", "w", encoding="utf-8") as out:
        table = csv.writer(out, delimiter="\t", lineterminator="\n")
        table.writerow(("file", "voice", "kind", "text", "speech_end_s"))
        for i, (text, kind) in enumerate(lines):
            voice, name = VOICES[i % len(VOICES)], f"{i:03}.wav"
            subprocess.run(["say", "-v", voice, "-o", str(folder / name), "--file-format=WAVE",
                            "--data-format=LEI16@16000", text], check=True)
            with wave.open(str(folder / name)) as clip:
                seconds = clip.getnframes() / clip.getframerate()
            table.writerow((name, voice, kind, text, f"{seconds:.2f}"))
    print(f"{len(lines)} clips in {folder}")


def main(args):
    if args[:1] == ["make"] and len(args) == 2:
        make(Path(args[1]))
    elif args == ["terms"]:
        print(" ".join(f"--keyterm '{n}'" for n in ["Lamp", *names()]))
    elif args[:1] == ["score"] and len(args) == 4:
        lines = stt_common.manifest(args[1])
        for side, file in zip(("without", "with"), args[2:]):
            with open(file, encoding="utf-8") as f:
                heard = {row["file"]: row["hyp"] for row in csv.DictReader(f, delimiter="\t")}
            asked, got, wrong, lost = score([x for x in lines if x["file"] in heard], heard, names())
            print(f"{side}: {got} of {asked} names written; a name nobody said {len(wrong)} times")
            print(f"  lost: {', '.join(lost) or 'none'}\n  nobody said: {', '.join(wrong) or 'none'}")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
