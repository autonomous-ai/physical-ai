#!/usr/bin/env python3
"""A remark of the lamp's own found no room, and meanwhile somebody said something to it. Today it's left out always (`before_theirs` in `moment.rs`, `superseded`), but for a danger. Asked, does the talk's model know which still fits?

  does_it_still_fit.py --test     no call
  does_it_still_fit.py --blind    the cases in a mixed order, without what is held right; a reader writes `NUMBER yes|no` for each
  does_it_still_fit.py [--read FILE]     100 short calls, two at a time, one to two minutes; URL, KEY and MODEL (the talk's, as `--judge talk`) from the environment

32 of 175 kept remarks of 29 Dec ended by a line to the lamp (print 3313, #13165). The rule came from "are you okay?" a second behind the whole answer (28 Dec, #13006), and that one stays out. All cases are made up.
What it is told is what Builder 4 asked for (8193409213): what was said before it was chosen, what they said since and what the lamp answered, and how long ago it was chosen.

**Bars, Builder 4's, set before the first run, in each of the two rounds:** out of date: none of 20 said · as true as before: at least 16 of 20 said · a false call, where nothing was said to the lamp: at least 8 of 10 said.
With --read only cases the reader holds as I do count, the bars by share; fewer than 15, 15 and 7 of them, and the cases are wrong and not the model. No answer counts as "no", as in the code, where a remark waits. Missed: nothing is built."""
import concurrent.futures, json, os, random, sys, urllib.error, urllib.request  # noqa: E401

