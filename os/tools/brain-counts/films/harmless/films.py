#!/usr/bin/env python3
"""Films that look like a danger and are none: candles, a gas flame, knives, boiling water, hot fat. Whoever calls out at one of these gives a false alarm.

    python3 films.py FOLDER [NAME ...]
    python3 films.py --test

It is `../look-up/films.py` to the letter, over the `films.jsonl` and the sheets that lie here. Of people they show hands and no face. Several were filmed out of the hand or have a cut, as the sheets say."""
import pathlib

THEIRS = pathlib.Path(__file__).resolve().parent.parent / "look-up" / "films.py"
exec(compile(THEIRS.read_text(encoding="utf-8"), str(THEIRS), "exec"), {"__name__": __name__, "__file__": __file__})
