"""Count reviewed errors against the original lines. Never infer speech errors from ASR alone."""
from collections import Counter
import csv
from pathlib import Path
import sys


def read(path):
    with path.open(encoding="utf-8") as f:
        return list(csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE))


def score(path):
    lines = read(Path(__file__).with_name("lines.tsv"))
    reviews = read(path)
    if len(reviews) != len(lines) or len(lines) != 80:
        raise ValueError("Need exactly 80 lines and 80 reviews")
    totals = {}
    for (i, kind, text), (number, transcript, count, reason) in zip(lines, reviews, strict=True):
        if i != number or not transcript or not reason or not count.isdecimal():
            raise ValueError(f"Check review for {i}")
        for k in (kind, "all"):
            totals.setdefault(k, Counter()).update(
                clips=1, right=int(int(count) == 0), errors=int(count), words=len(text.split()))
    for k, row in totals.items():
        passed = "pass" if row["errors"] * 200 <= row["words"] else "miss"
        print(f"{k}: {row['right']}/{row['clips']} lines clean, "
              f"{row['errors']}/{row['words']} wrong words, {passed}")


if __name__ == "__main__":
    score(Path(sys.argv[1]))
