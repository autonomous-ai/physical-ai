#!/usr/bin/env python3
"""They answer the lamp's story with something of their own. The quick "what first?" says "first", the one that thinks says "nothing": whose word should hold?

    first_holds.py dry | first_holds.py      as `something_of_their_own.py`; 54 lines, some 260 short calls, one at a time

`something_of_their_own.py` (29 Dec, 23:45): by `second/they-only-listen` the story goes on at once over none of 24 such lines. But where the quick one says "first" the thinking one still decides, and it sent
7 of the 24 to the story alone: "It's lonely here too, since the children left." The talk's kind words are thrown away there. The quick "first" was there each time.
- `now`    a quick yes, a quick "nothing" and a talk that calls nothing: the story, at once. Else the two that think decide
- `holds`  the same, but where the quick one said "first" and the thinking ones would have the story alone, the talk's answer goes before it
So nothing else changes: whom thinking gives the answer alone, or once more, has that still, and nobody waits longer.
Told besides, no bar: how many of the sad ones have the story right behind the kind words, by either way. That is another fault, and this doesn't mend it.

54 lines no question has seen, on stories of their own: 12 sad, 14 told in passing or glad, 28 who only listen.
Bars, Builder 4's (#13165, 29 Dec 23:57), and what I take them to mean, set before any call:
 - sad: `holds` sends 0 of 12 to the story alone
 - who only listens: at most 1 of 28 more than `now` has something said before the story
 - and it is worth it: of the 26 others, `now` sends at least 4 to the story alone, else the fault is rarer than it looked, and nothing is built"""
import collections
import json
import sys

import something_of_their_own as O

Y, N, S, Q, T = O.Y, O.N, O.S, O.Q, O.T
STORIES = [
    ("Tell me a story about a garden.", "Behind a high wall there was a garden nobody had looked after for years. A boy found the gate, and inside", "one rose was still in bloom. He came every day with a can of water. By summer the neighbours had a key too."),
    ("Tell me a story about a ship.", "A small ship left the harbour with one old captain and a parrot. On the third night the wind", "went to sleep, and so did the captain. The parrot steered. It never told anybody."),
    ("Tell me a story about a baker.", "A baker got up at three every night, and he always made one loaf too many. He put it", "on the window sill. In the morning it was gone, and once there was a drawing in its place."),
    ("Tell me a story about a mountain.", "On top of a mountain lived a man with a telescope. People said he counted the stars, and one", "winter a girl climbed up to ask how far he had got. He said: to you, and then I lost my place."),
]
SAID = {
    "sad": [(0, "My mother had a garden like that. We sold it when she died."), (1, "My brother drowned when I was nine."), (2, "Our bakery had to close last month."), (3, "I'll never get up a mountain again, with this knee."), (0, "Nobody comes to see me either."), (1, "I got the results today. It's back."),
            (2, "My husband used to bring the bread."), (3, "Grandpa and I looked at the stars. I miss that."), (0, "I can't look after mine any more."), (1, "We lost the house last year."), (2, "He reminds me of my dad. We don't talk now."), (3, "I feel a bit like that man, to be honest.")],
    "other": [(0, "We had roses at home."), (1, "I get seasick."), (2, "I bake on Sundays."), (3, "I've been up there once."), (0, "My neighbour has a wall like that."), (1, "My uncle had a parrot."), (2, "I'm never up at three."), (3, "I've got a telescope in the attic."), (0, "The first tomato is ripe!"), (1, "We're off to the sea on Friday!"),
              (2, "I baked my first bread today!"), (3, "I saw a shooting star last night!"), (1, "I learned to swim in a harbour."), (2, "There's a baker right downstairs.")],
    "listens": [(0, "Ooh, a secret garden."), (1, "A parrot, ha!"), (2, "At three, oh my."), (3, "Lovely."), (0, "Mm-hm."), (1, "Sorry, I yawned."), (2, "Poor man."), (3, "And then?"), (0, "Oh, good."), (1, "Heh, a parrot at the wheel."), (2, "Mmm, bread."), (3, "Wow."), (0, "Yes?"), (1, "Oh dear, the wind."), (2, "Sorry, that was the kettle."), (3, "So high up."),
                (0, "How pretty."), (1, "I like the captain."), (2, "Aww, that's kind."), (3, "All of them?"), (0, "Go on, go on."), (1, "Okay."), (2, "Hm!"), (3, "Brr, winter."), (0, "Nice boy."), (1, "Whoops, my pen."), (2, "One too many, I see."), (3, "What a view.")],
}


def main():
    each = [(kind, STORIES[of], words) for kind, some in SAID.items() for of, words in some]
    if sys.argv[1:] == ["dry"]:
        known = {words for some in O.SAID.values() for _, words in some} | {row["words"] for row in map(json.loads, (Q.HERE / "yes_at_once.jsonl").read_text(encoding="utf-8").splitlines())}
        return print(len(each), collections.Counter(one[0] for one in each), "seen before:", {one[2] for one in each} & known)
    lane, rows, late = T.every.Lane(), [], 0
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
            late += 1
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            if late == 4:
                sys.exit("ENDED: four left out")
            continue
        slow = "the answer" if not wants else {"nothing": "alone", "again": "the answer"}.get(first, "both")
        now = "alone" if yes and what == "nothing" and not calls else slow
        rows.append({"kind": kind, "words": words, "yes": yes, "what": what, "calls": calls, "slow": slow, "now": now, "holds": "both" if now == "alone" and what == "first" else now, "the talk": (talk[0] or "")[:110]})
        print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    count = lambda way, kinds, *what: sum(row[way] in what for row in rows if row["kind"] in kinds)
    print("\n| | asked | the story alone: now | holds | an answer, then the story: now | holds | the answer alone, both |\n|---|---:|---:|---:|---:|---:|---:|")
    for kind in SAID:
        print(f"| {kind} | {sum(row['kind'] == kind for row in rows)} | " + " | ".join(str(count(way, (kind,), what)) for what in ("alone", "both") for way in ("now", "holds")) + f" | {count('now', (kind,), 'the answer')} |")
    held = {"sad 0": count("holds", ("sad",), "alone") == 0, "listens at most 1 more": count("holds", ("listens",), "both") <= count("now", ("listens",), "both") + 1, "worth it, 4 of 26": count("now", ("sad", "other"), "alone") >= 4}
    print("\nbars, first holds:", held, dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