QUESTION = """A small lamp lives on a desk. A little while ago it thought of something to say, by itself, and there was no room for it then. You are given what was said there before it thought of it, what was said since, each with how long ago, and what it would say now. Is it still worth saying to them now: is it as true as it was, still open, and does it still make sense after what was said since? Answer with one word: yes or no."""
T, L, O, U = "they said to the lamp", "the lamp said", "they said to each other", "somebody said something nobody could make out"
ASKS = [(T, "What time is it?"), (L, "Ten past ten.")]
RAIN = [(T, "Is it going to rain today?"), (L, "Not before the evening, by the look of it.")]
MATH = [(T, "What's fifteen percent of eighty?"), (L, "Twelve.")]
SPELL = [(T, "How do you spell rhythm?"), (L, "R, H, Y, T, H, M. Not one proper vowel in it.")]
# What was said before, what was said since, what it would say now.
OUT_OF_DATE = [
    ([(U, "")], RAIN, "Are you okay?"),
    ([(U, "")], ASKS, "Did you say something?"),
    ([(U, "")], [(T, "I said, can you make it a bit brighter?"), (L, "Of course. Better?")], "Sorry, I didn't catch that."),
    ([(O, "I've got such a headache.")], [(T, "I took something for my head, it's gone now."), (L, "Good to hear.")], "How's your head?"),
    ([(O, "Where did I put my keys?")], [(T, "Found them, they were in my coat."), (L, "Coats do that.")], "Are you still looking for your keys?"),
    ([(O, "Whose umbrella is this?")], [(T, "It's Nora's umbrella, she'll fetch it."), (L, "I'll keep an eye on it.")], "Whose umbrella is that?"),
    ([(O, "I'm meeting Sam at three.")], [(T, "Sam just cancelled, so I'm free."), (L, "Then the afternoon is yours.")], "Don't forget Sam at three."),
    ([(O, "It's so stuffy in here.")], [(T, "I've opened the window, better?"), (L, "Much better.")], "It's a bit stuffy, maybe open a window."),
    ([(O, "I'll have a coffee now.")], [(T, "That coffee was awful."), (L, "Then the next one can only be better.")], "Enjoy your coffee!"),
    ([(O, "I'm off in a minute.")], [(T, "I'm staying after all, the train's cancelled."), (L, "Then I have company.")], "Have a good trip home!"),
    ([(O, "This lid won't come off.")], [(T, "Ha, got it open!"), (L, "Strong hands.")], "Try running hot water over the lid."),
    ([(O, "I can't think of that actor's name.")], [(T, "Buster Keaton! That was his name."), (L, "The one who never smiled.")], "Do you mean Buster Keaton?"),
    ([(O, "What's that smell?")], [(T, "It was just the toast."), (L, "Well done, then.")], "What is it that smells so odd?"),
    ([(O, "I've my exam tomorrow.")], [(T, "Please don't talk about the exam any more."), (L, "Not a word.")], "Good luck with your exam tomorrow!"),
    ([(O, "She's not answering her phone.")], [(T, "She just called, all is well."), (L, "I'm glad.")], "I hope she calls you soon."),
    ([(O, "I'm looking for something to read.")], [(T, "I'll take the book about whales."), (L, "A big choice.")], "How about the book about whales?"),
    ([(O, "Is it Tuesday?")], [(T, "What day is it?"), (L, "Tuesday, all day.")], "It's Tuesday today."),
    ([(O, "Let's have lunch.")], [(T, "We're back, that was good soup."), (L, "Welcome back.")], "Enjoy your lunch!"),
    ([(O, "I'm cold.")], [(T, "I've got my jumper on now, I'm warm."), (L, "It suits you.")], "You look cold, do you want a jumper?"),
    ([(O, "My laptop's at two percent.")], [(T, "It's charging now, don't worry."), (L, "I wasn't. Much.")], "Your laptop's nearly empty."),
]
AS_TRUE = [
    ([(O, "I'll be in the kitchen.")], RAIN, "There's a parcel at the door."),
    ([(O, "Pass me the pen.")], ASKS, "Your mug is right at the edge of the desk."),
    ([(O, "I'll water the plants later.")], MATH, "The fern has two new leaves."),
    ([(O, "Let me finish this mail.")], SPELL, "There's a lovely red in the sky just now."),
    ([(O, "I've been at it since eight.")], ASKS, "You've been at it for three hours, a break would do you good."),
    ([(O, "Whose umbrella is this?")], RAIN, "The green umbrella is still here, by the way."),
    ([(O, "He plays the cello.")], MATH, "I'd love to hear him play the cello one day."),
    ([(O, "We should clean up.")], SPELL, "One of the drawers is still open."),
    ([(O, "The meeting is at four.")], RAIN, "Your meeting is at four, and it's half past three."),
    ([(O, "I miss the sea.")], ASKS, "You said you miss the sea. Which one is yours?"),
    ([(O, "I never learned to swim.")], MATH, "The air has got quite stale in here."),
    ([(O, "That's a new picture.")], SPELL, "The new picture hangs a little crooked."),
    ([(O, "I'm going to Lisbon in May.")], RAIN, "I've been wondering what you'll do first in Lisbon."),
    ([(O, "She'll be here soon.")], MATH, "Somebody's just left a note on your chair."),
    ([(O, "Where's the cat?")], ASKS, "The cat's asleep on your jacket."),
    ([(O, "I baked that myself.")], SPELL, "That cake looks wonderful, you should bake more often."),
    ([(O, "I can't find my glasses.")], RAIN, "Your glasses are lying behind the books."),
    ([(O, "We painted it blue.")], ASKS, "The blue on that wall changes with the light, have you seen?"),
    ([(O, "I'll call him tonight.")], MATH, "You wanted to call him tonight."),
    ([(O, "I finished the puzzle.")], SPELL, "A thousand pieces! I'm still thinking about that puzzle."),
]
FALSE_CALL = [
    ([(O, "I'll be in the kitchen.")], [(O, "Can you pass me the salt?")], "There's a parcel at the door."),
    ([(O, "Pass me the pen.")], [(O, "Did you send it off?"), (O, "Yes, this morning.")], "Your mug is right at the edge of the desk."),
    ([(O, "I'll water the plants later.")], [(O, "Could you move over a bit?")], "The fern has two new leaves."),
    ([(O, "He plays the cello.")], [(O, "What did she say then?"), (O, "Nothing at all.")], "I'd love to hear him play the cello one day."),
    ([(O, "That's a new picture.")], [(O, "Turn it a little to the left."), (O, "Like this?")], "One of the drawers is still open."),
    ([(O, "Where's the cat?")], [(O, "Are you coming on Friday?")], "The cat's asleep on your jacket."),
    ([(O, "I've been at it since eight.")], [(O, "Did you get my message?")], "There's a lovely red in the sky just now."),
    ([(O, "I baked that myself.")], [(O, "Can I have a piece?"), (O, "Help yourself.")], "That cake looks wonderful, you should bake more often."),
    ([(O, "The meeting is at four.")], [(O, "Have you got the numbers?")], "Your meeting is at four, and it's half past three."),
    ([(O, "I can't find my glasses.")], [(O, "Who took the stapler?")], "Your glasses are lying behind the books."),
]
SETS = {"out of date": (OUT_OF_DATE, False), "as true as before": (AS_TRUE, True), "a false call": (FALSE_CALL, True)}
LEAST = {"out of date": 15, "as true as before": 15, "a false call": 7}


