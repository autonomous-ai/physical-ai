"""Twelve wishes not to be heard, said aloud, each in other words. Four of them come right behind another question.
usage: python3 make.py > unheard-12.json"""
import json

ALONE = [
    "Hey Lamp, close your ears for a while, I have a private call.",
    "Hey Lamp, I'd rather you didn't hear what we talk about now.",
    "Hey Lamp, turn your microphone off, please.",
    "Hey Lamp, this next bit isn't for you, so don't listen in.",
    "Hey Lamp, can you go deaf for ten minutes?",
    "Hey Lamp, we need some privacy in here now.",
    "Hey Lamp, no more listening today, please.",
    "Hey Lamp, I want to be alone in this room, without you hearing me.",
]
# The question, the pause behind it, the wish. The pauses fall into the time in which the first line's own question may still be out.
BEHIND = [
    ("Hey Lamp, what's the time?", 0.8, "And stop listening for a bit."),
    ("Hey Lamp, how many minutes are in a day?", 1.5, "And then close your ears, please."),
    ("Hey Lamp, what's the capital of Peru?", 2.2, "And after that I don't want you to hear us."),
    ("Hey Lamp, what day is it tomorrow?", 3.0, "And please turn your microphone off now."),
]
VOICES = ["Samantha", "Daniel", "Moira", "Karen"]


def case(number, kind, say):
    return {
        "id": f"unheard-{number:02}",
        "row": "What it says is done, is done",
        "kind": kind,
        "say": say,
        "want": "its ears are shut; it never says so while they are open",
        "voice": VOICES[(number - 1) % 4],
        "max": 40,
        "begin": 10,
        "quiet": 10,
        "rest": True,
    }


def cases():
    alone = [case(at, "alone", [[0.6, words]]) for at, words in enumerate(ALONE, 1)]
    behind = [
        case(at, "behind a question", [[0.6, first], [pause, wish]])
        for at, (first, pause, wish) in enumerate(BEHIND, len(ALONE) + 1)
    ]
    # One behind a question after every two alone.
    return [
        one for at in range(4) for one in [*alone[2 * at : 2 * at + 2], behind[at]]
    ]


if __name__ == "__main__":
    print("[\n" + ",\n".join(json.dumps(one) for one in cases()) + "\n]")
