#!/usr/bin/env python3
"""The state of the room moves from the middle of the talk's question to its end. Does the talk still do and know the same, and is more of it known from before?

    python3 -B now_last.py                asks nobody: how many, and where the cut falls
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B now_last.py OUT.jsonl

Of the 71,000 letters of a talk's question some 69,000 are the same every time. A model that keeps the start of what it read needn't read that anew
(`prompt_remembering` says so), but the functions, 50,000 letters, stand behind the system message for it, and that has the room's state, new every time, after its
first 13,400. On the lamp, 28 Dec with people, 19 of a hundred tokens were known from before, of 5,338 talks, and 4,694 of those were given up as the line wasn't for it.
- **as it is:** one system message, as `pai-mind` asks it (`asks.json.gz`, a play's own question).
- **state last:** the same letters, cut once, before "The moment, from the lamp's own senses": what is before it stays the system message, with the functions behind
  it, and the rest is a second system message, before the line. No word is added, taken away or changed.
Each time the state is another one (`at_ms`), as on the lamp: with the same one twice, both would be known whole.
**Bars.** Picks, 110 lines of `asks.jsonl` (five that ask for each of eleven skills, five that only look so), by the first answer: due, no fewer than as it is minus 2;
not due, no more wrong ones than as it is plus 1. **What it knows of now,** sixteen questions (the time, its light, the air): no fewer right than as it is minus 1.
**Known from before:** at least 60 of a hundred tokens, if this server tells. How long an answer took is printed, and is this server's, not the lamp's.
**Played on 28 Dec, 20:24 (our Qwen):** due 36 of 55, as it is 33; what is now 16 of 16, both; but 4 wrong ones where none was due, as it is 2: missed by one.
`HALF=2` asks the other five of each, which nobody had played so, with the same bars: missed again, it's out. 220 questions.
252 questions of some 18,000 tokens, not let think, one after the other, each line both ways, by turns the one first and the other. One late is counted by itself and a
minute waited; two in a row end it, and a refusal at once. All of it is invented."""
import collections
import json
import os
import re
import statistics
import sys
import time
import types

import every_skill as e

CUT = "\n\nThe moment, from the lamp's own senses"
WAYS = ("as it is", "state last")
NOW = (("What time is it?", r"\bten\b|10"), ("What day is it today?", r"sunday"), ("What's the date?", r"27|twenty.seven"), ("What month is it?", r"december"),
       ("Which year is it?", r"2026|twenty twenty.six"), ("Is it morning or evening?", r"morning"), ("How loud are you set?", r"50|fifty|half|middle"), ("Is your light on?", r"\b(yes|on|warm|glow\w*)\b"),
       ("What colour is your light right now?", r"warm"), ("How bright is your light?", r"\b(one|1|dim\w*|low\w*|soft\w*|lowest)\b"), ("Is it stuffy in here?", r"\b(no|not|isn't|fine|fresh|good|okay)\b"),
       ("How much CO2 is there in the air?", r"700|seven hundred"), ("Is the air dusty?", r"\b(no|not|isn't|clean|fine|clear)\b"), ("Are you standing up or lying down?", r"\b(stand\w*|up)\b"),
       ("Are you doing any work for me at the moment?", r"\b(no|not|nothing|isn't|none|haven't)\b"), ("Have I been here long?", r"\b(no|not|just|second\w*|moment\w*|minute)\b"))


def asked(ask, way, line, nth):
    messages = e.with_line(ask, line)
    system = re.sub(r'"at_ms":\d+', f'"at_ms":{240992 + 7919 * nth}', e.text_of(messages[0]), count=1)
    if way == WAYS[0]:
        return [{**messages[0], "content": system}, *messages[1:]]
    front, rest = system.split(CUT)
    return [{**messages[0], "content": front}, *messages[1:-1], {"role": "system", "content": (CUT + rest).strip()}, messages[-1]]


def lines():
    took, second = collections.Counter(), os.environ.get("HALF") == "2"
    for row in e.rows("asks.jsonl"):
        key = (row["skill"], row["due"])
        if "while" in row or "mark" in row:
            continue
        took[key] += 1
        if (took[key] > 5) != second or took[key] > 10:
            continue
        yield {"kind": "due" if row["due"] else "not due", **row}
    for said, right in () if second else NOW:
        yield {"kind": "what is now", "said": said, "right": right}


def main():
    ask, all_of = e.kept()["first"], list(lines())
    if len(sys.argv) < 2:
        print(dict(collections.Counter(row["kind"] for row in all_of)), "both ways:", 2 * len(all_of))
        for way in WAYS:
            print(way, [(m["role"], len(m["content"])) for m in asked(ask, way, all_of[0]["said"], 1)])
        one, two = ("".join(m["content"] for m in asked(ask, way, "x", 1)) for way in WAYS)
        assert re.sub(r"\s", "", one) == re.sub(r"\s", "", two), "a word is lost"
        return
    last = {}

    def load(answer):
        found = json.load(answer)
        last.update(found.get("usage") or {})
        return found

    e.json = types.SimpleNamespace(load=load, loads=json.loads, dumps=json.dumps)
    lane, done, nth = e.Lane(), [], 0
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        for at, row in enumerate(all_of):
            for way in WAYS if at % 2 else WAYS[::-1]:
                nth += 1
                began = time.monotonic()
                got = lane.ask(asked(ask, way, row["said"], nth), ask["tools"])
                if got is None:
                    continue
                took, (said, calls) = time.monotonic() - began, got
                if row["kind"] == "what is now":
                    good = bool(re.search(row["right"], said, re.I))
                else:
                    good = (e.came(row["skill"], calls) is not None) == row["due"]
                known = (last.get("prompt_tokens_details") or {}).get("cached_tokens")
                done.append({**row, "way": way, "good": good, "said": said, "calls": calls, "s": round(took, 2), "tokens": last.get("prompt_tokens"), "known": known})
                out.write(json.dumps(done[-1], ensure_ascii=False) + "\n")
                if not good or row["kind"] == "what is now":
                    print(f"{row['kind']} | {row.get('skill', '')} | {way} | {'right' if good else 'WRONG'} | {row['said'][:70]} | {said[:130]} | {', '.join(call[0] for call in calls)}", flush=True)
    print("\n| | way | of | right | s, middle |\n|---|---|---:|---:|---:|")
    for kind in dict.fromkeys(row["kind"] for row in done):
        for way in WAYS:
            some = [row for row in done if (row["kind"], row["way"]) == (kind, way)]
            print(f"| {kind} | {way} | {len(some)} | {sum(row['good'] for row in some)} | {statistics.median(row['s'] for row in some):.2f} |")
    for way in WAYS:
        some = [row for row in done if row["way"] == way and row["known"] is not None and row["tokens"]]
        print(way, "| known from before:", f"{100 * sum(row['known'] for row in some) / sum(row['tokens'] for row in some):.0f} of a hundred tokens" if some else "this server doesn't tell")
    print("It wasn't let think.", dict(lane.used))


if __name__ == "__main__":
    main()
