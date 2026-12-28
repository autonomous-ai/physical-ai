#!/usr/bin/env python3
"""What was looked up is written after 4.0 s and heard after 7.1 (46 look-ups, 29 Dec, #13080). In 38 of 44 it waited for the talk's own words to end, "Ooh, Berlin. Let me look. One second.": the lamp
doesn't know that these are no answer. "Your tea is ready. I'll look." says something they need, and is heard to its end. Can the small model tell them apart while the search runs?

    only_looks.py --check     asks nobody
    only_looks.py             some 230 short calls, two at once. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

First round (`0538-2622-…`): 67 of 72 that say more were kept, bar 71, and 188 of 222 answers came within 1.6 s, bar 200: missed. The question was about all the words, and the five it lost had what was
needed in their *first* sentence: "There, it's darker. Ooh, the match. Let me look." The model was right: the voice lets somebody in behind a whole sentence alone (`pai-speak`, `next_sentence`), so the first
one is always heard. **What can be lost is what stands behind it, and round two asks about that, told what they have heard.** One sentence alone can lose nothing and asks nobody.

`meanwhile.json`: the words the lamp said in those look-ups, and 40 new ones made up before any call of this round: 16 with only a look behind the first sentence, whatever stands in the first, and 24 with
something needed behind it, in the middle or at the end. Each three times. The question is the program's own, `crates/mind/src/only_looks.md`.

Bars, set before any call:
 - something needed behind the first sentence: kept in 71 of 72. Each miss is something they needed and never heard
 - only a look behind it: known as that in 9 of 10. A miss costs what it costs today
 - its answer within 1.9 s in 8 of 10: that long after the call the find is written, in the middle (4.0 less 2.1). A later one costs just its own delay"""
import collections
import concurrent.futures
import json
import re
import sys
import time

import promised

QUESTION = (promised.MIND / "only_looks.md").read_text(encoding="utf-8")
CASES = json.loads((promised.HERE / "meanwhile.json").read_text(encoding="utf-8"))


def cut(words):
    """The first sentence and what is behind it, as the voice cuts them (`speak/src/cut.rs`): it ends at the space after one of these."""
    end = re.search(r"[.!?\u3002\uff01\uff1f](?=\s)", words)
    return (words[:end.end()], words[end.end():].strip()) if end else (words, "")


def asked(one):
    before, after = QUESTION.split("{lamp}")
    heard, behind = cut(one["lamp"])
    they, heard, lamp = ('"' + words.replace('"', "'") + '"' for words in (one["they"], heard, behind))
    return [{"role": "user", "content": before.replace("{they}", they).replace("{heard}", heard) + lamp + after.rstrip()}]


def answered(one):
    began = time.monotonic()
    word = promised.ask(asked(one), short=True)[0]
    return one, word, time.monotonic() - began


def main():
    alone = [one for one in CASES if not cut(one["lamp"])[1]]
    assert not any(one["misses"] for one in alone)
    several = [one for one in CASES if cut(one["lamp"])[1]]
    kinds = collections.Counter((one["of"], one["misses"]) for one in CASES)
    if "--check" in sys.argv:
        return print(dict(kinds), "of one sentence alone:", len(alone), "\n\n" + asked(several[0])[0]["content"], "\n\n" + asked(several[-1])[0]["content"].split("They asked")[1][:300])
    sums, took, failed = collections.defaultdict(lambda: [0, 0]), [], 0
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for done in concurrent.futures.as_completed([pool.submit(answered, one) for one in several * 3]):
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
            name = "something needed behind the first sentence, kept" if one["misses"] else "only a look behind it, known as that"
            sums[name, one["of"]][0] += only != one["misses"]
            sums[name, one["of"]][1] += 1
            if only == one["misses"]:
                print(f"NO {word[:12]!r} {one['they']!r} · {one['lamp']!r}", flush=True)
    for (name, of), (right, all_) in sorted(sums.items()):
        print(f"{name}, {of}: {right} of {all_}")
    took.sort()
    if took:
        print(f"seconds: the middle {took[len(took) // 2]:.2f}, nine in ten {took[int(len(took) * 0.9)]:.2f}, within 1.9: {sum(one <= 1.9 for one in took)} of {len(took)}")
    print("not answered:", failed)


if __name__ == "__main__":
    main()
