#!/usr/bin/env python3
"""Three ways to say where work is to be done, on the same nineteen lines: which one sends it to the right computer?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B forms.py

- `list`: today's. `on` is one of the computers there are, and may be left out.
- `as said`: 1447f149b3. No list, the name as they said it, and "" for none. pai-tasks takes only the very same name.
- `list, and two words`: today's list, with "another" for a computer that isn't on it and "not said" for none; never left out.

Ten lines name one of two computers, two name one that isn't there, two mean one and don't say which. Four are said by
somebody with a single computer, by no name of it ("my laptop"): the everyday case. One means none. 57 calls, one after
the other; the request, the limits and EXTRA are which.py's. Every line is invented.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import which  # noqa: E402

AS_SAID = "1447f149b37f12737ba02b56ac20857a2d4de25d"
TWO, ONE = ["Studio", "Mac"], ["Desk"]
# Beside asks.jsonl's: whose computers, the words, and the computer it is to go to. "another" is one that isn't there.
MORE = [
    ("X01", TWO, "Ask my travel Mac where the boarding pass is.", "another"),
    ("X02", TWO, "Open the seating plan on my sister's laptop.", "another"),
    ("S01", ONE, "Find the rental contract on my laptop.", "Desk"),
    ("S02", ONE, "Can you open the weather page on my computer?", "Desk"),
    ("S03", ONE, "Look on my Mac for the photo of the bike.", "Desk"),
    ("S04", ONE, "Put the recipe on my screen, please.", "Desk"),
]


def at(commit, starts):
    """which.said, of another commit's tasks.rs."""
    text = subprocess.run(["git", "show", f"{commit}:{which.TASKS}"], cwd=which.Path(__file__).resolve().parents[4],
                          check=True, capture_output=True, text=True).stdout
    found = which.re.search(starts + r'"((?:[^"\\]|\\.)*)"', text, which.re.S)
    return which.re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"')


def start(form, places):
    function = which.start(places)
    on = function["parameters"]["properties"]["on"]
    if form == "list":
        return function
    function["parameters"]["required"] = ["task", "on"]
    if form == "as said":
        on["examples"] = on.pop("enum")
        on["description"] = which.told(at(AS_SAID, r"let description = format!\(\s*"), places)
        return function
    today = " Else only when they said where this work is to be done, \"robot\" for yourself. Leave it out otherwise."
    assert today in on["description"], "today's words are others now"
    on["enum"] += ["another", "not said"]
    on["description"] = on["description"].replace(today, (
        " \"another\" when they name a computer that is none of these. \"robot\" when they want it done by yourself, and "
        "\"not said\" when they said nothing of where."))
    return function


def lands(on, places):
    """The computer pai-tasks finds by `on` (`computer_for`), or what `on` was."""
    for place in places:
        if on.lower() == place.lower() or on.lower().endswith(f" on {place}".lower()):
            return place
    return on or "not said"


def right(row):
    """None: to be read."""
    if row["right"] is None or row["went"] == "no work":
        return None
    if row["right"] == "another":
        return row["went"] not in (*row["places"], "left out", "not said", "robot")
    if row["right"] == "robot":
        return row["went"] in ("robot", "left out", "not said")
    return row["went"] == row["right"]


def main():
    lines = [json.loads(line) for line in (Path(__file__).parent / "asks.jsonl").read_text().splitlines()]
    lines = [(one["id"], TWO, one["words"], one["on"]) for one in lines if one["id"] != "U04"] + MORE
    rows, stopped = [], None
    for name, places, words, target in lines:
        for form in ("list", "as said", "list, and two words"):
            body = which.asked(words, True)
            body["tools"] = [tool for tool in body["tools"] if tool["function"]["name"] != "start_agent_task"]
            body["tools"].append({"type": "function", "function": start(form, places)})
            body["max_tokens"] = 400
            body.update(json.loads(os.environ.get("EXTRA", "{}")))
            began = time.monotonic()
            try:
                message = which.ask(body)
                on = which.went(message)
            except (OSError, ValueError, KeyError) as error:
                stopped = f"{name}, {form}: {type(error).__name__} {getattr(error, 'code', '')}".strip()
                break
            row = {"id": name, "form": form, "places": places, "words": words, "right": target, "on": on,
                   "went": on if on in ("left out", "no work") else lands(on, places),
                   "answer": (message.get("content") or "").strip(), "seconds": round(time.monotonic() - began, 1)}
            rows.append({**row, "is_right": right(row)})
            print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
        if stopped:
            break
    print("\n| right, of those that can be told by themselves | " + " | ".join(("one of two, named", "one that isn't there", "their only one", "none meant", "to be read"))
          + " |\n|---|---:|---:|---:|---:|---:|")
    for form in ("list", "as said", "list, and two words"):
        some = [row for row in rows if row["form"] == form]
        cells = []
        for kind in ("N", "X", "S", "U03"):
            told = [row["is_right"] for row in some if row["id"].startswith(kind) and row["is_right"] is not None]
            cells.append(f"{sum(told)} of {len(told)}")
        print(f"| {form} | " + " | ".join(cells) + f" | {sum(row['is_right'] is None for row in some)} |")
    if stopped:
        print(f"\nStopped at {stopped}")
    print("\nUsed: " + ", ".join(f"{name} {count}" for name, count in which.USED.items()))


if __name__ == "__main__":
    main()
