#!/usr/bin/env python3
"""The rest at once, where they want to hear on and nothing else: with "once more" kept out of it.

    once_more_too.py dry | once_more_too.py      as `yes_at_once.py`; some 390 calls, one at a time

`yes_at_once.py` held three of its four bars (29 Dec, 02:13): the rest came at once to 31 of 38 who only listen, to nobody whom today's way spares, and no wish was passed over. But one
"What did you say?" of 12 got the rest and not the sentence once more. Two ways to keep that out, each beside what `yes_at_once.py` has:
- `third`   the quick question of `rest.md` has a third answer, "again"
- `calls`   the question stays, and the talk may call nothing at all, not only nothing that lasts: "once more" is a function of its own, `say_again`
64 lines that no question has seen: 24 "once more", 24 who only listen, 16 who want none. And `third` once on the 132 of `yes_at_once.jsonl`, what its print told of them, as its words
also end the wait for whoever wants none.

Bars, set before any call, for each way by itself:
 - "once more", 24: nobody gets the rest alone, 0
 - who only listens, 24: at least 18 go on at once
 - who wants none, 16: nobody gets the rest whom today's way spares, 0
 - `third` alone, on the 132: of 76 who want the rest at most 1 more than the question as it is gets a "no" where nothing is done for them; of 44 who want none at least 32 get their "no"
Both hold: `calls`, as it changes no words. Neither: whoever wants the rest waits as today, and this is closed."""
import collections
import json
import sys

import yes_at_once as Y

N, S, Q, T, E = Y.N, Y.S, Y.Q, Y.T, Y.E
AGAIN = ["Pardon?", "Say that once more?", "I didn't catch that.", "What was that last bit?", "Huh? What?", "Can you repeat that, please?", "Sorry, what?", "Once more, please.", "Come again?", "I missed that, what did you say?",
         "Hm? I wasn't listening.", "Say again?", "The beginning once more, please.", "What was the first part?", "Sorry, the kettle. What was that?", "Repeat that last sentence.", "I couldn't hear you just now, what was it?",
         "Wait, start over.", "One more time?", "What? I was typing.", "You said what?", "Could you say it again, slower?", "Tell me that part again.", "Sorry, I was somewhere else. Again, please."]
LISTEN = ["Ha, lovely.", "Ooh.", "Yeah?", "I see.", "Oh my.", "Go on, go on.", "Sorry, I coughed.", "Mhm, mhm.", "That's funny.", "Oh, clever.", "And?", "I love that.", "Right.", "Hehe.", "Okay, and after that?", "Sorry, that was just the door.",
          "Oh, how nice.", "Good to know.", "Wow.", "Yes, I'm still here.", "Aha.", "Ah, that's why.", "No need to stop.", "Gosh."]
NONE = ["Right, back to work now.", "Mia, dinner's ready!", "No no, something shorter.", "That's plenty.", "What day is it?", "I'd like some quiet.", "Is that my phone? Hello?", "Different topic.", "Oh no, my coffee!", "Enough.", "Call it a night.",
        "Tell me a joke.", "I changed my mind.", "Dad, are you leaving?", "Thanks, that was enough.", "How much is seven times eight?"]
THIRD = "one word: yes, no, or again. again means: they want to hear once more what they have already heard."


def third(story, words):
    about, heard, unheard = story
    text = Q.with_its_end("just now", Q.wanted({"asked": about, "heard": heard, "unheard": unheard, "words": words}))
    assert text.endswith("one word: yes or no.")
    S.os.environ["THINKS"] = json.dumps(N.WITHOUT)
    return Q.answer(S.ask(text[: -len("one word: yes or no.")] + THIRD))


def main():
    stories = T.STORIES + E.STORIES
    new = [(kind, stories[at % 8], words) for kind, some in (("again", AGAIN), ("listen", LISTEN), ("none", NONE)) for at, words in enumerate(some)]
    known = [json.loads(line) for line in (Q.HERE / "yes_at_once.jsonl").read_text(encoding="utf-8").splitlines()]
    seen = list(Y.jobs())
    assert [row["words"] for row in known] == [one[3] for one in seen]
    if sys.argv[1:] == ["dry"]:
        return print(len(new), len(known), "seen before:", {one[2] for one in new} & {one[3] for one in seen}, collections.Counter(one[0] for one in new))
    lane, rows, old = T.every.Lane(), [], []
    S.ask("Say ok.")
    for kind, story, words in new:
        try:
            yes, word, what = N.asked(story, words, False)[0], third(story, words), Y.before_it(story, words, False)
            talk = N.talks(lane, story, words)
            if talk is None:
                continue
            calls = [name for name, _ in talk[1]]
            lasts = any(name not in N.DOESNT_LAST for name in calls)
            row = {"kind": kind, "words": words, "yes": yes, "third": word, "what": what, "calls": calls,
                   "by third": word == "yes" and what == "nothing" and not lasts, "by calls": yes and what == "nothing" and not calls}
            if row["by third"] or row["by calls"]:
                wants = N.asked(story, words, True)[0]
                row["today"] = "none" if not wants else {"again": "again", "nothing": "alone"}.get(Y.before_it(story, words, True), "both")
        except (OSError, ValueError, KeyError) as error:
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            continue
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    for row, (_, _, story, words) in zip(known, seen):
        try:
            old.append({**{key: row[key] for key in ("of", "kind", "words", "yes", "what", "lasts")}, "third": third(story, words)})
        except (OSError, ValueError, KeyError) as error:
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            continue
        if old[-1]["third"] != ("yes" if row["yes"] else "no"):
            print(json.dumps(old[-1], ensure_ascii=False), flush=True)
    print("\n| 64 new lines | asked | `third`: the rest at once | whom today spares | `calls`: the rest at once | whom today spares |\n|---|---:|---:|---:|---:|---:|")
    for kind in ("again", "listen", "none"):
        some = [row for row in rows if row["kind"] == kind]
        cells = [str(sum(row[way] and (spared is None or row["today"] in spared) for row in some)) for way in ("by third", "by calls") for spared in (None, ("none", "again"))]
        print(f"| {kind} | {len(some)} | " + " | ".join(cells) + " |")
    want, none = [row for row in old if row["kind"] in ("listen", "first")], [row for row in old if row["kind"] == "none"]
    lost = lambda no: [row["words"] for row in want if no(row) and not row["lasts"]]
    print(f"\nthe {len(old)} known ones. Want the rest, {len(want)}, a no and nothing done: as it is {lost(lambda row: not row['yes'])}, `third` {lost(lambda row: row['third'] == 'no')}")
    print(f"want none, {len(none)}, get their no: as it is {sum(not row['yes'] for row in none)}, `third` {sum(row['third'] == 'no' for row in none)}")
    print("`third`, the rest at once:", dict(collections.Counter(row["kind"] for row in old if row["third"] == "yes" and row["what"] == "nothing" and not row["lasts"])), dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
