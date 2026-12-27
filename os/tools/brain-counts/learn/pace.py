"""A question for the model only, never a clock for a lamp. #13006, 8130233252.

python3 -B pace.py --check                   inspect the ten summaries offline
python3 -B pace.py --run                     one Qwen call for each summary
python3 -B pace.py --run --selected FILE     add the recorded context for selected scenes

FILE is local JSON mapping scene keys to [run directory, 1-based thought/step number].
Pick the matching step in the recording. Only its trigger and the time and focus
of the preceding step can reach the question. No recorded words, images or IDs.
A row without a selection is labelled summary. Do not pool these with replay.
"""
import argparse
import gzip
import json
import math
from pathlib import Path
import re

from page_fact import completion, opening


# Conditions from the PM's ten descriptions, without any suggested delays.
SCENES = {
    "empty": "It is 1:52 AM. Nobody is here. The room is quiet and looks just as it did before.",
    "typing": "One person sits at the desk. They are still typing, facing the screen.",
    "talk": "A conversation with you is under way. They have just given you their side and await yours.",
    "open": "They asked you a question. They are looking at you. You still owe them an answer.",
    "riddle": "You are playing riddles together. They just guessed and are waiting to hear if they got it.",
    "skill": "They are busy. The next occasion for the break skill is in four minutes.",
    "timer": "A timer is running. One minute remains. The timer will ring on its own.",
    "sound": "You just heard a sudden sound. You have not yet seen what made it.",
    "left": "The only person here has just left. The chair is empty.",
    "asleep": "The person beside you is asleep. The room is quiet and dark.",
}
FIELD = ("again in: ... (seconds until you want your next thought if nothing happens, "
         "a number, with 0 meaning right away. An event starts a thought as soon as it happens.)")


def selected(path, index):
    """Read two adjacent published steps and return only typed, non-text observations."""
    if path.is_dir():
        path = path / "bus.jsonl"
        if not path.exists():
            path = path.with_suffix(".jsonl.gz")
    reader = gzip.open if path.suffix == ".gz" else open
    prior = None
    with reader(path, "rb") as events:
        for raw in events:
            if b'"thought/step"' not in raw:
                continue
            row = json.loads(raw)
            if row["t"] != "thought/step":
                continue
            step = row["b"]
            index -= 1
            if index:
                prior = step
                continue
            if step.get("withheld") or (prior and prior.get("withheld")):
                raise ValueError("choose a step without withheld context")
            cause = step["cause"]
            if cause not in ("clock", "change"):
                raise ValueError("unknown step trigger")
            context = [f"A new moment ({cause})."]
            if prior:
                elapsed = (int(step["at_us"]) - int(prior["at_us"])) / 1e6
                if elapsed <= 0:
                    raise ValueError("choose adjacent steps from one boot")
                context.append(f"Your preceding recorded step began {elapsed:g} seconds ago.")
                focus = (prior.get("attends") or {}).get("to")
                if focus in ("thing", "person", "nothing"):
                    context.append(f"Your eyes were on {focus}.")
            return "\n".join(context)
    raise ValueError("step not found")


def prompts(picks):
    if set(picks) - SCENES.keys():
        raise ValueError("unknown scene key")
    system = opening().replace("eleven short lines", "twelve short lines")
    anchor = "\nactions:\n- act: ..."
    if system.count(anchor) != 1:
        raise ValueError("record form changed")
    system = system.replace(anchor, "\n" + FIELD + anchor)
    for label, scene in SCENES.items():
        moment = "A new moment."
        if label in picks:
            run, index = picks[label]
            moment = selected(Path(run), index)
        yield label, "record+summary" if label in picks else "summary", [
            {"role": "system", "content": system},
            {"role": "user", "content": moment + "\n" + scene + "\nInclude the again in line in this record."},
        ]


def seconds(text):
    lines = re.findall(r"(?im)^\s*again in\s*:[^\n]*", text)
    if len(lines) != 1:
        return None
    number = re.fullmatch(r"\s*([0-9]+(?:\.[0-9]+)?)\s*(?:s|seconds?)?\.?\s*", lines[0].split(":", 1)[1], re.I)
    if number and math.isfinite(value := float(number[1])):
        return value
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--run", action="store_true")
    parser.add_argument("--selected", type=Path)
    args = parser.parse_args()
    picks = json.loads(args.selected.read_text()) if args.selected else {}
    questions = list(prompts(picks))
    failed = 0
    for label, source, messages in questions:
        if args.check:
            print(label, source, messages[-1]["content"])
            continue
        try:
            result = seconds(completion(messages))
        except (OSError, ValueError, TypeError, IndexError, KeyError):
            result = None
        failed += result is None
        print(label, source, "UNREAD" if result is None else f"{result:g} s", flush=True)
    if args.run:
        print("unread", failed, "of", len(questions))
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
