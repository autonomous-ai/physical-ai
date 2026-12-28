#!/usr/bin/env python3
"""How soon after the settled word that a line was for the lamp is its answer given to `pai-act`? A lamp touched in its sleep (0.470)
wakes by that same word, and until the gate says so an answer is passed over ("shut").

    python3 -B -I gap.py RUN...      a folder with bus.jsonl(.gz), or a file of `pai-bus record`

It prints counts and times: no words, no names."""
import base64, gzip, json, os, sys

WANTED = ("call/verdict", "act/turns", "gate/may_say")


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                topic, at = (one["header"]["topic"], one["header"]["at_unix_ms"]) if "header" in one else (one["t"], one["at"])
                if topic in WANTED:
                    yield at, topic, json.loads(base64.b64decode(one["payload_b64"])) if "header" in one else one["b"]
            except (ValueError, KeyError, TypeError):
                continue


gaps, shut, word = [], 0, None
for name in sys.argv[1:]:
    word = None
    for at, topic, body in sorted(rows(name), key=lambda one: one[0]):
        if topic == "call/verdict":
            if body.get("settled") and body["called"]["open"]:
                word = at
        elif topic == "act/turns" and body.get("kind") == "talk" and word is not None and at - word < 10_000:
            gaps.append(at - word)
            shut += body.get("why") == "shut"
            word = None
gaps.sort()
print(f"{len(gaps)} answers; passed over as shut: {shut}")
if gaps:
    print(f"ms from the settled word: the earliest {gaps[:8]}, the middle {gaps[len(gaps) // 2]}; within 50 ms {sum(one <= 50 for one in gaps)}, within 150 ms {sum(one <= 150 for one in gaps)}")
