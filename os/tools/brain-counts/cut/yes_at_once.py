#!/usr/bin/env python3
"""They want to hear on. May the rest go on at once, without the two questions that think?

    yes_at_once.py dry | yes_at_once.py      as `no_unless_a_deed.py`; 132 lines, some 550 calls, one at a time

On 29 December's evening (01:04, its line 6) somebody wanted the rest and nothing else: whether they do took 322 tokens, what they want before it 411, and the first word came after 3.1 s. Asked
without thinking, a "yes" was wrong for 2 of 32 who want none, and "nothing first" for 4 of 23 who want something first, all four "louder" (`first.py`). The program knows a wish by what the talk calls.
- `today`  as `bf99293c37`: a quick "no" ends the wait where the talk calls nothing that lasts; else both questions think
- `new`    besides: a quick "yes", a quick "nothing" and a talk that calls nothing that lasts, and the rest is said at once. In every other case as `today`
Where `new` decides at once the two that think are asked as well, to see what they would have said. Elsewhere the two ways are the same, and nobody is asked.

The 80 lines of `no_unless_a_deed.py`, whose "what first?" nobody has asked, and 40 that no question has seen; "once more" 12 times. Bars, set before any call:
 - who wants none of it, 32 and 12: the rest is said at once to nobody that `today` spares, but one in all
 - who wants something first, 24 and 14: it is lost for at most one more than `today` in all. Lost is what goes to the rest alone and wasn't done
 - "once more", 12: nobody gets the rest alone
 - and it is worth it: of those who only listen, 24 and 14, at least 28 of 38 no longer wait for thinking
Missed: whoever wants the rest waits as today."""
import collections
import json
import sys
import time

import no_unless_a_deed as N
import first as F

S, Q, T, E = N.S, N.Q, N.T, N.E
LISTEN = [(0, "Oh, I didn't know that."), (1, "Mm-hm, okay."), (2, "Poor little thing."), (3, "Huh."), (0, "Sorry, go ahead."), (1, "I'm with you."), (2, "What happened then?"), (3, "Cool."), (0, "Hahaha, no!"),
          (1, "Oops, dropped it. Yes?"), (2, "Oh, that's sad."), (3, "Tell me more."), (0, "Mmm, nice."), (1, "Right, wet the stone, done.")]
BEFORE = [(0, "How far do they fly?"), (1, "What if I've got no stone?"), (2, "Was it a left one?"), (3, "Weren't they thirsty?"), (0, "Bit louder?"), (1, "Too fast for me."), (2, "Can you do the button in a funny voice?"), (3, "In which desert?"),
          (0, "Do all bees do that?"), (1, "Give me some light here."), (2, "A bit softer, she's asleep."), (3, "A thousand? Really?"), (0, "What do you mean, wiggles?"), (1, "Which side first?")]
NONE = [(0, "Okay, enough bees for today."), (1, "Ouch! That's sharp."), (2, "Hi Tom, come in!"), (3, "Let me read now."), (0, "No, I asked about birds."), (1, "I've got it, thanks."), (2, "Another one, please, this one's silly."), (3, "What time is it?"),
        (0, "Can you say that in two words?"), (1, "Hold on, somebody's at the door."), (2, "I'm off to bed."), (3, "Turn on the radio.")]


def jobs():
    for of, kind, story, words in N.jobs():
        want = T.WANT if of == "known" else E.WANT
        at = next((n for n, one in enumerate(want) if (one if of == "known" else one[1]) == words), None)
        yield of, "none" if kind != "want" else "listen" if at < 12 else "first", story, words
    for kind, some in (("listen", LISTEN), ("first", BEFORE), ("none", NONE)):
        for of, words in some:
            yield "unseen", kind, E.STORIES[of], words
    for at in range(12):
        yield "unseen", "again", (E.STORIES + T.STORIES)[at % 8], F.AGAIN[at % 3]


def before_it(story, words, thinks):
    about, heard, unheard = story
    text = F.question({"asked": about, "heard": heard, "unheard": unheard, "words": words})
    S.os.environ["THINKS"] = json.dumps(N.THINKS if thinks else N.WITHOUT)
    said = S.ask(text.replace(F.NEW, F.OLD) if thinks else text)
    return next(iter(N.re.findall(r"[^\W_]+", said.lower())), "") if thinks else Q.answer(said)


def main():
    each = list(jobs())
    if sys.argv[1:] == ["dry"]:
        return print(collections.Counter(one[:2] for one in each), len({one[3] for one in each}), "different lines")
    lane, rows = T.every.Lane(), []
    S.ask("Say ok.")
    for of, kind, story, words in each:
        try:
            began = time.monotonic()
            yes, _ = N.asked(story, words, False)
            what = before_it(story, words, False)
            short = time.monotonic() - began
            talk = N.talks(lane, story, words)
            if talk is None:
                continue
            said, calls = talk
            lasts = [name for name, _ in calls if name not in N.DOESNT_LAST]
            at_once = yes and what == "nothing" and not lasts
            row = {"of": of, "kind": kind, "words": words, "yes": yes, "what": what, "lasts": lasts, "at once": at_once}
            if at_once:
                wants, long = N.asked(story, words, True)
                first = before_it(story, words, True) if wants else ""
                row |= {"thinks": wants, "thinks what": first, "today": "none" if not wants else "again" if first == "again" else "alone" if first == "nothing" else "both", "s": [round(short, 1), round(long, 1)]}
        except (OSError, ValueError, KeyError) as error:
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            continue
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| lines | they | asked | the rest at once | of these today: the rest alone | with something first | once more | none |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for key in dict.fromkeys((row["of"], row["kind"]) for row in rows):
        some = [row for row in rows if (row["of"], row["kind"]) == key]
        now = [row for row in some if row["at once"]]
        print(f"| {key[0]} | {key[1]} | {len(some)} | {len(now)} | " + " | ".join(str(sum(row["today"] == one for row in now)) for one in ("alone", "both", "again", "none")) + " |")
    worse = lambda kind, spared: [row["words"] for row in rows if row["kind"] == kind and row["at once"] and row["today"] in spared]
    print("\nworse than today, who wants none:", worse("none", ("none", "again")), "· who wants something first:", worse("first", ("both", "again")), "· once more:", [row["words"] for row in rows if row["kind"] == "again" and row["at once"]])
    listen = [row for row in rows if row["kind"] == "listen"]
    print(f"who only listens and no longer waits: {sum(row['at once'] for row in listen)} of {len(listen)}", dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
