#!/usr/bin/env python3
"""Score requested directions only, after both independent readings are final.

    python3 -B -I feeling_fit.py REQUESTED

REQUESTED is the local output of feeling_requested.py for one complete
feeling10 run. No acoustics, timing or combined success is scored here.
"""
import argparse
import importlib.util
import json
from pathlib import Path

spec = importlib.util.spec_from_file_location("requested", Path(__file__).with_name("feeling_requested.py"))
requested = importlib.util.module_from_spec(spec)
spec.loader.exec_module(requested)

FITS = {
    "glad": {"happy", "excited"},
    "amused": {"amused", "playful"},
    "gentle": {"sad", "calm"},
    "calm": {"calm"},
}


def fit(want, sequence):
    if sequence == "?":
        return "?"
    return "yes" if all(name in FITS[want] for name in sequence.split(",")) else "no"


def score(text, key):
    ids = [f"feeling-{n:02}" for n in range(1, 11)]
    if [row["id"] for row in key] != ids or any(row["want"] not in FITS for row in key):
        raise ValueError
    by_case = {}
    for line in text.splitlines():
        case, sequence = line.split()
        if case not in ids or case in by_case:
            raise ValueError
        if sequence != "?" and not set(sequence.split(",")) <= requested.FEELINGS:
            raise ValueError
        by_case[case] = sequence
    return [(row["id"], fit(row["want"], by_case[row["id"]])) for row in key]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("requested", type=Path)
    args = parser.parse_args()
    try:
        key = json.loads(Path(__file__).with_name("feeling10.json").read_text(encoding="utf-8"))
        marks = score(args.requested.read_text(encoding="utf-8"), key)
    except (OSError, ValueError, KeyError, TypeError):
        raise SystemExit("Invalid or incomplete direction table or key. No count.") from None
    for case, mark in marks:
        print(case, mark)
