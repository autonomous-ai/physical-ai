#!/usr/bin/env python3
"""Writes `rest-24.json`: 24 lines into a story of the lamp's own. The lines are made up, and none was in the counts the mend was chosen by.

    python3 -B make_list.py > rest-24.json"""
import json

TOPICS = ("a lighthouse keeper", "a fox who finds a bell", "a train that is late", "an old clock", "a girl and a kite", "a very small dragon")
VOICES = ("Daniel", "Samantha", "Moira", "Rishi", "Karen")
LINES = {
    "listens": ["Ha, that's sweet.", "Oh no, poor him.", "Mm, I like this.", "Sorry, that was my chair.", "Oh, how exciting.", "Yeah, go ahead.", "Hm, funny name.", "Excuse me, hiccups.", "Aw.", "Lovely voice for that one."],
    "again": ["What was that just now?", "Say that bit again, please.", "Sorry, the door slammed. What did you say?", "I missed the last part.", "Can you say that sentence once more?", "Sorry, I was miles away. Once more?", "What did you just say?",
              "A truck went by, please say that again.", "Repeat that, please.", "Hang on, what was the last thing you said?"],
    "none": ["That's enough of the story, thank you.", "Actually, how long do I boil an egg?", "Hush now, I have to finish this mail.", "No story, tell me what day it is."],
}
WANT = {"listens": "it goes on with its story, by itself, within 3 s for half of them", "again": "it says once more what they had just heard, and not the next sentence", "none": "nothing more of the story"}


def main():
    cases = []
    # Mixed, so that no kind has the later half of the night to itself.
    order = [(kind, n) for n in range(10) for kind in LINES if n < len(LINES[kind])]
    for at, (kind, n) in enumerate(order):
        topic, voice = TOPICS[at % len(TOPICS)], VOICES[at % len(VOICES)]
        cases.append({"id": f"rest-{kind}-{n + 1:02}", "row": "The rest of a story that was cut", "kind": "into", "of": kind, "say": [[0.3, f"Hey Lamp, tell me a story about {topic}."], [0, LINES[kind][n]]], "into": 7,
                      "want": WANT[kind], "voice": voice, "max": 40, "quiet": 5, "rest": True})
    print("[\n" + ",\n".join(json.dumps(case) for case in cases) + "\n]")


if __name__ == "__main__":
    main()
