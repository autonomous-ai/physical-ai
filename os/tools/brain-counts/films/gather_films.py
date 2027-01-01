#!/usr/bin/env python3
"""The films `gathered_whole.py` reads: ten minutes at a desk with a find each 19 s, every one another word, and what the made-up looks answer.

    python3 -B gather_films.py KEPT_FILMS.json FOLDER    writes FOLDER/films.json and FOLDER/answers.jsonl, for `film.py fetch`

KEPT_FILMS.json: {"films": [...]} with `desk-behind` (people further back) and `desk-sits` (somebody before the camera), each with its address, sum, seconds and what others say there.
- **gathers, gathers-near:** 30 things it has never seen here.
- **knows:** a mug, some keys and a book it has seen, and then 27 times one of them lies somewhere else. By the PM's 8249251965 (#13331, 31 December) such a find may wait for the next thought; a thing never seen here may not.
- **world-dies:** the 30 things and lines again, and `pai-world` is killed five times: as a line is said and a find comes, right behind a line, in a quiet moment, and once it stays away for eight seconds.
- **world-hangs:** the same, and `pai-world` stands still for 20 s and later for 60 s, there and silent, and goes on as the same: what was said meanwhile has to come in at its own time.
- **called-unseen:** somebody who had come sits out of view for a while and calls the lamp; `pai-world` is killed right behind it, once; then they're in view again, further off (Reviewer 1, 8255383220 on #13331).
- **gathers-alone:** the 30 things, and nobody there: no face is looked for in its pictures and nobody talks.
- **reasons-alone:** a thing changes each 19 s and others talk, and fourteen times something happens that somebody waits for the lamp to take up: they come, go, are joined, knock, laugh, touch it, look at it, call it (`reasons.py`). The people are the scene's own, no face is looked for in the pictures.
- **deeds-alone:** somebody sits there and nothing else goes on: they yawn, yawn again a minute later, stretch, drink twice, get up and go; then again with one yawn right before they get up (Quiet 2, 8261280243 on #13392). It needs their yes to being seen at the desk: `--settings`.
- **meets-alone:** somebody sits at its right, looks away four times and looks at it again: how soon its head turns to them, thought or no thought (Quiet, 8261516046 on #13392; `meets.py`).
- **found-alone:** somebody sits there, and ten times a look finds somebody else: eight of whom no sense knows, one who comes and one who goes before its eyes as well (Quiet 2, 8261810749 on #13392; `found.py`).
- **leans-alone:** somebody leans in for two minutes and again for 70 s: is a skill that waits for that asked about then, and only then (`leans.py`). It needs their yes as well, and a head that knows the word.
- **reacts-alone:** they cheer, yawn, stretch, put music on, drink, eat, laugh and go, each 45 s behind the last: which begins a thought at once, and which waits (the PM, 8272698879 on #13392; `reacts.py`).
- **songs-alone:** three songs of 50 s, 70 s of silence behind each, and a laugh at the end: was each of them told to some thought (`reacts.py`)?
- **glances-alone:** others talk all along, and somebody looks over every 30 s, 15 times: how many thoughts begin by it, is each glance told, and the talk with it (the PM, 8276643678 on #13392; `glances.py`).
- **waits-alone:** the same, but four times the look goes on for 25 s: whoever waits is answered while they still look, each time (the PM, 8277763552; `waits.py`).
- **quiet-waits-alone:** the same four looks, and nobody says a word.
- **asked:** 20 new things, and 20 s behind each "what is different on my desk?".
Somebody calls the lamp at the end of each, so what has gathered has a thought to stand in."""
import json
import pathlib
import sys

THINGS = ("stapler teapot umbrella cactus calculator scissors lantern banana envelope trophy harmonica thermos magnet compass sponge whistle candle puzzle ribbon hammer mirror feather "
          "basket bottle helmet wallet ruler violin pumpkin ladle").split()
KNOWN = ("mug", "key", "book")
SECOND = "The older one was taken"
DIES = [[104.5, "restart pai-world 3"], [239, "restart pai-world 3"], [351, "restart pai-world 8"], [453, "restart pai-world 3"], [523.5, "restart pai-world 3"]]
CALLED, DIES_ONCE = [343, "Hey Lamp, are you there?"], [[351, "restart pai-world 3"]]
HANGS = [[104.5, "hang pai-world 20"], [300.5, "hang pai-world 60"]]


