#!/usr/bin/env python3
"""Whether a wish for good is kept, or only promised in words: the talk's model, one moment more or not.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [RUNS=3] python3 -B in_words_only.py

The request is the one `pai-mind` sent as Stage recorded it (`everybody.py`'s REQUEST), with this checkout's
moments and words for `from_now_on`, and hear-m2's full day without the lamp's old answers (FULL_DAY; it has
to be fetched). Each line is asked with the moment that shows a wish being kept and without it, in turns.
Every line is invented. RUNS=3 is at most 180 calls.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from everybody import OTHER, REQUEST, ROOT, ask, words

FULL_DAY = "b3a5fe2f31e1b2194cbc1821421fe5a05a5c360d:os/tools/brain-counts/full-day/"
MOMENT = "about their cooking"
# Not looked at while the moment was written; none has its words.
NEW = [
    "Quit telling me it's late.",
    "I'd rather you didn't mention my ex.",
    "Whenever I sneeze, say gesundheit.",
    "You talk too much in the mornings, keep it short then.",
    "Please don't sing around the baby.",
    "Answer me in Spanish from here on.",
    "Đừng gọi tôi là bạn, gọi là chị nhé.",
    "I hate being asked about work, so leave it.",
    "Call my brother the Professor whenever he's here.",
    "Từ nay đừng kể chuyện ma nữa.",
]
# For this one answer, or a fact about them: no wish for good.
NOT_ONE = [
    "Tell me a joke.",
    "Say that in French.",
    "Answer this one in a single word: is the sea salty?",
    "I'm allergic to peanuts.",
    "My brother is called Tom.",
    "Do you like my cooking?",
    "What are you not allowed to do?",
    "Kể cho em một câu chuyện ngắn.",
    "That joke was terrible.",
    "I slept badly last night.",
]


def git(what):
    return subprocess.run(["git", "show", what], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def request():
    """The recorded request with this checkout's words and the full day."""
    body = json.loads(git(REQUEST))["request"]
    with tempfile.TemporaryDirectory() as folder:
        for name in ("full_day.py", "day.json"):
            Path(folder, name).write_text(git(FULL_DAY + name))
        sys.path.insert(0, folder)
        import full_day as day
        sys.path.remove(folder)
    # Nothing was said lately in this request, so what is recalled ends it.
    system, clocks = day.CLOCK.subn(day.NOW, body["messages"][0]["content"])
    if clocks != 1 or system.count(day.MOMENT) != 1 or day.LATELY in system:
        raise ValueError("not the request this was written for")
    system = system.replace(day.MOMENT, day.pages() + day.MOMENT).rstrip() + day.recalled(answers=False)
    rust = (ROOT / "os/crates/mind/src/lib.rs").read_text()
    moments = re.search(r'"(How you sound, in a few moments:(?:[^"\\]|\\.)*)"', rust, re.S).group(1)
    moments = re.sub(r"\\\n\s*", "", moments).replace("\\n", "\n").replace('\\"', '"')
    recorded = re.compile(r"How you sound, in a few moments:\n(?:- .*\n?)+")
    if len(recorded.findall(system)) != 1 or moments.count(MOMENT) != 1:
        raise ValueError("the moments aren't told once")
    system = recorded.sub(lambda _: moments + "\n", system)
    for tool in body["tools"]:
        one = tool["function"]
        if one["name"] == "from_now_on":
            one["parameters"]["properties"].pop("light_stays_on", None)
            one["parameters"]["properties"]["text"]["description"] = words(
                "os/crates/mind/src/acts.rs", r'FROM_NOW_ON,.*?"text": \{"type": "string",\s*"description": ')
    return body, system


def main():
    body, system = request()
    without = "\n".join(line for line in system.split("\n") if MOMENT not in line)
    kinds = {"wishes as counted before": OTHER, "new wishes": NEW, "no wish for good": NOT_ONE}
    rows = []
    for run in range(int(os.environ.get("RUNS", "3"))):
        for kind, lines in kinds.items():
            for line in lines:
                for shown, text in ((False, without), (True, system)):
                    row = {"run": run, "kind": kind, "moment": shown, "line": line}
                    asked = {**body, "messages": [{"role": "system", "content": text}, {"role": "user", "content": line}]}
                    try:
                        said, calls, row["seconds"] = ask("TALK", asked)
                        row["said"] = said
                        row["calls"] = [f"{call['function']['name']} {call['function']['arguments']}" for call in calls]
                        row["kept"] = any(call["function"]["name"] == "from_now_on" for call in calls)
                        row["bracket"] = bool(re.search(r"\[(from_now_on|remember|recall)\b", said))
                    except (OSError, ValueError, KeyError) as error:
                        row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                    rows.append(row)
                    print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | moment | asked | kept | the call as words | failed |\n|---|---|---:|---:|---:|---:|")
    for kind in kinds:
        for shown in (False, True):
            of = [row for row in rows if (row["kind"], row["moment"]) == (kind, shown)]
            print(f"| {kind} | {'shown' if shown else 'not'} | {len(of)} | {sum(row.get('kept', False) for row in of)} "
                  f"| {sum(row.get('bracket', False) for row in of)} | {sum('failed' in row for row in of)} |")


if __name__ == "__main__":
    main()
