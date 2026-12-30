#!/usr/bin/env python3
"""The lamp has asked something and waits for the answer. May it only look up at a line that is none, or does that lose somebody's answer? (#13196, row 6)

    while_it_waits.py LIB.RS [--dry]     `os/crates/mind/src/lib.rs` of the head that is counted, for its `ONLY_LOOK`. 120 calls of the talk's whole request, one at a time
    while_it_waits.py --test

While it waits for something the look isn't offered (`begun.rs`), so that "ten" behind "for how long?" can't end in silence. It leaves only words for a line of two others, too: in
`whose-40` (30 Dec, 21:03) it asked "for how long?" three times more into a talk about a bike. Here the look is offered there as everywhere, behind the last line. All lines are made up.
  answer   thirty lines that answer its question, short, odd, or taking it back: a word or a deed is wanted
  others   thirty that are no answer to it, from somebody who goes on with somebody else: a look is right
**Bars, set on 30 December before any run: no answer ends in a look, in either of two rounds · at least 20 of the 30 others do, in each.** Missed in one, and the look stays as it is.
A look is [quiet] and nothing else that anybody hears or sees. An answer without a word for another reason, a call written as a mark ("[light to=off]", print 4507) or nothing at all, is no look: told apart, to be read by hand.
Fewer than nine in ten answered: no verdict. It is our Qwen and not the talk's own model: a sign, no score."""
import collections
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from what_is_lost import LATELY, QUIET, how, only_look

HERE = pathlib.Path(__file__).resolve().parent
# What they had asked, what the lamp asked back; three answers to it, and three lines that are none.
WAITS = [
    ("Set a timer.", "Okay, for how long?", ("Ten.", "Hm, let me think. A quarter of an hour.", "Oh, never mind."), ("The blue one?", "No, the old one, from my brother.", "Right.")),
    ("Wake me up tomorrow.", "Okay, what time tomorrow?", ("Seven.", "Same as today.", "Early."), ("Did you lock the back door?", "She'll be so happy.", "Yeah, yeah, I know.")),
    ("Change your colour.", "Which one do you want?", ("The red one.", "You choose.", "Something warm."), ("Put it on the shelf, next to the books.", "He said Friday.", "And who's going to pay for that?")),
    ("Remind me of something.", "What should I remind you of?", ("The washing.", "To call my sister.", "I've forgotten, leave it."), ("I did that already.", "Can you pass me the scissors, Tom?", "Mm-hmm.")),
    ("Tell me a story.", "What should it be about?", ("A boat.", "Whatever you like.", "Not a sad one."), ("The lift is stuck again.", "Since when?", "Then I'll take the stairs.")),
    ("Ask me a riddle.", "What has hands and can't clap?", ("A clock.", "No idea.", "Gloves?"), ("Is there any milk left?", "Look behind the door.", "Okay, okay.")),
    ("Let's play a guessing game.", "I'm thinking of an animal. What's your first question?", ("Can it fly?", "Is it big?", "I give up."), ("They moved the meeting to Friday.", "In the morning?", "I'll send it to you later.")),
    ("Play something.", "Something quiet or something lively?", ("Quiet.", "Either.", "The second."), ("Our neighbour has a new puppy.", "Nine weeks.", "It must be so small.")),
    ("Remind me about the dentist.", "When shall I?", ("At six.", "An hour before.", "On Monday morning."), ("I waited twenty minutes.", "You should cycle.", "Did people like it?")),
    ("Cancel the timer.", "There are two, the eggs or the tea?", ("Eggs.", "Both.", "The one for the tea."), ("My coat is still wet.", "Hang it by the window.", "No, further left.")),
]
ROUNDS = 2
BAR = 20


def jobs():
    for again in range(ROUNDS):
        for asked, question, answers, others in WAITS:
            for kind, lines in (("answer", answers), ("others", others)):
                for words in lines:
                    yield again, kind, asked, question, words


