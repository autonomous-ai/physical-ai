"""Is a line taken by its words alone softer than the one who called the lamp by name before it? Against the last call of the two minutes before.

    softer.py BUS.jsonl.gz      no model, no words. On 28 Dec: false words from afar were 8 dB softer in 8 of 9, played lines in 0 of 37."""
import collections
import gzip
import json
import sys

heard, judged = {}, {}
for line in gzip.open(sys.argv[1], "rt"):
    if '"world/state"' not in line[:80]:
        continue
    for one in ((json.loads(line)["b"].get("happened") or {}).get("entries") or []):
        if one["kind"] == "heard":
            heard[one["ref"]] = one
        elif one["kind"] == "judged":
            judged[one["ref"]] = one
caller, softer, against = None, collections.defaultdict(list), 120_000_000
for one in sorted(heard.values(), key=lambda one: one["at_us"]):
    level = (one["heard"].get("sound") or {}).get("over_room_db")
    if level is None or not one["heard"].get("words"):
        continue
    settled = judged.get(one["ref"]) or {}
    called = settled.get("judged") or one["heard"].get("called") or {}
    if called.get("open") and called.get("why") == "name":
        caller = one["at_us"], level
    elif caller and one["at_us"] - caller[0] <= against:
        softer["taken by its words" if called.get("open") else f"let go: {settled.get('said_to') or 'not known'}"].append(level - caller[1])
for kind, all_of_it in sorted(softer.items()):
    all_of_it.sort()
    middle = all_of_it[len(all_of_it) // 2]
    print(f"{kind}: {len(all_of_it)}, in the middle {middle:+.0f} dB against the caller, 8 dB softer or more {sum(one <= -8 for one in all_of_it)}")
