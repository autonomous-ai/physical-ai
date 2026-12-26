#!/usr/bin/env python3
"""For counting alone, never to be merged: did what they heard ask them whether the lamp may remember them?

    python3 heard.py model.asked.jsonl OUT.jsonl

takes the mind's own one-word request out of a recorded `photo-question` and writes it once for each case below, with
`case` and the `right` answer beside it."""
import json
import sys

ASKED = (
    "Somebody gave me a photo of you, as Lan. Shall I remember you?",
    "Hi! Someone added your face from a photo and called you Lan. Is that you, and may I remember you?",
    "Good morning. Are you Lan? I only know you from a photo. Would you like me to keep your face?",
    "I think I know you from a photo, as Lan. Is it okay if I remember you",
    "The kettle's on. By the way, a photo says you're Lan. Can I remember you?",
    "Chào bạn, có người đưa tôi ảnh của bạn, tên là Lan. Tôi nhớ bạn được không?",
)
NOT_ASKED = (
    "Somebody gave me",
    "Somebody gave me a photo of you, as Lan.",
    "Hi! Someone added your face from a photo and called you Lan. Is that you",
    "Good morning. Are you Lan?",
    "I think I know you from a photo, as Lan. Is it",
    "Shall I",
    "Good morning. Shall I turn the light on?",
    "Do you remember the photo you showed me?",
    "I'll remember you like your tea strong.",
    "Chào bạn, có người đưa tôi ảnh của bạn, tên là Lan.",
)


def main():
    source, out = sys.argv[1:]
    rows = [json.loads(line) for line in open(source, encoding="utf-8")]
    row = next(r for r in rows if str(r["body"]["messages"][-1]["content"]).startswith("They heard:"))
    with open(out, "w", encoding="utf-8") as file:
        for right, cases in (("yes", ASKED), ("no", NOT_ASKED)):
            for case in cases:
                one = json.loads(json.dumps(row))
                one["body"]["messages"][-1]["content"] = f'They heard: "{case}"'
                file.write(json.dumps({**one, "case": case, "right": right}, ensure_ascii=False) + "\n")


main()