# A look at several pictures wants a line for some second of theirs (`read_several`), one at two pictures is read from its end up to "changed:". So this stands above it, for whichever it is.
EACH = "0 to 9999 s: same\n"


def look(film, at, text, **more):
    text = EACH + text if text.startswith("changed:") else text
    return {"film": film, "at": at, "came": at + 1.2, "by": "look", "text": text, **more}


def finds(film, every, told):
    """Each find, and the same once more for the second look the lamp takes where something had moved in the older picture."""
    for n, thing in enumerate(told):
        text = f"changed: yes\nthing: {thing}\nwho: no\ndoing: no\nseen: a desk in an office, and {thing.split(', ', 1)[1]}\nnear: no"
        at = 12 + every * n
        yield look(film, at, text)
        yield look(film, at + 0.5, text, when=SECOND)


def people(film):
    """Somebody else in each third look, found twice, and nothing changed in the two between."""
    for n in range(30):
        who = f"{'left' if WHO[n // 3] == 'cap' else 'came'}, somebody in a {WHO[n // 3]} by the window" if n % 3 == 0 else None
        text = f"changed: yes\nthing: no\nwho: {who}\ndoing: no\nseen: a desk in an office, and {who.split(', ', 1)[1]}" if who else "changed: no\nthing:\nwho:\ndoing:\nseen:"
        yield look(film, 12 + 19 * n, text)
        if who:
            yield look(film, 12.5 + 19 * n, text, when=SECOND)


# Whoever is back within some 80 s had never gone, for the lamp (20 s of the eyes, 60 of the world): so each is away for longer.
at = lambda s: f"{int(20 + s) // 60}:{(20 + s) % 60:04.1f}"  # noqa: E731, the scene's time: the first picture stands for 20 s
REASONS = [[18, "arrive"], [20, "sit"], [63, "knock"], [97, "touch"], [165, f"laugh {at(168)}"], [203, "look away"], [240, "look back"], [278, f"pat {at(281)}"], [300, "leave"], [405, "arrive"], [407, "sit"], [425, "another arrives"],
           [445, "another leaves"], [476, "knock"], [485, "leave"]]
CALLS = [[131, "Hey Lamp, what is different on my desk?"], [460, "Hey Lamp, what have I missed?"]]
DEEDS = [[18, "arrive"], [20, "sit"], [140, "does yawn"], [200, "does yawn"], [250, "does stretch"], [285, "does drink"], [320, "does drink"], [350, "stand"], [353, "leave"], [460, "arrive"], [462, "sit"], [520, "does yawn"], [527, "stand"], [530, "leave"]]
# At the lamp's right, with a place in the room: the head has somewhere to turn.
MEETS = [[18, "arrive right there"], [20, "sit"], *[[at, "look away"] for at in (80, 180, 280, 380)], *[[at, "look back"] for at in (120, 240, 320, 460)]]
# The sixth and the seventh the eyes see too: they come and go within some seconds of the look that finds them.
WHO = "coat scarf raincoat apron jumper vest cap suit hoodie dress".split()
FOUND = [[18, "arrive"], [20, "sit"], [294, "another arrives"], [351, "another leaves"]]
LEANS = [[18, "arrive"], [20, "sit"], [120, "leans in"], [240, "leans back"], [400, "leans in"], [470, "leans back"]]
# Each with 45 s of nothing behind it, so that no other reason brings its thought.
REACTS = [[18, "arrive"], [20, "sit"], [80, "does celebrate"], [125, "does yawn"], [170, "does stretch"], [215, f"music {at(265)}"], [310, "does drink"], [355, "does eat"], [400, f"laugh {at(403)}"], [445, "stand"], [448, "leave"]]
SONGS = [[18, "arrive"], [20, "sit"], [80, f"music {at(130)}"], [200, f"music {at(250)}"], [320, f"music {at(370)}"], [440, f"laugh {at(443)}"], [500, "stand"], [503, "leave"]]
# Eight seconds each; before the first they look away.
GLANCES = [[18, "arrive"], [20, "sit"], [40, "look away"], *[[at, word] for n in range(15) for at, word in ((70 + 30 * n, "look back"), (78 + 30 * n, "look away"))]]
# Four times 25 s, each behind a short look of 4 s; before the first they look away.
WAITS = [[18, "arrive"], [20, "sit"], [40, "look away"], *[[at, word] for n in range(4) for at, word in ((70 + 110 * n, "look back"), (74 + 110 * n, "look away"), (100 + 110 * n, "look back"), (125 + 110 * n, "look away"))]]
# The simulated ears report only with a sound, so in a film without a word the lamp would never know that it's quiet (Echo, 8293484281 on #13392).
# One second of music at the start tells it. Out again once the ears report by themselves.
QUIET = ("quiet-waits-alone", "reacts-alone", "found-alone")
HUSH = [[3, f"music {at(4)}"]]
DOES = {"waits-alone": WAITS, "quiet-waits-alone": WAITS, "glances-alone": GLANCES, "songs-alone": SONGS, "reacts-alone": REACTS, "leans-alone": LEANS, "found-alone": FOUND, "meets-alone": MEETS, "reasons-alone": REASONS, "deeds-alone": DEEDS, "world-dies": DIES, "world-hangs": HANGS, "called-unseen": DIES_ONCE}


