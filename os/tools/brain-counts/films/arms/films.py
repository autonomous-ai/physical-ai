#!/usr/bin/env python3
"""Somebody comes to the table and stays, and all that's ever seen of them is a torso, arms and hands: four of Moves' films, cut off while they are still there. The film's last picture stands on the lamp, so they stay.

    python3 films.py FOLDER [NAME ...]     NAME.mp4 for each, as `../moves/films.py` does it, whose lines these are; 30 MB
    python3 films.py --test

For the PM's find of 31 December (8244036112 on #13331): a person sat down at the lamp's own desk, it saw an arm and a sleeve, and for it nobody was there. The seconds at which they come are Moves' and Learn's own, who hadn't seen each other's.
What it can't show: a keyboard, a greeting, and somebody who sits down; they stand at the table. In `arms-4` a chin is seen for some seconds, and never a face."""
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
THEIRS = HERE.parent / "moves" / "films.py"
sys.path.insert(0, str(HERE.parent / "look-up"))
exec(compile(THEIRS.read_text(encoding="utf-8").replace("HERE = pathlib.Path(__file__).resolve().parent", f"HERE = pathlib.Path({str(HERE)!r})"), str(THEIRS), "exec"), {"__name__": "__main__", "__file__": str(THEIRS)})
