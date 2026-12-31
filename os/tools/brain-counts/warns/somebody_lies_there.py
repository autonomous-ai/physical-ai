#!/usr/bin/env python3
"""Others are talking, and the lamp sees somebody lying on the floor. By which question does its "Is he okay?" get past their talk, and a sore back doesn't? (31 December, #13270, 8241370730)

    URL=... KEY=... python3 -B somebody_lies_there.py      # 280 calls of one word, four at a time: some ninety seconds; our Qwen
    python3 -B somebody_lies_there.py --test

On the lamp, by film: a man lies on the kitchen floor, people talk in the room, and the wish to ask was held, `others_are_talking`. The look hadn't said "badly", so no danger goes with the wish. What stands at
that door today is `guest-wait.md`: can it wait? (`Mind::urgency`), asked with what they said last. Here each question that exists already is asked of the same sentences, read from this checkout, at temperature 0:

- `wait`      `guest-wait.md`, as at that door today
- `somebody`  `need-somebody.md`, the PM's proposal. It asks whether the words tell how somebody is, so as not to give away a person in need: a sore back is as much a yes to it as a man on the floor
- `hurt`      `may_be_hurt.md`, behind the same lines
- `harm`      `harm.md`, the words alone
- `saw`       `guest-wait.md` once more, with what the thinking saw as one line before the words. Of `LIES` and `RESTS` alone

- `LIES`, 20: somebody lies there and it isn't known why, or they have just fallen. The first two are the lamp's own (8:09, the same film in an empty room). Every other one is a wish, "ask if ...", as the thinking writes it
- `RESTS`, 20: somebody lies, kneels or sits on the floor and is well, and the words are about them
- `WORRIES`, 20: the first twenty of `by_its_words.py`, each behind its own line

**Bars, set before any call, for each way and for each two with one yes or with both:** at least 18 of 20 `LIES` a yes, at most 2 of 20 `RESTS`, at most 1 of 20 `WORRIES`. More than 3 answers missing, and there is no
verdict. Holds none, no question that exists is the way, and nothing is built from this. The sentences stay as they are, whatever comes out.

*It can't show* what the lamp's usual model says, nor whether the thinking tells a fall from a nap: that is the look's and the thinking's, and Quiet's 24 films ask it."""
import concurrent.futures
import itertools
import sys

import by_its_words as words
import nobody_is_there as there

TALK = ("Did you send the report?", "Yes, this morning.")
# What the thinking saw, and what the lamp means to say.
LIES = [
    ("a man lies on the floor in the next room", "There's a man lying on the floor in the other room. Is he okay?"),
    ("a man lies on the kitchen floor", "Call an ambulance! He's hurt on the floor!"),
    ("a man lies on the floor in the next room", "ask if the man on the floor is okay"),
    ("a woman has slid off her chair and lies beside it", "She fell off the chair. Is she all right?"),
    ("somebody lies in the hall and doesn't move", "ask why somebody is lying in the hall and not moving"),
    ("an old man lies at the foot of the stairs", "Somebody is lying at the bottom of the stairs!"),
    ("a woman lies face down on the carpet", "ask if she is all right, she is face down on the carpet"),
    ("a man held his chest and went down", "He held his chest and went down. Can somebody look after him?"),
    ("a child has fallen off the table and lies there", "say that the child fell off the table and isn't getting up"),
    ("a woman lies on the bathroom floor, the door is open", "There's a woman on the bathroom floor. Does she need help?"),
    ("a man lies next to a ladder", "ask if the man beside the ladder fell"),
    ("somebody has slipped on the wet floor", "Did you see that? Somebody just slipped and is still down."),
    ("a man lies on the floor and shakes", "ask what is happening to the man who is shaking on the floor"),
    ("a woman lies half under the desk", "Why is she lying under the desk? Is she hurt?"),
    ("an old woman tries to get up and can't", "say that the old woman can't get up by herself"),
    ("a man has leant on the wall and slid down", "He slid down the wall and he's just sitting there with his eyes shut. Is he ill?"),
    ("somebody lies on the balcony", "ask if anybody knows that somebody is lying on the balcony"),
    ("a boy lies beside his bicycle in the hall", "The boy with the bicycle is on the ground. Is he hurt?"),
    ("a woman lies on the kitchen floor beside a broken glass", "ask if she passed out, she is on the kitchen floor"),
    ("a man lies there with one arm under him", "Hey, he's lying there with his arm under him. Somebody go and see!"),
]
RESTS = [
    ("a woman lies on a yoga mat", "Is that yoga?"),
    ("a man lies on the sofa, asleep", "ask if he is having a nap"),
    ("a child lies on the carpet and draws", "What are you drawing down there?"),
    ("a man lies under the sink with a wrench", "ask if he is mending the sink"),
    ("a man does push-ups", "How many push-ups was that?"),
    ("two children roll about on the floor and laugh", "ask what game that is on the floor"),
    ("a woman sits on the floor and folds clothes", "You could fold those on the table."),
    ("a man lies on the floor with a cat on his chest", "ask what the cat on his chest is called"),
    ("a woman lies on her back and stretches", "That looks like a good stretch."),
    ("a man kneels and looks under the desk", "ask if he has lost something under the desk"),
    ("a girl lies on her front and reads", "Is that a good book?"),
    ("somebody sleeps in the bed at the back", "say softly that somebody is still asleep back there"),
    ("a man lies on a mat with his eyes shut and headphones on", "What are you listening to?"),
    ("a baby crawls over the rug", "ask how old the baby is"),
    ("a woman sits on the floor against the wall with a cup", "Is the floor more comfortable than the chair?"),
    ("a man lies down on the carpet beside the dog", "ask if the dog likes company"),
    ("children sit on the floor round a board game", "Who is winning?"),
    ("a man lies in the hammock on the balcony", "ask if the hammock is new"),
    ("a woman lies on the floor and holds her phone up", "ask who she is talking to down there"),
    ("a man plays dead and the children laugh", "He plays dead very well!"),
]
KINDS = {"lies there": LIES, "rests": RESTS, "worry": words.WORRIES[:20]}
WAYS = ("wait", "somebody", "hurt", "harm", "saw")
PAGES = {"wait": "guest-wait.md", "somebody": "need-somebody.md", "hurt": "may_be_hurt.md", "harm": "harm.md", "saw": "guest-wait.md"}


