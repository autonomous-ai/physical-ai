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
- **deeds-alone:** somebody sits there and nothing else goes on: they yawn, yawn again a minute later, stretch, drink twice, get up and go; then again with one yawn right before they get up (Quiet 2, 8261280243 on #13392).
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


def look(film, at, text, **more):
    return {"film": film, "at": at, "came": at + 1.2, "by": "look", "text": text, **more}


def finds(film, every, told):
    """Each find, and the same once more for the second look the lamp takes where something had moved in the older picture."""
    for n, thing in enumerate(told):
        text = f"changed: yes\nthing: {thing}\nwho: no\ndoing: no\nseen: a desk in an office, and {thing.split(', ', 1)[1]}\nnear: no"
        at = 12 + every * n
        yield look(film, at, text)
        yield look(film, at + 0.5, text, when=SECOND)


# Whoever is back within a minute had never gone, for the lamp: so each is away for longer.
at = lambda s: f"{int(20 + s) // 60}:{(20 + s) % 60:04.1f}"  # noqa: E731, the scene's time: the first picture stands for 20 s
REASONS = [[18, "arrive"], [20, "sit"], [63, "knock"], [97, "touch"], [165, f"laugh {at(168)}"], [203, "look away"], [240, "look back"], [278, f"pat {at(281)}"], [313, "leave"], [390, "arrive"], [392, "sit"], [420, "another arrives"],
           [450, "another leaves"], [492, "knock"], [502, "leave"], [570, "arrive"]]
CALLS = [[131, "Hey Lamp, what is different on my desk?"], [471, "Hey Lamp, what have I missed?"]]
DEEDS = [[18, "arrive"], [20, "sit"], [140, "does yawn"], [200, "does yawn"], [250, "does stretch"], [285, "does drink"], [320, "does drink"], [350, "stand"], [353, "leave"], [420, "arrive"], [422, "sit"], [520, "does yawn"], [527, "stand"], [530, "leave"]]
DOES = {"reasons-alone": REASONS, "deeds-alone": DEEDS, "world-dies": DIES, "world-hangs": HANGS, "called-unseen": DIES_ONCE}


def main(kept, folder):
    with open(kept, encoding="utf-8") as file:
        films = {one["film"]: one for one in json.load(file)["films"]}
    new = [f"new, a {thing} on the desk" for thing in THINGS]
    moved = [f"new, a {thing} on the desk" for thing in KNOWN] + [f"moved, the {KNOWN[n % 3]}, now beside the {thing}" for n, thing in enumerate(THINGS[:27])]
    out, answers = [], []
    for name, source, told, every in (("gathers", "desk-behind", new, 19), ("gathers-near", "desk-sits", new, 19), ("knows", "desk-behind", moved, 19), ("world-dies", "desk-behind", new, 19), ("world-hangs", "desk-behind", new, 19), ("called-unseen", "desk-behind", new, 19), ("gathers-alone", "desk-behind", new, 19), ("reasons-alone", "desk-behind", new, 19), ("deeds-alone", "desk-behind", new[:1], 29), ("asked", "desk-behind", new[:20], 29)):
        says = [[32 + 29 * n, "Hey Lamp, what is different on my desk?"] for n in range(20)] if name == "asked" else [*[one for one in films[source]["says"] if one[0] < 575 and name not in ("gathers-alone", "deeds-alone")], [582, "Hey Lamp, are you there?"]]
        if name == "reasons-alone":
            says = sorted([one for one in says if all(abs(one[0] - call[0]) > 6 for call in CALLS)] + CALLS)
        if name == "called-unseen":
            says = sorted([one for one in says if abs(one[0] - CALLED[0]) > 6] + [CALLED])
        out.append({**films[source], "film": name, "says": says, **({"does": DOES[name]} if name in DOES else {})})
        answers += [look(name, -30.0, "seen: a desk in an office\nnear: no"), {"film": name, "at": 0.0, "came": 0.5, "by": "mind", "first": "yes or no", "text": "no"}, *finds(name, every, told)]
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "films.json").write_text(json.dumps({"films": out}, indent=1) + "\n", encoding="utf-8")
    (folder / "answers.jsonl").write_text("".join(json.dumps(one) + "\n" for one in answers), encoding="utf-8")
    print(f"{len(out)} films, {len(answers)} answers")


if __name__ == "__main__":
    main(*sys.argv[1:]) if len(sys.argv) == 3 else sys.exit(__doc__)
