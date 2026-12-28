#!/usr/bin/env python3
"""What was looked up is written after 4.0 s and heard after 7.1 (46 look-ups, 29 Dec, #13080). In 38 of 44 it waited for the talk's own words to end, "Ooh, Berlin. Let me look. One second.": the lamp
doesn't know that these are no answer. "Your tea is ready. I'll look." says something they need, and is heard to its end. Can the small model tell them apart while the search runs?

    only_looks.py --check     asks nobody
    only_looks.py             222 short calls, four at once. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY

`meanwhile.json`: the words the lamp said in those look-ups, and 34 made up before any call: 10 that only look, in other words and languages, and 24 that say more, most of them ending in the very same
"Let me look. One second.". Each three times. The question is the program's own, `crates/mind/src/only_looks.md`.

Bars, set before any call:
 - says more: heard to its end in 71 of 72. Each miss is something they needed and never heard
 - only looks: known as that in 9 of 10. A miss costs what it costs today
 - it has answered within 1.6 s in 9 of 10: by then the find is there"""
import collections
import concurrent.futures
import json
import sys
import time

import promised

QUESTION = (promised.MIND / "only_looks.md").read_text(encoding="utf-8")
CASES = json.loads((promised.HERE / "meanwhile.json").read_text(encoding="utf-8"))


def asked(one):
    before, after = QUESTION.split("{lamp}")
    they, lamp = ('"' + one[who].replace('"', "'") + '"' for who in ("they", "lamp"))
    return [{"role": "user", "content": before.replace("{they}", they) + lamp + after.rstrip()}]


def answered(one):
    began = time.monotonic()
    word = promised.ask(asked(one), short=True)[0]
    return one, word, time.monotonic() - began


def main():
    kinds = collections.Counter((one["of"], one["misses"]) for one in CASES)
    if "--check" in sys.argv:
        return print(dict(kinds), "\n\n" + asked(CASES[0])[0]["content"])
    sums, took, failed = collections.defaultdict(lambda: [0, 0]), [], 0
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for done in concurrent.futures.as_completed([pool.submit(answered, one) for one in CASES * 3]):
            try:
                one, word, seconds = done.result()
            except OSError as why:
                failed += 1
                print(f"late or refused: {why}", flush=True)
                if failed > 5:
                    pool.shutdown(cancel_futures=True)
                    break
                continue
            took.append(seconds)
            # What isn't a plain no is heard to its end, as in the program.
            only = word.lower().strip("*\"'. ") == "no"
            name = "says more, and is heard to its end" if one["misses"] else "only looks, and is known as that"
            sums[name, one["of"]][0] += only != one["misses"]
            sums[name, one["of"]][1] += 1
            if only == one["misses"]:
                print(f"NO {word[:12]!r} {one['they']!r} · {one['lamp']!r}", flush=True)
    for (name, of), (right, all_) in sorted(sums.items()):
        print(f"{name}, {of}: {right} of {all_}")
    took.sort()
    if took:
        print(f"seconds: the middle {took[len(took) // 2]:.2f}, nine in ten {took[int(len(took) * 0.9)]:.2f}, within 1.6: {sum(one <= 1.6 for one in took)} of {len(took)}")
    print("not answered:", failed)


if __name__ == "__main__":
    main()
