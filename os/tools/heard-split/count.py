#!/usr/bin/env python3
"""What each speech-to-text model heard under the speech split, from a lamp's recording. Numbers only.

    count.py RECORDING...      README.md says what each table counts
"""
import base64
import collections
import json
import statistics
import sys

TOPICS = ("voice/stt", "hearing/line", "call/verdict", "world/state")


def read(path):
    """Each message of `path` on our topics, as (topic, payload)."""
    with open(path, encoding="utf-8", errors="replace") as lines:
        for raw in lines:
            if not any(f'"{topic}"' in raw for topic in TOPICS):
                continue
            try:
                row = json.loads(raw)
                topic = row["header"]["topic"]
                if topic in TOPICS:
                    yield topic, json.loads(base64.b64decode(row["payload_b64"]))
            except (ValueError, KeyError, TypeError):
                continue


def count(messages):
    opened = collections.defaultdict(list)
    reread, lines, why, in_world = [], {}, {}, set()
    for topic, said in messages:
        if topic == "voice/stt" and not said["open"]:
            if said["why"] == "reread":
                reread.append((said["took_ms"], bool(said.get("used"))))
            else:
                opened[said["model"]].append(said["took_ms"])
        elif topic == "hearing/line" and said.get("final"):
            lines[said["line"]] = (bool((said.get("words") or "").strip()), (said.get("sound") or {}).get("for_ms", 0))
        elif topic == "call/verdict" and said.get("settled"):
            why[said["line"]] = said.get("kind") or (said.get("called") or {}).get("why")
        elif topic == "world/state":
            in_world.update(one.get("ref") for one in said.get("happened") or [] if one.get("heard"))
    return opened, reread, lines, why, in_world


def tell(counted):
    opened, reread, lines, why, in_world = counted
    print("| model | lines | minutes open |\n|---|---:|---:|")
    for model, took in sorted(opened.items()):
        print(f"| {model} | {len(took)} | {sum(took) / 60_000:.1f} |")
    if reread:
        took = sorted(ms for ms, _ in reread)
        print(f"\nRead again by nova: {len(reread)}, its words used {sum(used for _, used in reread)} times; "
              f"{statistics.median(took):.0f} ms in the middle, {took[-1]} ms at most.")
    by = collections.defaultdict(lambda: [0, 0, 0])
    for line, (worded, for_ms) in lines.items():
        row = by[why.get(line) or "the room"]
        row[0] += 1
        row[1] += worded
        row[2] += for_ms
    print("\n| called by, or a stop | lines | with words | minutes of speech |\n|---|---:|---:|---:|")
    for called, (every, worded, for_ms) in sorted(by.items()):
        print(f"| {called} | {every} | {worded} | {for_ms / 60_000:.1f} |")
    worded = [line for line, (has, _) in lines.items() if has]
    print(f"\nIn the world view: {sum(line in in_world for line in worded)} of {len(worded)} lines with words.")


def main(paths):
    if not paths:
        print(__doc__, file=sys.stderr)
        return 2
    tell(count(message for path in paths for message in read(path)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
