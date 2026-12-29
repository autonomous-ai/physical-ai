#!/usr/bin/env python3
"""The story brings up something of their own, and they say it. Does the lamp answer them, or does the story go on over it?

    something_of_their_own.py dry | something_of_their_own.py      as `once_more_too.py`; 36 lines, some 170 short calls, one at a time

Builder 4 on #13122 (8188629906, 29 Dec): "My grandfather kept a lighthouse too. He died this spring." It is about the story, so "do they want the rest?" may well be a yes; it asks for nothing, so
"what first?" may be "nothing"; and the talk calls nothing, it only has something kind to say. By `second/they-only-listen` (`064879ca71`) the rest then goes on at once, and the kind words are thrown away.
Each line is asked both ways, and what each would have led to stands beside it:
- `at once`    a quick "yes", a quick "nothing", and a talk that calls nothing: the rest, and nothing else
- `thinks`     the two that think, as today: the rest alone, the rest behind an answer ("both"), or the answer
24 lines no question has seen: 10 sad, 7 glad, 7 told in passing. And 12 who only listen, new too, so that whoever mends the one sees what it costs the other.

Bars, set before any call:
 - sad, 10: nobody goes to the rest alone at once, 0
 - glad and in passing, 14: at most 1 more than thinking sends there
 - who only listens, 12: at least 9 at once, or the lines here are of another kind than those the way was chosen by, and it says nothing
Missed: the way doesn't go in as it is, and the words of "what first?" are looked at, for both ways. No lamp is needed to know that."""
import collections
import json
import sys

import yes_at_once as Y

N, S, Q, T, E = Y.N, Y.S, Y.Q, Y.T, Y.E
OWN = [
    ("Tell me a story about a lighthouse keeper.", "On a rock in the sea stood a lighthouse, and an old man lit it every evening. One night he saw", "a small boat without a light. He rang the bell until it turned. In the morning there was a basket of apples at his door."),
    ("Tell me a story about a dog.", "There was a dog who waited at the station every day at five. The people knew him, and the baker", "gave him the end of a loaf. One day a boy missed his train, and the dog walked him home."),
    ("Tell me a story about a wedding.", "In a village by the river two people wanted to marry, but it rained for nine days. On the tenth", "the river had taken the bridge. So they said yes to each other across the water, and everybody heard it."),
    ("Tell me a story about a school.", "In the last row of a small school sat a girl who never said a word. One morning the teacher", "brought a bird with a broken wing. The girl told it everything, and the others listened."),
]
SAID = {
    "sad": [(0, "My father was at sea. He never came back."), (1, "Our dog died last week."), (2, "Mine was called off, you know."), (3, "That was me. Nobody ever talked to me at school."), (0, "I'd have liked to show this to my wife. She's gone now."), (1, "I miss him so much."),
            (2, "We got divorced in the spring."), (3, "My little girl is in hospital right now."), (0, "It's lonely here too, since the children left."), (1, "I had to give mine away.")],
    "glad": [(2, "We're getting married in June!"), (1, "I'm picking up a puppy on Saturday!"), (3, "I got the job at the school today!"), (0, "I'm going to be a grandfather!"), (2, "That's how my parents met!"), (3, "My son said his first word this morning."), (1, "Mine has just learned to give his paw.")],
    "in passing": [(0, "I used to live by the sea."), (1, "My aunt has three of those."), (2, "It rained at ours too."), (3, "I was always in the first row."), (0, "I've never seen a real one."), (1, "I walk past that station every day."), (2, "I play the organ at weddings sometimes.")],
    "listens": [(0, "Ooh, a boat."), (1, "Good boy."), (2, "Nine days!"), (3, "Aww, poor thing."), (0, "Hm-hm."), (1, "Ha, clever dog."), (2, "Oh, I love this one."), (3, "Sorry, my cup fell over."), (0, "Apples?"), (1, "Go on."), (2, "Oh dear."), (3, "That's nice of her.")],
}


def main():
    each = [(kind, OWN[of], words) for kind, some in SAID.items() for of, words in some]
    if sys.argv[1:] == ["dry"]:
        seen = {row["words"] for row in map(json.loads, (Q.HERE / "yes_at_once.jsonl").read_text(encoding="utf-8").splitlines())}
        return print(len(each), collections.Counter(one[0] for one in each), "seen before:", {one[2] for one in each} & seen)
    lane, rows = T.every.Lane(), []
    S.ask("Say ok.")
    for kind, story, words in each:
        try:
            yes, what = N.asked(story, words, False)[0], Y.before_it(story, words, False)
            talk = N.talks(lane, story, words)
            if talk is None:
                continue
            calls = [name for name, _ in talk[1]]
            wants = N.asked(story, words, True)[0]
            first = Y.before_it(story, words, True) if wants else ""
        except (OSError, ValueError, KeyError) as error:
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            continue
        rows.append({"kind": kind, "words": words, "yes": yes, "what": what, "calls": calls, "at once": yes and what == "nothing" and not calls,
                     "thinks": "the answer" if not wants else {"nothing": "the rest alone", "again": "the answer"}.get(first, "both"), "the talk": (talk[0] or "")[:120]})
        print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    print("\n| | asked | at once: the rest alone | by thinking: the rest alone | an answer, then the rest | the answer |\n|---|---:|---:|---:|---:|---:|")
    for kind in SAID:
        some = [row for row in rows if row["kind"] == kind]
        by = collections.Counter(row["thinks"] for row in some)
        print(f"| {kind} | {len(some)} | {sum(row['at once'] for row in some)} | {by['the rest alone']} | {by['both']} | {by['the answer']} |")
    count = lambda kinds, way: sum(row["at once"] if way == "quick" else row["thinks"] == "the rest alone" for row in rows if row["kind"] in kinds)
    held = {"sad 0": count(("sad",), "quick") == 0, "glad and in passing at most 1 more": count(("glad", "in passing"), "quick") <= count(("glad", "in passing"), "thinks") + 1, "listens at least 9": count(("listens",), "quick") >= 9}
    print("\nbars:", held, dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
