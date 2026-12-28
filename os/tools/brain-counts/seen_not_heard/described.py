"""Did the lamp's own descriptions name a thing before anybody spoke of it, and after? They are made of the picture alone (`describe.md`).

    sudo python3 -I described.py FILE WORD 2026-12-28T05:11 2026-12-28T05:36:03 2026-12-28T05:56

FILE is the day's descriptions (`pai-thought --seen-dir`, one JSON a line), or a copy of it; the times are the lamp's own clock: from, the first time
the word was heard, until. It asks no model, writes nothing, and prints counts and lengths alone, never a word of a description."""
import datetime
import json
import re
import sys


def main(path, word, *times):
    start, heard, until = (datetime.datetime.fromisoformat(one).timestamp() * 1000 for one in times)
    seen = []
    with open(path, encoding="utf-8") as file:
        for line in file:
            try:
                one = json.loads(line)
            except ValueError:
                continue
            if isinstance(one.get("text"), str) and start <= one["at_ms"] < until:
                seen.append(one)
    if not seen:
        sys.exit("no description from that time in this file")
    for name, some in (("before it was heard", [one for one in seen if one["at_ms"] < heard]), ("after", [one for one in seen if one["at_ms"] >= heard])):
        print(f"{name}: {len(some)} descriptions, {sum(bool(re.search(word, one['text'], re.I)) for one in some)} with the word")
    long, times = sorted(len(one["text"].encode()) for one in seen), sorted(one["at_ms"] for one in seen)
    apart = sorted(b - a for a, b in zip(times, times[1:])) or [0]
    print(f"bytes of one: {long[len(long) // 2]} in the middle, {long[-1]} at most, {sum(one > 480 for one in long)} of {len(long)} over 480 | "
          f"apart: {apart[len(apart) // 2] / 1000:.0f} s in the middle, {apart[-1] / 1000:.0f} s at most")


if __name__ == "__main__":
    main(*sys.argv[1:]) if len(sys.argv) == 6 else sys.exit(__doc__)