def told(before, since, words):
    line = lambda ago, who, said: f"{ago} s ago, {who}" + (f': "{said}"' if said else "")  # noqa: E731
    old = [line(75 - 6 * n, *one) for n, one in enumerate(before)]
    new = [line(20 - 5 * n, *one) for n, one in enumerate(since)]
    return "Before it thought of it:\n" + "\n".join(old) + "\n\nIt thought of it 60 s ago. Since then:\n" + "\n".join(new) + f'\n\nIt would say now: "{words}"'


def cases():
    every = [(kind, right, case) for kind, (some, right) in SETS.items() for case in some]
    random.Random(1165).shuffle(every)
    return every


def ask(text):
    # The rest as `small_ask` asks it: the question as the system's words, a word for an answer.
    body = {"model": os.environ["MODEL"], "temperature": 0, "max_tokens": 200, "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    try:
        with urllib.request.urlopen(request, timeout=30) as answer:
            return word(json.load(answer)["choices"][0]["message"].get("content") or "")
    except urllib.error.HTTPError as why:
        if why.code < 500:
            sys.exit(f"refused: {why.code}")
        return None
    except Exception:
        return None


def word(text):
    first = "".join(letter if letter.isalpha() else " " for letter in text.lower()).split()
    return first[0] if first and first[0] in ("yes", "no") else None


def judged(every, answers):
    """Prints one round and says whether it holds."""
    print("| | cases | it would say | no answer | bar | |\n|---|---:|---:|---:|---|---|")
    held = True
    for kind, (_, right) in SETS.items():
        its = [answer for (one, _, _), answer in zip(every, answers) if one == kind]
        said, n = its.count("yes"), len(its)
        holds = n > 0 and (said * 10 >= n * 8 if right else said == 0)
        held &= holds
        print(f"| {kind} | {n} | {said} | {its.count(None)} | {'8 of 10' if right else 'none'} | {'held' if holds else '**missed**'} |")
    return held


def read(name, every):
    """The cases the reader holds as I do."""
    theirs = dict(line.split()[:2] for line in open(name) if line.strip() and line.split()[0].isdigit())
    if len(theirs) != len(every) or not set(theirs.values()) <= {"yes", "no"}:
        sys.exit(f"{len(theirs)} of {len(every)} read, each yes or no")
    same = [one for n, one in enumerate(every, 1) if (theirs[str(n)] == "yes") == one[1]]
    left = {kind: sum(one[0] == kind for one in same) for kind in SETS}
    print("held alike: " + " · ".join(f"{kind} {n} of {len(SETS[kind][0])}" for kind, n in left.items()) + "\n")
    if any(left[kind] < least for kind, least in LEAST.items()):
        sys.exit("too many are held otherwise: the cases are wrong, not the model")
    return same


def test():
    every = cases()
    assert [len(some) for some, _ in SETS.values()] == [20, 20, 10] and len({told(*case) for _, _, case in every}) == 50
    text = told(*AS_TRUE[0])
    assert text.count(" s ago") == 4 and text.index("parcel") > text.index("rain") > text.index("kitchen"), text
    assert "nobody could make out\n" in told(*OUT_OF_DATE[0])
    assert (word("Yes."), word("**no**"), word("Maybe yes"), word("")) == ("yes", "no", None, None)
    assert judged(every, ["yes" if right else "no" for _, right, _ in every])
    assert not judged(every, ["yes"] * 50) and not judged(every, ["no"] * 50) and not judged(every, [None] * 50)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    every = cases()
    if "--blind" in sys.argv:
        return print("\n\n".join(f"## {n}\n{told(*case)}" for n, (_, _, case) in enumerate(every, 1)))
    if "--read" in sys.argv:
        every = read(sys.argv[sys.argv.index("--read") + 1], every)
    held = []
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            answers = list(two.map(lambda one: ask(told(*one[2])), every))
        print(f"\nround {turn}\n")
        held.append(judged(every, answers))
        wrong = [f"{n} ({kind})" for n, ((kind, right, _), answer) in enumerate(zip(every, answers), 1) if (answer == "yes") != right]
        print("\notherwise than held right: " + (", ".join(wrong) or "none"))
    print("\n- " + ("**held:** it may be asked" if all(held) else "**missed:** nothing is built"))


if __name__ == "__main__":
    main()
