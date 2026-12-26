#!/usr/bin/env python3
"""Every "stop" in a recording of a lamp's bus: how soon it is still, and how often it takes its own words for one.

    gate_stops.py FOLDER…

FOLDER has one file a topic (`act_request.jsonl`, …), each line with a `header` and `payload_b64`. It reads `act/request`,
`act/progress`, `gate/hold`, `stop/heard`, `hearing/line` and `speaker/played`, and prints times and counts, never a word.

- **stops**: each stop that `pai-gate` asked for. From its sound (`stop/heard`) to the gate's ask, how long before that ask
  the voice had last sounded, and from the ask to the end of all that was under way. `no line`: nobody's line has it.
- **holds**: each time the lamp stood still for a sound like "stop" (`gate/hold`, `maybe_stop`) while it was speaking.
"""
import base64
import json
import sys
import time
from pathlib import Path

LOUD = 0.002  # `speaker/played`'s level, over which something sounds


def read(folder, topic):
    path = Path(folder) / (topic.replace("/", "_") + ".jsonl")
    if not path.exists():
        return
    with path.open() as rows:
        for row in rows:
            try:
                message = json.loads(row)
                yield message["header"], json.loads(base64.b64decode(message["payload_b64"]))
            except (ValueError, KeyError):
                continue  # a topic's declaration, or the last row of a recording cut off


def under_way(progress, at):
    """What had begun and not ended at `at`, with when each ended."""
    begun = {}
    for told, one in progress:
        if told > at:
            break
        if one["status"] == "started":
            begun[one["id"]] = one
        elif one["status"] not in ("accepted", "playing"):
            begun.pop(one["id"], None)
    ends = {}
    for told, one in progress:
        if told >= at and one["id"] in begun and one["status"] not in ("accepted", "started", "playing"):
            ends.setdefault(one["id"], told)
    return [(one["kind"], one["what"], ends[id]) for id, one in begun.items() if id in ends and ends[id] - at < 30_000_000]


def middle(values):
    values = sorted(values)
    return values[len(values) // 2] if values else None


def main():
    for folder in sys.argv[1:]:
        progress = [(h["at_us"], b) for h, b in read(folder, "act/progress")]
        heard = [(b.get("word_us") or h["at_us"] - 1000 * b.get("ago_ms", 0), h["at_us"]) for h, b in read(folder, "stop/heard")]
        lines = {b["line"] for _, b in read(folder, "hearing/line") if b.get("words")}
        played = [(b["start_us"], b["end_us"]) for _, b in read(folder, "speaker/played") if (b.get("level") or 0) > LOUD]
        print(Path(folder).name)
        for header, ask in read(folder, "act/request"):
            if header["source"] != "gate" or "stop" not in str(ask.get("action")):
                continue
            at = header["at_us"]
            sounds = [word for word, told in heard if ask["said_us"] - 6_000_000 < told <= at]
            voice = [end for start, end in played if at - 8_000_000 < start < at + 2_000_000]
            still = ["%s %s %+d ms" % (kind, what, (end - at) / 1000) for kind, what, end in under_way(progress, at)]
            print("  stop %s  %s  sound to ask: %s ms  voice silent %s ms before the ask  under way: %s" % (
                time.strftime("%H:%M:%S", time.localtime(header["at_unix_ms"] / 1000)),
                "a line" if ask["id"] in lines else "no line",
                round((at - sounds[-1]) / 1000) if sounds else "no sound,",
                round((at - max(voice)) / 1000) if voice else "over 8000", ", ".join(still) or "nothing"))
        speech, begun = [], {}
        for told, one in progress:
            if one.get("kind") == "speech":
                if one["status"] == "started":
                    begun[one["id"]] = told
                elif one["id"] in begun and one["status"] not in ("accepted", "playing"):
                    speech.append((begun.pop(one["id"]), told))
        holds, since = [], None
        for header, hold in read(folder, "gate/hold"):
            maybe = hold.get("why") == "maybe_stop"
            if maybe and since is None:
                since = header["at_us"]
            elif not maybe and since is not None:
                holds.append((since, header["at_us"]))
                since = None
        own = [(a, b) for a, b in holds if any(x <= a <= y for x, y in speech)]
        cut = sum(any(x <= a <= y for a, _ in own) for x, y in speech)
        print("  holds while it speaks: %d, in %d of %d things it said; middle %s ms" % (
            len(own), cut, len(speech), middle([round((b - a) / 1000) for a, b in own])))


if __name__ == "__main__":
    main()
