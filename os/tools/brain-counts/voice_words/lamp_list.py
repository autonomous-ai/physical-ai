"""The exact D22 texts. Print JSON without importing the kit or connecting to anything."""
import json
from pathlib import Path

# Original numbers are preserved so the same line can be heard in the old bench recording.
SOURCE = Path(__file__).with_name("lines.tsv")
TEXTS = {i: (kind, text) for i, kind, text in
         (line.split("\t") for line in SOURCE.read_text(encoding="utf-8").splitlines())}
# Extra distinct prompts for the optional second block. All are invented.
EXTRA = {
    "short": [
        "The lift is here.", "Which side?", "I can wait.", "Try the green one.",
        "It fits.", "Your turn.", "All three?", "The rain has stopped.",
    ],
    "long": [
        "I left the basket below the window because that is where the cat likes to sleep in the afternoon.",
        "The library closes early on Fridays, but you can still return your books through the slot beside the door.",
        "Would you like the directions to the train station from the hotel or from the other side of the park?",
        "As the morning fog lifted, a row of small blue houses appeared between the river and the road.",
        "The last page of the report shows how much paper the office saved by printing on both sides.",
        "You can freeze the rest of the soup in small portions and warm one up whenever you get home late.",
        "A bicycle with a yellow bell is leaning against the fence near the entrance to the school.",
        "The last bus home leaves from the square behind the museum rather than the stop by the fountain.",
    ],
    "names": ["Mina and Jasper took the ferry.", "I found the parcel for Clara."],
    "times": ["The bus leaves at 10:15.", "The doors open at 8:30."],
    "numbers": ["The walk is 1,200 steps.", "There are 16 pencils in each box.",
                "The train leaves from platform 4.", "We need 75 grams of sugar."],
}
for group, phrases in EXTRA.items():
    for text in phrases:
        TEXTS[str(len(TEXTS) + 1)] = group, text

# One voice by itself (one_voice.py): plain lines, and questions that only the voice makes into one, as each has the words of a plain line or could be said as one.
KINDS = {
    "plain": [
        "The kettle is on the left side of the shelf.", "Your brother called while you were in the garden.", "The window is open and it smells of rain.",
        "Nobody has touched the piano since Sunday.", "There is a yellow note under your cup.", "The shop on the corner sells good bread.",
        "She put the ladder back behind the door.", "The river is higher than it was last week.", "Your blue jacket is still in the car.",
        "The neighbours are painting their fence green.",
    ],
    "question": [
        "You found the keys already?", "The meeting is tomorrow?", "She wants the big one?", "It rained all night?", "You would like to hear the rest?",
        "They left without you?", "The soup is too hot?", "You mean the red folder?", "He walked the whole way home?", "That was your first concert?",
    ],
}
for group, phrases in KINDS.items():
    for text in phrases:
        TEXTS[str(len(TEXTS) + 1)] = group, text

# Ten made-up stories, each as long as one say may be (900 bytes): long_voice.py. By ids of their own, so that the numbers above stay.
STORIES = {f"story-{n:02}": ("story", text) for n, text in enumerate(Path(__file__).with_name("stories.txt").read_text(encoding="utf-8").splitlines(), 1)}

# Ten short, ten long, twenty covering names, times and numbers.
# Five words or phrases of each other language in an English sentence.
CORE = [*range(1, 11), *range(13, 23), *range(25, 31), *range(35, 42), *range(45, 52),
        *range(57, 62), *range(69, 74)]
ALONE = [i for i, (kind, _) in TEXTS.items() if kind in KINDS]
MORE = [i for i in range(1, 105) if i not in CORE and i not in (67, 68, 79, 80)]


def cases(part):
    if part == "stories":
        return [dict(id=i, kind=kind, text=text) for i, (kind, text) in STORIES.items()]
    if part == "kinds":
        return [dict(id=i, kind=TEXTS[i][0], text=TEXTS[i][1]) for i in ALONE]
    ids = CORE if part == "core" else MORE
    ids = sorted(ids, key=lambda i: TEXTS[f"{i:02}"][0] in ("German", "Vietnamese"))
    return [dict(id=f"{i:02}", kind=TEXTS[f"{i:02}"][0], text=TEXTS[f"{i:02}"][1])
            for i in ids]


if __name__ == "__main__":
    print(json.dumps({k: cases(k) for k in ("core", "more", "kinds", "stories")}, ensure_ascii=False, indent=2))
