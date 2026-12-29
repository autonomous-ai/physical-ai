#!/usr/bin/env python3
"""How often would `talks_on.md` be asked on a day's record: lines behind an answer of the lamp's, nobody's words in between.

  asked_when.py BUS.jsonl.gz [words]    prints counts and clocks; `words` prints what was said too, for this Mac only. No model, under a minute."""
import collections
import json
import subprocess
import sys
import time

ENTRIES, JUDGED = {}, {}
feed = subprocess.Popen(["/bin/sh", "-c", 'gzcat "$0" | LC_ALL=C grep -E \'"kind": ?"(heard|judged|said)"\'', sys.argv[1]], stdout=subprocess.PIPE, text=True)
for row in feed.stdout:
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
for at, one in every:
    if one["kind"] == "said":
        last = one
        continue
    words = one["heard"].get("words")
    judged = JUDGED.get(one["ref"]) or {}
    called = judged.get("judged") or one["heard"].get("called") or {}
    if not words or judged.get("said_to") in ("own", "nobody"):
        continue
    said = last and last["said"]
    if said and one["since_us"] >= last["at_us"]:
        answered = ENTRIES.get(("heard", said.get("answers")))
        kind = "behind an answer" if answered and said["text"] and not said.get("cut") and not said.get("ended") else "behind other words"
        if kind == "behind an answer" and said["text"].rstrip().endswith("?"):
            kind = "behind an answer that asks"
        by = "name" if called.get("why") == "name" else "for the lamp" if called.get("open") else str(judged.get("said_to") or "not known")
        ago = (one["at_us"] - last["at_us"]) / 1e6
        found[kind, by] += 1
        if kind != "behind other words" and by not in ("name", "for the lamp"):
            found["ago", "under 20 s" if ago < 20 else "under 60 s" if ago < 60 else "later"] += 1
            print(time.strftime("%H:%M:%S", time.localtime(at / 1000)), kind, by, f"{ago:.0f} s",
                  *(repr(text) for text in (answered[1]["heard"].get("words"), said["text"], words) if "words" in sys.argv[2:]))
    last = None
for key, many in sorted(found.items()):
    print(*key, many)
