#!/usr/bin/env python3
"""Writes `hear/heard/meaning.json`: for each question the day's lines in the order of their meaning, by the lamp's own small model, so that `a_day_of_talks.py` needs neither the model nor its libraries. Asks nobody.

    python3 -B meaning_order.py MODEL_FOLDER        # as `by_meaning.py`

Of each talk the 30 nearest: a search takes some ten of them."""
import json
import pathlib
import sys

import numpy as np

import a_day_of_talks as A
import asked_later as L
import by_meaning as M

KEPT = 30

if __name__ == "__main__":
    model = M.Model(pathlib.Path(sys.argv[1]))
    (day, where, _), rows = A.the_day(M.HEARD / "lines.jsonl"), L.asked_of(M.HEARD / "questions.jsonl")
    vectors = np.stack([model(words) for _, words in day])
    found = {}
    for row in rows:
        near = vectors @ model(row["question"])
        kept = {int(at) for its in where.values() for at in sorted(its, key=lambda at: -near[at])[:KEPT]}
        found[row["question"]] = sorted(kept, key=lambda at: -near[at])
    (M.HEARD / "meaning.json").write_text("{\n" + ",\n".join(f"{json.dumps(asked)}: {json.dumps(order, separators=(',', ':'))}" for asked, order in found.items()) + "\n}\n", encoding="utf-8")
    print(f"{len(found)} questions written.")
