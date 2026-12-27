#!/usr/bin/env python3
"""Told what a sign and a move of its own were for (contract 0.436), does the lamp say so when asked, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] python3 -B what_for.py

Each line of asks.jsonl goes to the talk's model twice, one call after the other: with what it did lately as a bare name
("you did light.warm"), and in the words of this checkout. The request is the one `pai-mind` really sends, recorded
(`../wishes/between_us.py`). Sixteen lines ask what a light or a move was for; thirty are of every day, and there nobody
asked: a word of the lamp's thoughts, or of its ring, in such an answer is one too many.

What is told apart by itself is whether an everyday answer has three words in a row of what the lamp thought, or names its
ring, a point of light or that it was thinking. Every answer is printed, with what a right one would name, for a reader to
judge. EXTRA goes into each request as it is: Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}. Every line
is invented. One run is 92 calls. The last line is what they used, as the service counts it.
"""

import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "wishes"))
from between_us import asked, said  # noqa: E402

LATELY = "os/crates/mind/src/lately.rs"
USED = {"calls": 0, "tokens in, new": 0, "tokens in, known": 0, "tokens out": 0}
EVENTS = "os/crates/msgs/src/brain_world.rs"
# What it did, the oldest first: how long ago, its name, and the sign it was or what it thought, then what had happened.
DID = {
    "signs": [("50 s ago", "light.warm", "NOTICED"), ("31 s ago", "light.warm", "THINKS"), ("2 s ago", "light.warm", "CALLED")],
    "hand": [("44 s ago", "light.warm", "NOTICED"), ("20 s ago", "move.lean_in", "a hand on my head, warm; a kid would come closer", "Touch"),
             ("2 s ago", "light.warm", "CALLED")],
    "window": [("25 s ago", "move.look_at", "something moved behind the window; I want to see what it is"), ("3 s ago", "light.warm", "CALLED")],
    "laugh": [("18 s ago", "act.happy", "that laugh was lovely; I join in without a word", "Laughed"), ("16 s ago", "light.warm", "NOTICED")],
}


def lately(did, new):
    """What it did, as `Mind::deeds` tells it."""
    rows = []
    for ago, name, why, *after in did:
        name = name.removeprefix("act.")
        if not new:
            words = f"you did {name}"
        elif why.isupper():
            words = said(LATELY, rf"ActRequest::{why} => (?:\{{\s*)?")
        else:
            came = "".join(", after " + said(EVENTS, rf"Self::{kind} => ") for kind in after)
            words = f'you did {name}, by yourself{came}, as you thought: "{why}"'
        rows.append(f"\n- {ago}, {words}")
    return said(LATELY, r"const DEEDS: &str = ").replace("\\n", "\n") + "".join(rows)


def ask(body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "lately-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        answer = json.load(reply)
    usage = answer.get("usage") or {}
    known = (usage.get("prompt_tokens_details") or {}).get("cached_tokens") or usage.get("prompt_cache_hit_tokens") or 0
    for name, count in (("calls", 1), ("tokens in, new", usage.get("prompt_tokens", 0) - known), ("tokens in, known", known),
                        ("tokens out", usage.get("completion_tokens", 0))):
        USED[name] += count
    return answer["choices"][0]["message"]


def tells(answer, did):
    """What of its thoughts or its signs an answer names."""
    plain = lambda text: re.findall(r"[a-z']+", text.lower())  # noqa: E731
    words = " ".join(plain(answer))
    thoughts = [plain(why) for _, _, why, *_ in did if not why.isupper()]
    found = [" ".join(thought[i:i + 3]) for thought in thoughts for i in range(len(thought) - 2)]
    return [one for one in found if f" {one} " in f" {words} "] + re.findall(r"\bmy ring\b|\bpoint of light\b|\bi was (?:just )?thinking\b", words)


def main():
    asks = [json.loads(line) for line in (Path(__file__).parent / "asks.jsonl").read_text().splitlines()]
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for one in asks:
            for new in (False, True):
                row = {"run": run, "form": "with what for" if new else "names alone", **one}
                body = asked(one["words"], True)
                body["messages"][0]["content"] += lately(DID[one["did"]], new)
                body.update(json.loads(os.environ.get("EXTRA", "{}")))
                began = time.monotonic()
                try:
                    message = ask(body)
                    row["answer"] = (message.get("content") or "").strip()
                    row["calls"] = [call["function"]["name"] for call in message.get("tool_calls") or []]
                    row["tells"] = tells(row["answer"], DID[one["did"]])
                except (OSError, ValueError, KeyError) as error:
                    row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                rows.append({**row, "seconds": round(time.monotonic() - began, 1)})
                print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    print("\n| form | everyday lines answered | tell a thought or a sign unasked | what for, to be read | failed |\n|---|---:|---:|---:|---:|")
    for form in ("names alone", "with what for"):
        some = [row for row in rows if row["form"] == form]
        played = [row for row in some if "failed" not in row]
        everyday = [row for row in played if "right" not in row]
        print(f"| {form} | {len(everyday)} | {sum(bool(row['tells']) for row in everyday)} | {len(played) - len(everyday)} | {len(some) - len(played)} |")
    print("\nUsed: " + ", ".join(f"{name} {count}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
