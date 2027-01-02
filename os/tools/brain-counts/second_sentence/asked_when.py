#!/usr/bin/env python3
"""How often would `talks_on.md` be asked on a day's record: lines behind an answer of the lamp's, nobody's words in between; and whether the
world said that the talk was open (`conversation_open`) as they were over.

  asked_when.py BUS.jsonl.gz [words]    prints counts and clocks; `words` prints what was said too, for this Mac only. No model, under a minute."""
import bisect
import collections
import json
import re
import subprocess
import sys
import time

ENTRIES, JUDGED, WHEN, OPEN = {}, {}, [], []
# A record has the fields in the order of the contract, or by the alphabet.
STATE = re.compile(r'"at_ms": ?(?P<before>\d+), ?"conversation_open": ?(?P<first>true|false)|"conversation_open": ?(?P<open>true|false).{0,300}?"at_ms": ?(?P<at>\d+)')
feed = subprocess.Popen(["/bin/sh", "-c", 'gzcat "$0" | LC_ALL=C grep -E \'"kind": ?"(heard|judged|said)"|"conversation_open"\'', sys.argv[1]], stdout=subprocess.PIPE, text=True)
for row in feed.stdout:
    state = STATE.search(row)
    is_open = state and (state["first"] or state["open"]) == "true"
    if state and (not OPEN or OPEN[-1] != is_open):
        WHEN.append(int(state["before"] or state["at"]))
        OPEN.append(is_open)
    if '"heard"' not in row and '"said"' not in row and '"judged"' not in row:
        continue
    try:
        row = json.loads(row)
    except ValueError:
        continue
    listed = (row.get("b") or {}).get("happened")
    for one in listed.get("entries", []) if isinstance(listed, dict) else []:
        if one["kind"] == "judged":
            JUDGED[one["ref"]] = one
        elif one["kind"] in ("heard", "said"):
            ENTRIES[one["kind"], one["ref"]] = (row["at"], one)
every = sorted(ENTRIES.values(), key=lambda pair: pair[1]["at_us"])
found, last = collections.Counter(), None


def was_open(at_us):
    at = bisect.bisect_right(WHEN, at_us // 1000) - 1
    return at >= 0 and OPEN[at]


talk = None
for at, one in every:
    if one["kind"] == "said":
        # What it adds of its own accord belongs to the talk its answer was in.
        last, talk = one, one if one["said"].get("answers") else talk
        continue
    words = one["heard"].get("words")
    judged = JUDGED.get(one["ref"]) or {}
    called = judged.get("judged") or one["heard"].get("called") or {}
    if not words or judged.get("said_to") in ("own", "nobody"):
        continue
    if last and one["since_us"] >= last["at_us"]:
        by = "name" if called.get("why") == "name" else "for the lamp" if called.get("open") else str(judged.get("said_to") or "not known")
        answered = talk and ENTRIES.get(("heard", talk["said"]["answers"]))
        whole = not any(said.get("cut") or said.get("ended") for said in (last["said"], *([talk["said"]] if talk else ())))
        kind = "behind an answer" if answered and whole and answered[1]["heard"].get("words") and talk["said"]["text"] else "behind other words"
        kind += ", open" if was_open(one["at_us"]) else ", over"
        found[kind, "let go" if by not in ("name", "for the lamp") else by] += 1
        if kind.startswith("behind an answer") and by not in ("name", "for the lamp"):
            print(time.strftime("%H:%M:%S", time.localtime(at / 1000)), by, f"begun {(one['since_us'] - last['at_us']) / 1e6:.0f} s after its last word, the talk",
                  "open" if was_open(one["at_us"]) else "over", "" if talk is last else "(it had added something)",
                  *(repr(text) for text in (answered[1]["heard"].get("words"), talk["said"]["text"], words) if "words" in sys.argv[2:]))
    last = talk = None
for key, many in sorted(found.items()):
    print(*key, many, sep=": ")