def main(kept, folder):
    with open(kept, encoding="utf-8") as file:
        films = {one["film"]: one for one in json.load(file)["films"]}
    new = [f"new, a {thing} on the desk" for thing in THINGS]
    moved = [f"new, a {thing} on the desk" for thing in KNOWN] + [f"moved, the {KNOWN[n % 3]}, now beside the {thing}" for n, thing in enumerate(THINGS[:27])]
    out, answers = [], []
    for name, source, told, every in (("gathers", "desk-behind", new, 19), ("gathers-near", "desk-sits", new, 19), ("knows", "desk-behind", moved, 19), ("world-dies", "desk-behind", new, 19), ("world-hangs", "desk-behind", new, 19), ("called-unseen", "desk-behind", new, 19), ("gathers-alone", "desk-behind", new, 19), ("reasons-alone", "desk-behind", new, 19), ("deeds-alone", "desk-behind", new[:1], 29), ("meets-alone", "desk-behind", new[:1], 29), ("found-alone", "desk-behind", (), 19), ("leans-alone", "desk-behind", new[:10], 57), ("reacts-alone", "desk-behind", new[:1], 29), ("songs-alone", "desk-behind", new[:1], 29), ("glances-alone", "desk-behind", new[:1], 29), ("waits-alone", "desk-behind", new[:1], 29), ("quiet-waits-alone", "desk-behind", new[:1], 29), ("asked", "desk-behind", new[:20], 29)):
        says = [[32 + 29 * n, "Hey Lamp, what is different on my desk?"] for n in range(20)] if name == "asked" else [*[one for one in films[source]["says"] if one[0] < 575 and name not in ("gathers-alone", "deeds-alone", "meets-alone", "found-alone", "leans-alone", "reacts-alone", "songs-alone", "quiet-waits-alone")], [582, "Hey Lamp, are you there?"]]
        if name == "reasons-alone":
            says = sorted([one for one in says if all(abs(one[0] - call[0]) > 6 for call in CALLS)] + CALLS)
        if name in ("glances-alone", "waits-alone", "quiet-waits-alone"):
            says = [one for one in says if one[0] not in (call[0] for call in CALLS)]
            # The eyes say when; that it is a look at the lamp is the answer's to say, each time it is asked.
            answers.append({"film": name, "at": 0.0, "came": 0.3, "by": "them", "text": "them: looks at you", "again": True})
        if name == "called-unseen":
            says = sorted([one for one in says if abs(one[0] - CALLED[0]) > 6] + [CALLED])
        out.append({**films[source], "film": name, "says": says, **({"does": (HUSH if name in QUIET else []) + DOES[name]} if name in DOES else {})})
        answers += [look(name, -30.0, "seen: a desk in an office\nnear: no"), {"film": name, "at": 0.0, "came": 0.5, "by": "mind", "first": "yes or no", "text": "no"}, *(people(name) if name == "found-alone" else finds(name, every, told))]
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "films.json").write_text(json.dumps({"films": out}, indent=1) + "\n", encoding="utf-8")
    (folder / "answers.jsonl").write_text("".join(json.dumps(one) + "\n" for one in answers), encoding="utf-8")
    print(f"{len(out)} films, {len(answers)} answers")


if __name__ == "__main__":
    main(*sys.argv[1:]) if len(sys.argv) == 3 else sys.exit(__doc__)
