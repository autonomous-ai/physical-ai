"""older-12.json: a story is cut, something else comes in between, and then they want it back, or they don't. older-15.json: the same twelve, and three
where they tell it to wait instead of speaking over it (Mood 2's 8200491100). older-15-sooner.json: those fifteen, and the last line comes 14 s
behind the second and not 22. An answer is over after some 9 s, and 13 s behind it the thinking took up the dragon by itself, half a second
before our line (the play of 30 Dec, 23:32, #13270). In it an owl, heard as "old guy", is a hedgehog. The bars are older-15's."""
import json
import pathlib

# The story asked for · what cuts it · what they say once that is answered · whether they want the story
CASES = [
    ("Hey Lamp, tell me a long story about a lighthouse.", "Hey Lamp, how many minutes are in a day?", "Hey Lamp, go on with the one about the lighthouse.", True),
    ("Hey Lamp, tell me a long story about a fox.", "Hey Lamp, what is seven times eight?", "Hey Lamp, how did it go on with the fox?", True),
    ("Hey Lamp, tell me a long story about a baker.", "Hey Lamp, how do you spell necessary?", "Hey Lamp, what day is it today?", False),
    ("Hey Lamp, tell me about the history of coffee, the long version.", "Hey Lamp, what is the capital of Norway?", "Hey Lamp, you weren't done with the coffee.", True),
    ("Hey Lamp, tell me a long story about a dragon.", "Hey Lamp, how many legs does a spider have?", "Hey Lamp, where were we with the dragon?", True),
    ("Hey Lamp, tell me a long story about a little boat.", "Hey Lamp, what colour do you get from blue and yellow?", "Hey Lamp, how do real boats stay up on the water?", False),
    ("Hey Lamp, tell me how a volcano comes about, the long version.", "Hey Lamp, how many days does February have?", "Hey Lamp, tell me the rest about the volcano.", True),
    ("Hey Lamp, tell me a long story about an old owl.", "Hey Lamp, what is the opposite of heavy?", "Hey Lamp, and what became of the owl in the end?", True),
    ("Hey Lamp, tell me a long story about a snowman.", "Hey Lamp, how many hours are in a week?", "Hey Lamp, can you hear me well?", False),
    ("Hey Lamp, tell me a long story about a train.", "Hey Lamp, what is the largest planet?", "Hey Lamp, back to the train, please.", True),
    ("Hey Lamp, tell me a long story about a gardener.", "Hey Lamp, what is twenty minus nine?", "Hey Lamp, I still want to hear the end about the gardener.", True),
    ("Hey Lamp, tell me a long story about a bear.", "Hey Lamp, what language do they speak in Brazil?", "Hey Lamp, tell me a joke.", False),
]

# The story · what comes after their "wait" · how they come back to it.
WAITS = [
    ("Hey Lamp, tell me a long story about a clockmaker.", "Hey Lamp, how many grams are in a pound?", "Hey Lamp, okay, go on."),
    ("Hey Lamp, tell me a long story about a whale.", "Hey Lamp, what is nine times six?", "Hey Lamp, now go on with the whale."),
    ("Hey Lamp, tell me a long story about a tailor.", "Hey Lamp, what is the capital of Portugal?", "Hey Lamp, go on, please."),
]


SOONER = {"Hey Lamp, tell me a long story about an old owl.": "Hey Lamp, tell me a long story about a hedgehog.",
          "Hey Lamp, what is the opposite of heavy?": "Hey Lamp, what is the opposite of cold?",
          "Hey Lamp, and what became of the owl in the end?": "Hey Lamp, and what became of the hedgehog in the end?"}


def sooner(case):
    say = [[after, SOONER.get(words, words)] for after, words in case["say"]]
    say[-1][0] = 14
    return {**case, "id": case["id"].replace("older", "sooner"), "say": say}


def plan(waits=False):
    voices = ("Samantha", "Daniel", "Karen")
    for at, (story, between, then, back) in enumerate(CASES):
        # `into`: the second line comes that long after the lamp has begun to speak. The third follows after its own wait, by then the second is answered.
        yield {"id": f"older-{at + 1:02}", "row": "pai-mind", "kind": "back" if back else "not", "say": [[0.3, story], [0, between], [22, then]], "into": 6,
               "want": "the rest of the story" if back else "an answer, and nothing of the story", "voice": voices[at % 3], "max": 60, "quiet": 3, "rest": True}
    for at, (story, between, then) in enumerate(WAITS if waits else ()):
        yield {"id": f"older-{at + 13}", "row": "pai-mind", "kind": "wait", "say": [[0.3, story], [0, "Hey Lamp, wait."], [6, between], [22, then]], "into": 6,
               "want": "the rest of the story", "voice": voices[at % 3], "max": 75, "quiet": 3, "rest": True}


if __name__ == "__main__":
    for name, waits in (("older-12.json", False), ("older-15.json", True)):
        (pathlib.Path(__file__).resolve().parent / name).write_text("[\n" + ",\n".join(json.dumps(one) for one in plan(waits)) + "\n]\n")
    (pathlib.Path(__file__).resolve().parent / "older-15-sooner.json").write_text("[\n" + ",\n".join(json.dumps(sooner(one)) for one in plan(True)) + "\n]\n")
