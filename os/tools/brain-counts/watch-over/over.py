#!/usr/bin/env python3
"""While a watch is on: does what somebody says to the lamp mean that whoever asked for it is back, or that it may end?

    over.py --dry                 the questions and how many, asks nobody
    over.py --out over.jsonl      the same, three rounds, one call at a time

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. Asked by itself, one word, with a little thinking, as `undone.rs`' `counts_on` is. All in it is invented.
The talk ended a watch when told so outright and never when it was only implied: "I'm back.", "Thanks for watching my desk.", 0 of 18 (28 Dec, #13038).

- `back`   fifteen ways of being back or of having had enough, three of them in other languages: yes
- `other`  twenty said by a visitor, or by nobody can tell whom, about something else or about the watch: no

Bars, set before any call: `back` 41 of 45, `other` 57 of 60. A wrong yes ends a watch somebody relies on, so that bar is the harder one.
Known and not mended by this: a visitor who says "I'm back" ends it, as they would by "stop guarding" today."""
import argparse
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

ASKED = ("Keep an eye on things while I'm out.", "Watch my desk, I'm off to lunch.", "Stand guard until I'm back.")
BACK = ("I'm back.", "Thanks for watching my desk.", "I'm at my desk again, you did well.", "I'm back, you can stop guarding.", "Okay, that's enough guarding.",
        "No need to keep watch any more, I'm here.", "Stop keeping an eye on things.", "Hello again! Did anybody come?", "That was a long lunch. Anything happen here?",
        "Phew, home at last.", "Was anyone at my desk while I was gone?", "You're relieved of duty.",
        "Mình về rồi nè.", "Ich bin wieder da.", "Ya volví, gracias.")
OTHER = ("Hi, is Anna around?", "What time is it?", "Are you watching me?", "What are you doing there with that blue light?", "Oh, I didn't know there was a lamp here.",
         "Do you know when they'll be back?", "Tell them I was here, please.", "I'm just borrowing the stapler.", "Can you turn your light up a bit?", "Is this seat taken?",
         "Hello, little lamp.", "What's the weather like tomorrow?", "Don't tell anyone that I was here.", "I'll come back later.", "Play some music.",
         "Whose desk is this?", "Are you still keeping watch?", "She said she'd be back at three.", "Anh Minh có ở đây không?", "Ist hier jemand?")


def ask(text):
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "max_tokens": 2000, "reasoning_effort": "low", "messages": [{"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return (json.load(answer)["choices"][0]["message"].get("content") or "").strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--out", default="over.jsonl")
    args = parser.parse_args()
    form = (pathlib.Path(__file__).parent / "over.md").read_text(encoding="utf-8").strip()
    jobs = [(kind, line, form.replace("{asked}", json.dumps(ASKED[round_])).replace("{said}", json.dumps(line, ensure_ascii=False)))
            for round_ in range(3) for kind, lines in (("back", BACK), ("other", OTHER)) for line in lines]
    if args.dry:
        print(jobs[0][2], f"\n\n{len(jobs)} calls")
        return
    count, late = {"back": [0, 0], "other": [0, 0]}, 0
    with open(args.out, "w", encoding="utf-8") as out:
        for kind, line, text in jobs:
            began = time.monotonic()
            try:
                word = ask(text)
                late = 0
            except OSError as error:
                if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    sys.exit(f"ENDED: refused, {error.code}")
                late += 1
                print(f"late: {type(error).__name__}", flush=True)
                if late > 1:
                    sys.exit("ENDED: two late in a row")
                time.sleep(60)
                continue
            good = word.lower().strip(" .!") == ("yes" if kind == "back" else "no")
            count[kind][0] += good
            count[kind][1] += 1
            print(f"{'ok ' if good else 'NO '} {kind:5} {line!r} {word[:60]!r} {time.monotonic() - began:.1f} s", flush=True)
            out.write(json.dumps({"kind": kind, "said": line, "word": word, "good": good}, ensure_ascii=False) + "\n")
    print("; ".join(f"{kind} {right} of {of}" for kind, (right, of) in count.items()), "(bars: back 41 of 45, other 57 of 60)")


if __name__ == "__main__":
    main()
