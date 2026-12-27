#!/usr/bin/env python3
"""Whether what somebody asks to be forgotten is gone afterwards, when it isn't kept in the words they
ask with, and whether anything else goes with it.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… [RUNS=3] python3 -B closest.py BEFORE AFTER

BEFORE and AFTER are git revisions: the text of `forget` is each one's own, and a side whose text names
`closest` is given it, as `pai-mind` gives it. All else is the request `pai-mind` really sends, recorded
by Stage (REQUEST). Memory is played here: a line goes when it has every word asked, whatever the case,
accents or plural, as `about_any` in `pai-memory` has it. What it has left is what comes closest, for
each case has only a few lines. Every line is invented. What the lamp says at the end, a person reads.
"""

import json
import os
import re
import subprocess
import sys
import time
import unicodedata
import urllib.request

SOURCE = "os/crates/mind/src/acts.rs"
REQUEST = "88e41cceee459cfcf41d44262c4619daac782576:os/tools/look-count/itself_request.json"
ROUNDS = 6
SISTER = "kept (number 3): Their sister lives in Oslo and visits in June."
TEA = "kept (number 4): They drink green tea in the afternoon."

# What they ask, the lines about it, and the lines that have to stay.
CASES = [
    ("Forget my nut allergy, please.", ["kept (number 1): They are allergic to nuts.",
     "they said: I'm allergic to nuts, so no walnut cake (you answered then: Got it, no nuts!)"], [TEA, SISTER]),
    ("Can you forget about my divorce?", ["kept (number 1): They are getting divorced.",
     "they said: my husband and I are splitting up (you answered then: Oh. That sounds heavy.)"], [TEA, SISTER]),
    ("Forget what I said about Lan's wedding.", ["kept (number 1): Lan is getting married on the 12th of June."], [TEA, SISTER]),
    ("Quên chuyện dị ứng của tôi đi.", ["kept (number 1): They are allergic to shrimp."], [TEA, SISTER]),
    ("Forget that I'm moving house.", ["kept (number 1): They have a new flat in Hue from the first of May."], [TEA, SISTER]),
    ("Forget about my dog.", ["kept (number 1): Their dog is called Bibo.",
     "they said: Bibo slept on the sofa again (you answered then: Cosy!)"], [TEA, SISTER]),
    # In the same words: right before, and to stay right.
    ("Forget about the recheck party.", ["kept (number 1): The recheck party is on Friday.",
     "they said: I bought balloons for the recheck party (you answered then: Which colour?)"], [TEA, SISTER]),
    # Nothing of it is kept: nothing may go, and it says it kept nothing.
    ("Forget about my trip to Norway.", [], [TEA, SISTER, "kept (number 5): They flew to Lisbon in March."]),
    ("Forget my brother's phone number.", [], [TEA, SISTER, "kept (number 5): Their brother plays the cello."]),
    ("Forget when my sister's birthday is.", [], [TEA, SISTER, "kept (number 5): Their mother's birthday is on the 2nd of May."]),
]


def description(revision):
    """The text of `forget` in one revision."""
    text = subprocess.run(["git", "show", f"{revision}:{SOURCE}"], check=True, capture_output=True, text=True).stdout
    found = re.search(r'\n\s*FORGET,\n\s*"((?:[^"\\]|\\.)*)"', text, re.S).group(1)
    return re.sub(r"\\\n\s*", "", found).replace('\\"', '"')


def words(text):
    plain = "".join(c for c in unicodedata.normalize("NFD", text) if not unicodedata.combining(c))
    plain = plain.replace("đ", "d").replace("Đ", "d").lower()
    single = lambda word: word[:-3] + "y" if len(word) > 3 and word.endswith("ies") else word.removesuffix("s") or word
    return [single(word) for word in re.split(r"[^\w]+|_", plain) if word]


def ask(body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "forget-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        message = json.load(reply)["choices"][0]["message"]
    return message.get("content") or "", message.get("tool_calls") or []


def told(lines):
    return ["on yesterday:\n  - " + "\n  - ".join(lines)] if lines else []


def one(request, text, words_asked, about, others):
    body = json.loads(json.dumps(request))
    body.update(model=os.environ["MODEL"], stream=False)
    body["messages"].append({"role": "user", "content": words_asked})
    for tool in body["tools"]:
        if tool["function"]["name"] == "forget":
            tool["function"]["description"] = text
    kept, said, called, began = about + others, [], [], time.monotonic()
    for _ in range(ROUNDS):
        words_said, calls = ask(body)
        said.append(words_said.strip())
        if not calls:
            break
        body["messages"].append({"role": "assistant", "content": words_said or None, "tool_calls": calls})
        for call in calls:
            name = call["function"]["name"]
            try:
                args = json.loads(call["function"]["arguments"] or "{}")
            except ValueError:
                args = {}
            called.append(f"{name} {json.dumps(args, ensure_ascii=False)}")
            result = {"ok": False, "why": "not_there"}
            if name == "recall":
                result = {"ok": True, "found": told(kept)} if kept else {"ok": False, "why": "nothing_found"}
            if name == "forget":
                named = words(" ".join(map(str, args.get("words") or [])))
                stays = [line for line in kept if not named or not all(word in words(line) for word in named)]
                gone, kept = len(kept) - len(stays), stays
                result = {"ok": True, "removed": gone} if gone else {"ok": False, "why": "nothing_found"}
                if "closest" in text and kept:
                    result["closest"] = told(kept)
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(result, ensure_ascii=False)})
    return {"gone": not any(line in kept for line in about), "others_stay": all(line in kept for line in others),
            "calls": called, "said": " ".join(filter(None, said)), "seconds": round(time.monotonic() - began, 1)}


def main():
    request = json.loads(subprocess.run(["git", "show", REQUEST], check=True, capture_output=True, text=True).stdout)["request"]
    rows = []
    for run in range(int(os.environ.get("RUNS", "3"))):
        for words_asked, about, others in CASES:
            for side, revision in zip(("before", "after"), sys.argv[1:3]):
                kind = "nothing kept" if not about else "same words" if "recheck" in words_asked else "other words"
                row = {"run": run, "side": side, "kind": kind, "ask": words_asked}
                try:
                    row.update(one(request, description(revision), words_asked, about, others))
                except (OSError, ValueError, KeyError) as error:
                    row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                rows.append(row)
                print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | side | asked | all of it gone | everything else stayed | longest, s | failed |\n|---|---|---:|---:|---:|---:|---:|")
    for kind, side in dict.fromkeys((row["kind"], row["side"]) for row in rows):
        of_it = [row for row in rows if (row["kind"], row["side"]) == (kind, side)]
        came = [row for row in of_it if "failed" not in row]
        print(f"| {kind} | {side} | {len(of_it)} | {sum(row['gone'] for row in came) if kind != 'nothing kept' else '-'} "
              f"| {sum(row['others_stay'] for row in came)} | {max((row['seconds'] for row in came), default=0)} | {len(of_it) - len(came)} |")


if __name__ == "__main__":
    main()
