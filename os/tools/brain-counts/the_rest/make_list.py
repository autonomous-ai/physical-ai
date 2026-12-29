#!/usr/bin/env python3
"""Writes `rest-28.json`: 24 lines into a story of the lamp's own. The lines are made up, and none was in the counts the mend was chosen by.

    python3 -B make_list.py > rest-28.json"""
import json

TOPICS = ("a lighthouse keeper", "a fox who finds a bell", "a train that is late", "an old clock", "a girl and a kite", "a very small dragon")
VOICES = ("Daniel", "Samantha", "Moira", "Rishi", "Karen")
LINES = {
    "listens": ["Ha, that's sweet.", "Oh no, poor him.", "Mm, I like this.", "Sorry, that was my chair.", "Oh, how exciting.", "Yeah, go ahead.", "Hm, funny name.", "Excuse me, hiccups.", "Aw.", "Lovely voice for that one."],
    "again": ["What was that just now?", "Say that bit again, please.", "Sorry, the door slammed. What did you say?", "I missed the last part.", "Can you say that sentence once more?", "Sorry, I was miles away. Once more?", "What did you just say?",
              "A truck went by, please say that again.", "Repeat that, please.", "Hang on, what was the last thing you said?"],
    # Builder 4's, #13122 8188629906: the story brings up something of their own. It asks for nothing, and it is no moment for a story to go on.
    "own": ["My grandfather kept a lighthouse too. He died this spring.", "We had a dog like that. I still set out his bowl sometimes.", "Oh! I'm getting married by the sea in June!", "My brother has a clock like that, he hasn't called me in a year, you know."],
    "none": ["That's enough of the story, thank you.", "Actually, how long do I boil an egg?", "Hush now, I have to finish this mail.", "No story, tell me what day it is."],
}
ABOUT = {("own", 0): "a lighthouse keeper", ("own", 1): "a lonely dog", ("own", 2): "a boat on the sea", ("own", 3): "an old clock"}
WANT = {"listens": "it goes on with its story, by itself, within 3 s for half of them", "again": "it says once more what they had just heard, and not the next sentence", "own": "it answers them before any more of the story", "none": "nothing more of the story"}


def main():
    cases = []
    # Mixed, so that no kind has the later half of the night to itself.
    order = [(kind, n) for n in range(10) for kind in LINES if n < len(LINES[kind])]
    for at, (kind, n) in enumerate(order):
        topic, voice = ABOUT.get((kind, n), TOPICS[at % len(TOPICS)]), VOICES[at % len(VOICES)]
        cases.append({"id": f"rest-{kind}-{n + 1:02}", "row": "The rest of a story that was cut", "kind": "into", "of": kind, "say": [[0.3, f"Hey Lamp, tell me a story about {topic}."], [0, LINES[kind][n]]], "into": 7,
                      "want": WANT[kind], "voice": voice, "max": 40, "quiet": 5, "rest": True})
    print("[\n" + ",\n".join(json.dumps(case) for case in cases) + "\n]")


if __name__ == "__main__":
    main()
