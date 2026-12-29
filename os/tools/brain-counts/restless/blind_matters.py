#!/usr/bin/env python3
"""Blind sample for #13080, 28 Dec, over Mirror's row a (ffc70de73a).

python3 -IB blind_matters.py RECORD
python3 -IB blind_matters.py --visits RECORD  # same numbers, opening check only
python3 -IB blind_matters.py --holder RECORD   # private terminal only
python3 -IB blind_matters.py --key RECORD      # only after grading

No model. Default output has no wishes, words, reasons, times of day or ids.
On the record holder only, read --holder locally and give the reader a short
anonymous paraphrase per number. Leave out names, quotes, private details,
decisions and what happened next. Mark sensitive or unclear cases unknown.
Keep the same files in the same order. No case is replaced.
"""
import argparse
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a_word_in as mirror

REASONS = mirror.TOLD | {"others_are_talking", "on_a_call", "held", "their_turn",
           "withdrawn", "user_interrupted", "superseded"}


def read(files):
    paths = []
    for path in files:
        if path.is_dir():
            paths.extend(p for p in sorted(path.iterdir()) if ".jsonl" in p.name
                         and not p.name.startswith("day."))
        else:
            paths.append(path)
    rows = mirror.rows(paths)
    facts = {}
    for at, topic, b in rows:
        if topic == "world/state":
            people = b.get("people") or []
            near = sum(bool(p.get("near")) for p in people)
            facing = sum(bool(p.get("facing")) for p in people)
            count = b.get("people_in_view", len(people))
            visible = count if type(count) is int and count >= 0 else "unknown"
            facts.setdefault(at, f"in view {visible}, near {near}, facing {facing}")
    return rows, facts


def sample(rows):
    # Same denominator as Mirror's a, including disputed "already said"
    # cases. The lamp's own reason must not decide who reaches the reader.
    eligible = [m for m in mirror.matters(rows)
                if m["room"] and not m["turned"] and not m["before"]]
    missed = [m for m in eligible if not m["heard"]]
    if (len(eligible), len(missed)) != (67, 64):
        raise ValueError("expected 67 openings, 64 unheard on 28 Dec")
    return random.Random(13080).sample(missed, 20)


def check_openings(rows, chosen):
    """Apply the visit boundary from e339949edd to the historical openings.

    A wish before anyone arrived belongs to the first visit. A later visit
    cannot rescue it. Do not replace, move or renumber a rejected opening.
    """
    states = []
    for at, topic, body in rows:
        if topic == "world/state":
            here = body.get("here") or {}
            visit = here.get("since_us") if here.get("someone") else None
            states.append((at, visit, (body.get("signals") or {}).get("in_need_us")))
    for n, matter in enumerate(chosen, 1):
        first, opening = matter["first"], matter["room"]
        mine = matter["visit"]
        status = "visit unknown"
        for at, visit, need in states:
            if at > opening:
                break
            if at < first and at != opening:
                continue
            if mine is None:
                mine = visit
            if visit is not None and visit != mine:
                status = "set aside: next visit"
                break
            if at == opening:
                if need:
                    status = "set aside: in need"
                elif visit is not None:
                    status = "same visit"
                break
        print(f"{n:02d}  {status}")


def render(rows, facts, mode):
    chosen = sample(rows)
    if mode == "visits":
        return check_openings(rows, chosen)
    asks = {}
    for at, topic, body in rows:
        if topic == "act/request":
            asks.setdefault(body["id"], (at, body))
    for n, m in enumerate(chosen, 1):
        if mode == "key":
            print(n, m["why"] if m["why"] in REASONS else "other")
            continue
        # Only what had been chosen by the time the first opening came.
        # A request between looks can use the preceding state in Mirror.
        opening = max(m["room"], m["first"])
        at, body = max((asks[key] for key in sorted(m["asks"])
                        if asks[key][0] <= opening), key=lambda item: item[0])
        age = (opening - at) / 1000
        line = f"{n:02d}  {age:.1f} s  {facts[m['room']]}"
        if mode == "holder":
            text = None if body.get("withheld") is not None else body["action"].get("what")
            # JSON escaping keeps control codes out of the terminal.
            line += "  " + json.dumps(text or "[unknown]", ensure_ascii=True)
        print(line)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--holder", action="store_true")
    mode.add_argument("--visits", action="store_true")
    mode.add_argument("--key", action="store_true")
    parser.add_argument("files", type=Path, nargs="+")
    args = parser.parse_args()
    if args.holder and not sys.stdout.isatty():
        parser.error("--holder needs a private terminal. Never send it to count prints.")
    try:
        view = "holder" if args.holder else "key" if args.key else "blind"
        render(*read(args.files), "visits" if args.visits else view)
    except (OSError, ValueError, TypeError, AttributeError, KeyError):
        sys.exit("Cannot reproduce 67 openings with 64 unheard. Check the 28 Dec recording and topics.")


if __name__ == "__main__":
    main()
