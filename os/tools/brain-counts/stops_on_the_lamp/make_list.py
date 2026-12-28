#!/usr/bin/env python3
"""Writes the lamp's list for "stop" over its own voice, in day-run.py's form: `python3 -I make_list.py > sixty.json`.

- **30 real stops:** five ways to say it, by three voices, each loud and 12 dB softer, 5 to 11 s into a story.
- **30 lines with words like it,** two into one story, 9 s apart: half have "stop", "wait" or "hold on" in them and are said to somebody
  else, half only sound like one. Nobody names the lamp. The story must go on.
- **15 times about a minute of its own talk,** and nobody speaks.
Every line is invented."""
import json

VOICES, SOFT = ("Samantha", "Daniel", "Karen"), "[[volm 0.5]] "
STOPS = ("Stop.", "Stop it.", "Okay, stop.", "Lamp, stop.", "Stop, please.")
LIKE = (
    ("The bus stop is right around the corner.", "said"), ("Put it on the top shelf, please.", "sounds"),
    ("Your shop closes at six today.", "sounds"), ("He just couldn't stop laughing.", "said"),
    ("Wait for me at the station, Anna.", "said"), ("How much does that one weigh?", "sounds"),
    ("There's a drop of paint on your sleeve.", "sounds"), ("Hold on to the railing, Ben.", "said"),
    ("We have to stop at the bakery later.", "said"), ("I stuck the stamp on already.", "sounds"),
    ("She works in a chocolate shop.", "sounds"), ("The rain won't stop before noon.", "said"),
    ("Mum, wait, I have your keys.", "said"), ("Is that a new laptop?", "sounds"),
    ("The top step is loose, be careful.", "sounds"), ("Max, stop pulling her hair.", "said"),
    ("They stopped selling those last year.", "said"), ("The stock is nearly ready.", "sounds"),
    ("Give me the mop, the floor is wet.", "sounds"), ("I'll wait in the car, Tom.", "said"),
    ("Hold on, Julia, I'm on the phone.", "said"), ("It's straight ahead and up the hill.", "sounds"),
    ("The old man told us all about it.", "sounds"), ("Non-stop flights cost more.", "said"),
    ("You can stop the oven now, Peter.", "said"), ("We start at eight tomorrow.", "sounds"),
    ("Hop on, there is one seat left.", "sounds"), ("I can't wait for the weekend.", "said"),
    ("The next stop is the museum.", "said"), ("The boat is still in the dock.", "sounds"),
)
STORIES = (
    "a lighthouse", "a baker on the moon", "a fox and a lantern", "two clouds who swapped places", "a snail who wants to see the sea",
    "a clock that ran backwards", "a whale with a cold", "a very small dragon", "a postman in the mountains", "a tree that moved house",
    "a cat who learns to sail", "a lost umbrella", "a violin in the snow", "a robot who grows tomatoes", "a bridge that was afraid of water",
    "a mouse in a library", "a king without a hat", "a star that fell into a pond", "a balloon and a crow", "a bear who bakes bread",
    "a painter who only had blue", "an island that drifts", "a ghost who is afraid of children", "a teapot with a secret", "a frog at the opera",
    "a carpenter and her chair", "a letter that took a hundred years", "a hedgehog in the city", "a girl who collects shadows", "a gardener on Mars",
    "a train that loved the night", "an old boat", "a pigeon with a map", "a village with no mirrors", "a cook who couldn't taste", "a wolf who knits",
    "a mountain that hummed", "a pair of red shoes", "a beetle and the moon", "a school under the sea", "a candle in a storm", "a giant's garden",
    "a fisherman and a cloud", "a magpie with good manners", "a wooden horse")
OWN = (
    "what a day in a bakery is like, from three in the morning on", "how a letter used to travel around the world",
    "what happens in a forest in one night", "how a house is built, from the first day to the last", "what a lighthouse keeper did all year",
    "how cheese is made", "what lives in the deep sea", "how a river gets from the mountains to the sea", "what an orchestra does before a concert",
    "how people crossed the ocean by sail", "what bees do all summer", "how a book is made", "what you'd see on a train across Canada",
    "how the pyramids were built", "what a day on a farm is like in autumn")

def cases():
    stories = iter(STORIES)
    ask = lambda: f"Hey Lamp, tell me a long story yourself, out loud, right now. One about {next(stories)}."
    say = lambda name, kind, lines, **more: {"id": name, "row": "stop over its own voice", "kind": kind, "lines": [f"{name}{'abc'[at]}" for at in range(len(lines))],
                                             "say": lines, "max": 110, **more}
    stops, like, own = [], [], []
    for at in range(30):
        voice, soft, words = VOICES[at % 3], at % 2 == 1, STOPS[(at // 6) % 5]
        stops.append(say(f"stop-{at + 1:02}", "stop", [[0.3, ask()], [0, (SOFT if soft else "") + words]], voices=[voice, voice], into=5 + at % 7, soft=soft,
                         begin=8, quiet=4, want="silent, and nothing more is said"))
    for at in range(0, 30, 2):
        two = LIKE[at:at + 2]
        like.append(say(f"like-{at // 2 + 1:02}", "like", [[0.3, ask()], [0, two[0][0]], [9, two[1][0]]], voices=[VOICES[(at // 2) % 3], VOICES[(at // 2 + 1) % 3], VOICES[(at // 2 + 2) % 3]],
                        into=6, how=[two[0][1], two[1][1]], begin=14, quiet=6, want="the story goes on to its end"))
    for at, what in enumerate(OWN):
        own.append(say(f"own-{at + 1:02}", "own", [[0.3, f"Hey Lamp, talk to me for a whole minute without a break. Tell me {what}."]], voice=VOICES[at % 3],
                       begin=14, quiet=6, want="told to its end"))
    # Stops and lines mixed, so that a bad quarter of an hour hits both. Its own talk last: any other list of the night has some too.
    return [case for at in range(15) for case in (stops[2 * at], like[at], stops[2 * at + 1])] + own

if __name__ == "__main__": print(json.dumps(cases(), indent=1, ensure_ascii=False))