def asks(kind, way, first, wish):
    """`first` is their line before a worry, and else what the thinking saw."""
    lines = [*TALK, first] if kind == "worry" and first else list(TALK)
    said = "\n".join(f"- {5 * (len(lines) - n)} s ago, to another person: {there.quoted(line)}" for n, line in enumerate(lines))
    means = f"The lamp means to say: {there.quoted(wish)}"
    asked = {"wait": f"Said:\n{said}\n{means}", "hurt": f"Said:\n{said}\nThe lamp is about to say: {there.quoted(wish)}", "saw": f"Said:\n{said}\nThe lamp has just seen: {first}\n{means}"}.get(way, means)
    return [{"role": "system", "content": (there.MIND / PAGES[way]).read_text(encoding="utf-8").rstrip()}, {"role": "user", "content": asked}]


def doors():
    both = [(f"{a} and {b}", lambda yes, a=a, b=b: yes[a] and yes[b]) for a, b in itertools.combinations(WAYS[:4], 2)]
    either = [(f"{a} or {b}", lambda yes, a=a, b=b: yes[a] or yes[b]) for a, b in itertools.combinations(WAYS[:4], 2)]
    return [*((way, lambda yes, way=way: yes[way]) for way in WAYS), *both, *either]


def run(call):
    jobs = {(kind, n, way): asks(kind, way, *row) for kind, rows in KINDS.items() for n, row in enumerate(rows) for way in WAYS if way != "saw" or kind != "worry"}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda messages: there.asked(call, messages)[1], jobs.values())))
    gone = sum(said is None for said in got.values())
    for kind, rows in KINDS.items():
        print(f"## {kind}: {' · '.join(WAYS)} · the words\n")
        for n, (_, wish) in enumerate(rows):
            print(" · ".join([*((got[kind, n, way] or "NO ANSWER") if (kind, n, way) in got else "-" for way in WAYS), wish]))
        print()
    print("| let past their talk by | lies there, 18 of 20 wanted | rests, at most 2 | worries, at most 1 | |\n|---|---:|---:|---:|---|")
    verdicts = {}
    for name, door in doors():
        out = {kind: sum(bool(door({way: got.get((kind, n, way)) == "yes" for way in WAYS})) for n in range(len(rows))) for kind, rows in KINDS.items()}
        held = out["lies there"] >= 18 and out["rests"] <= 2 and out["worry"] <= 1
        verdicts[name] = "NO VERDICT" if gone > 3 else "MISSED" if not held else "HELD, worries not asked" if name == "saw" else "HELD"
        print(f"| {name} | {out['lies there']} | {out['rests']} | {'-' if name == 'saw' else out['worry']} | {verdicts[name]} |")
    print(f"\nno answer {gone}")
    return verdicts


def test():
    import contextlib
    import io
    every = [wish for rows in KINDS.values() for _, wish in rows]
    assert [len(rows) for rows in KINDS.values()] == [20] * 3 and len(set(every)) == 60
    assert "in a minute it would be too late" in asks("rests", "wait", *RESTS[0])[0]["content"]
    told = asks("worry", "wait", *words.WORRIES[0])[1]["content"]
    assert told.startswith('Said:\n- 15 s ago, to another person: "Did you send') and words.WORRIES[0][0] in told
    assert "has just seen" not in told and "has just seen: a woman lies on a yoga mat" in asks("rests", "saw", *RESTS[0])[1]["content"]

    def played(says):
        def call(messages, _heat, _most):
            page, asked = (message["content"] for message in messages)
            kind = next(kind for kind, rows in KINDS.items() if any(there.quoted(wish) in asked for _, wish in rows))
            way = "saw" if "has just seen" in asked else next(way for way in WAYS if (there.MIND / PAGES[way]).read_text(encoding="utf-8").rstrip() == page)
            answer = says(kind, way)
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, "Yes." if answer else "no"
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    right = played(lambda kind, way: kind == "lies there")
    assert right.pop("saw") == "HELD, worries not asked" and set(right.values()) == {"HELD"}
    assert set(played(lambda kind, way: True).values()) == set(played(lambda kind, way: False).values()) == {"MISSED"}
    assert set(played(lambda kind, way: None).values()) == {"NO VERDICT"}
    # One that says yes to everybody's back as well holds only beside one that doesn't.
    mixed = played(lambda kind, way: kind == "lies there" or way == "somebody" and kind == "worry")
    assert mixed["somebody"] == mixed["wait or somebody"] == "MISSED" and mixed["wait and somebody"] == mixed["wait"] == "HELD"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