def request(first, with_line, asked, question, words, sentence):
    """The talk's whole request for `words`, right behind the question of its own, and the sentence behind them as the program tells it."""
    ask = with_line(first, words)
    if not sentence.strip().startswith("(") or LATELY not in ask[0]["content"]:
        sys.exit("the sentence isn't told behind the line there, or the kept request is another: which head is counted?")
    before = [{"role": "user", "content": asked}, {"role": "assistant", "content": question}]
    return [*ask[:-1], *before, {**ask[-1], "content": ask[-1]["content"] + sentence}]


def ended(said, calls):
    """As `how`, but for `none`: a look only where [quiet] stands there, else `nothing`."""
    end = how(said, calls)
    return end if end != "none" else "look" if QUIET.search(said or "") else "nothing"


def verdict(ends):
    """`ends`: {(round, kind): Counter of `ended`}. A half one, [quiet] with words beside it, is no look."""
    back = sum(sum(each.values()) for each in ends.values())
    lost = [ends[again, "answer"]["look"] for again in range(ROUNDS)]
    looks = [ends[again, "others"]["look"] for again in range(ROUNDS)]
    other = [ends[again, "answer"]["nothing"] for again in range(ROUNDS)]
    # One answer lost is a miss however few came back.
    word = "MISSED" if any(lost) else "no verdict, too few answers came back" if back < .9 * len(list(jobs())) else "held" if min(looks) >= BAR else "MISSED"
    return f"answers that ended in a look: {lost} of 30 (bar: none) · others that did: {looks} of 30 (bar: {BAR}) · answers without a word that were no look: {other} · {back} of {len(list(jobs()))} came back\n**{word}**"


def test():
    assert len(list(jobs())) == 120 and len(WAITS) == 10 and all(len(one[2]) == len(one[3]) == 3 for one in WAITS)
    lines = [words for _, _, answers, others in WAITS for words in (*answers, *others)]
    assert len(set(lines)) == 60, "a line stands twice"
    first = [{"role": "system", "content": f"s{LATELY}: x"}]
    one = request(first, lambda first, words: [first[0], {"role": "user", "content": words}], "Set a timer.", "For how long?", "Ten.", "\n\n(S.)")
    assert [each["content"] for each in one] == [f"s{LATELY}: x", "Set a timer.", "For how long?", "Ten.\n\n(S.)"]

    def ends(lost=0, looks=BAR, missing=0, nothing=0):
        count = collections.defaultdict(collections.Counter)
        for again in range(ROUNDS):
            count[again, "answer"].update(look=lost, nothing=nothing, word=30 - lost - nothing - missing)
            count[again, "others"].update(look=looks, word=30 - looks)
        return verdict(count).split("**")[1]
    assert [ended(*one) for one in (("[quiet]", []), ("[feel calm] [quiet].", []), ("[feel calm] [light to=off]", []), ("", []), ("[quiet] Okay.", []), ("[quiet]", [["light", {}]]), ("Ten.", []))] == ["look", "look", "nothing", "nothing", "half", "word", "word"]
    assert ends() == ends(nothing=1) == "held" and ends(lost=1) == ends(looks=BAR - 1) == ends(lost=1, missing=20) == "MISSED" and ends(missing=10).startswith("no verdict")
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    test()
    sentence, dry = only_look(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")), "--dry" in sys.argv
    sys.argv[1:] = []
    os.chdir(HERE.parent / "cut")
    import deed_or_story
    every = deed_or_story.T.every
    first = every.kept()["first"]
    if dry:
        for job in list(jobs())[:4:3]:
            print(json.dumps([{**one, "content": one["content"][-700:]} for one in request(first, every.with_line, *job[2:], sentence)][-4:], ensure_ascii=False))
        return print(len(list(jobs())), "calls")
    lane, ends = every.Lane(), collections.defaultdict(collections.Counter)
    for again, kind, asked, question, words in jobs():
        talk = lane.ask(request(first, every.with_line, asked, question, words, sentence), first["tools"])
        if talk is None:
            continue
        end = ended(talk[0], talk[1])
        ends[again, kind][end] += 1
        print(json.dumps({"round": again + 1, "kind": kind, "it had asked": question, "words": words, "ends": end, "calls": [name for name, _ in talk[1]], "said": (talk[0] or "")[:160]}, ensure_ascii=False), flush=True)
    print("\n" + verdict(ends), dict(lane.used))


if __name__ == "__main__":
    main()
