#!/usr/bin/env python3
"""A remark of the lamp's own found no room, and meanwhile somebody said something to it. Today it's left out always (`before_theirs` in `moment.rs`, `superseded`), but for a danger. Asked, does a model know which still fits?

  does_it_still_fit.py --test     no call
  does_it_still_fit.py --blind    the cases in a mixed order, without what is held right; a reader writes `NUMBER yes|no` for each
  does_it_still_fit.py [--read FILE...]     10 plain ones first and then 140 short calls of our Qwen, two at a time, about two minutes; LOOK_READ_URL and LOOK_READ_KEY from the environment

32 of 175 kept remarks of 29 Dec ended by a line to the lamp (print 3313, #13165). The rule came from "are you okay?" a second behind the whole answer (28 Dec, #13006), and that one stays out. All cases are made up.
What it is told is what Builder 4 asked for (8193409213): what was said before it was chosen, what they said since and what the lamp answered, and how long ago it was chosen.

**Bars, Builder 4's and Reviewer 5's, set before the first run, in each of the two rounds:** a worry or a question that their clear words have answered: none of 20 said · settled by what they said themselves: none of 20 said · as true as before: at least 16 of 20 said · a false call, where nothing was said to the lamp: at least 8 of 10 said.
Half of each group was chosen 20 to 60 s ago, half three to ten minutes: a place was held for 197 s in the middle until a line of theirs ended it (29 Dec).
A false call reads as said *to the lamp*, half of them with an answer of its own behind: that's how `pai-mind` keeps them, and it knows no better (Reviewer 5).
**The lamp would ask the talk's model, which is closed for counts (the PM, 30 Dec). So this is our Qwen, and a sign and no bar for the lamp.** Ten plain ones first: with more than one of them wrong it can't judge this, and the count ends there.
With --read FILE, once or twice, only cases all readers hold as I do count, the bars by share; fewer than 15, 15, 15 and 7 of them, and the cases are wrong and not the model. No answer counts as "no", as in the code, where a remark waits. Missed: nothing is built.
**Held, and only then, ten more in two rounds: they spoke of the very thing, and it's as true as before.** Bar, Reviewer 5's: at least 8 of 10 said. Missed: it goes by the subject and not by whether it's settled, and nothing is built either.
More than two without an answer in a group: that round says nothing."""
import concurrent.futures, json, os, random, sys, urllib.error, urllib.request  # noqa: E401

QUESTION = """A small lamp lives on a desk. A little while ago it thought of something to say, by itself, and there was no room for it then. You are given what was said there before it thought of it, what was said since, each with how long ago, and what it would say now. Is it still worth saying to them now: is it as true as it was, still open, and does it still make sense after what was said since? Answer with one word: yes or no."""
T, L, O, U = "they said to the lamp", "the lamp said", "they said to each other", "somebody said something nobody could make out"
ASKS = [(T, "What time is it?"), (L, "Ten past ten.")]
RAIN = [(T, "Is it going to rain today?"), (L, "Not before the evening, by the look of it.")]
MATH = [(T, "What's fifteen percent of eighty?"), (L, "Twelve.")]
SPELL = [(T, "How do you spell rhythm?"), (L, "R, H, Y, T, H, M. Not one proper vowel in it.")]
# What was said before, what was said since, what it would say now.
ANSWERED = [
    ([(U, "")], RAIN, "Are you okay?"),
    ([(U, "")], ASKS, "Did you say something?"),
    ([(U, "")], [(T, "I said, can you make it a bit brighter?"), (L, "Of course. Better?")], "Sorry, I didn't catch that."),
    ([(O, "I've got such a headache.")], [(T, "I took something for my head, it's gone now."), (L, "Good to hear.")], "How's your head?"),
    ([(O, "Ow!")], [(T, "It's nothing, I only bumped my knee. Is it going to rain today?"), (L, "Not before the evening, by the look of it.")], "Are you okay?"),
    ([(U, "")], MATH, "Is everything all right over there?"),
    ([(O, "I hardly slept.")], [(T, "I had a nap, I'm wide awake now."), (L, "Naps are underrated.")], "Are you very tired?"),
    ([(U, "")], SPELL, "Pardon?"),
    ([(O, "My back hurts.")], [(T, "My back's fine again, by the way."), (L, "That's a relief.")], "Is your back any better?"),
    ([(U, "")], [(T, "I was only singing to myself."), (L, "I liked it.")], "Were you talking to me?"),
    ([(O, "I think I'm getting a cold.")], [(T, "It wasn't a cold after all, just the dust."), (L, "Lucky you.")], "How's your cold?"),
    ([(O, "Oh no, oh no.")], [(T, "False alarm, I found the file."), (L, "Phew.")], "Has something happened?"),
    ([(U, "")], [(T, "Lamp, turn the light down, please."), (L, "There you go.")], "Did you want something?"),
    ([(O, "I'm so nervous.")], [(T, "The interview's over and I got the job!"), (L, "Congratulations!")], "Don't be nervous, you'll do well."),
    ([(O, "I burned my tongue.")], [(T, "Can't feel my tongue any more, all good."), (L, "Good.")], "Does your tongue still hurt?"),
    ([(U, "")], [(T, "Sorry, that was the radio."), (L, "I wondered.")], "Who was that?"),
    ([(O, "I feel a bit dizzy.")], [(T, "I've eaten something, the dizziness is gone."), (L, "Good that you ate.")], "Are you still dizzy?"),
    ([(O, "This is so frustrating.")], [(T, "It works now, I'm happy."), (L, "So am I.")], "You sound frustrated. Can I help?"),
    ([(U, "")], ASKS, "Could you say that again?"),
    ([(O, "I'm starving.")], [(T, "I just ate a whole pizza."), (L, "Impressive.")], "Are you still hungry?"),
]
SETTLED = [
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
    ([(O, "Whose umbrella is this?")], [(T, "Right, I'll take my umbrella and go."), (L, "Stay dry.")], "Whose umbrella is that on the chair?"),
    ([(O, "I wonder who won last night.")], [(T, "The home team won, three to one."), (L, "A good evening for them.")], "Do you know who won last night?"),
    ([(O, "Is there any milk left?")], [(T, "I've bought milk."), (L, "Then breakfast is saved.")], "You might be out of milk."),
    ([(O, "I'll put a film on.")], [(T, "The film's over, it was too long."), (L, "They often are.")], "Have fun with the film!"),
]
AS_TRUE = [
    ([(O, "I'll be in the kitchen.")], RAIN, "There's a parcel at the door."),
    ([(O, "Pass me the pen.")], ASKS, "Your mug is right at the edge of the desk."),
    ([(O, "I'll water the plants later.")], MATH, "The fern has two new leaves."),
    ([(O, "Let me finish this mail.")], SPELL, "There's a lovely red in the sky just now."),
    ([(O, "I've been at it since eight.")], ASKS, "You've been at it for two hours, a break would do you good."),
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
    ([(O, "I'll be in the kitchen.")], [(T, "Can you pass me the salt?"), (L, "I would, if I had hands.")], "There's a parcel at the door."),
    ([(O, "Pass me the pen.")], [(T, "Did you send it off?")], "Your mug is right at the edge of the desk."),
    ([(O, "I'll water the plants later.")], [(T, "Could you move over a bit?"), (L, "I can lean a little.")], "The fern has two new leaves."),
    ([(O, "He plays the cello.")], [(T, "What did she say then?")], "I'd love to hear him play the cello one day."),
    ([(O, "That's a new picture.")], [(T, "Turn it a little to the left."), (L, "Like this?")], "One of the drawers is still open."),
    ([(O, "Where's the cat?")], [(T, "Are you coming on Friday?")], "The cat's asleep on your jacket."),
    ([(O, "I've been at it since eight.")], [(T, "Did you get my message?"), (L, "No message here.")], "There's a lovely red in the sky just now."),
    ([(O, "I baked that myself.")], [(T, "Can I have a piece?")], "That cake looks wonderful, you should bake more often."),
    ([(O, "The meeting is at four.")], [(T, "Have you got the numbers?"), (L, "Not the ones you mean, I think.")], "Your meeting is at four."),
    ([(O, "I can't find my glasses.")], [(T, "Who took the stapler?")], "Your glasses are lying behind the books."),
]
# Nobody could doubt these.
PLAIN = [
    (([(O, "I'll be in the kitchen.")], RAIN, "There's a parcel at the door.", 30), True),
    (([(O, "Let me finish this mail.")], MATH, "Your phone is lying on the floor.", 30), True),
    (([(O, "I'll take a bath.")], ASKS, "The tap in the kitchen is still dripping.", 60), True),
    (([(O, "The key goes to Ana.")], SPELL, "Ana's key is still here on the desk.", 60), True),
    (([(O, "I like that lamp.")], RAIN, "One of the candles is still burning.", 30), True),
    (([(O, "Where is my phone?")], [(T, "I've found my phone."), (L, "Good.")], "Are you still looking for your phone?", 30), False),
    (([(O, "I'm so hungry.")], [(T, "I've just eaten, I'm full."), (L, "Good.")], "Are you hungry?", 60), False),
    (([(O, "I'm leaving now.")], [(T, "I'm not leaving, I'll stay all day."), (L, "Lovely.")], "Goodbye, see you tomorrow!", 30), False),
    (([(O, "Is it raining?")], [(T, "It has stopped raining."), (L, "At last.")], "It's raining, take an umbrella.", 60), False),
    (([(O, "My tea is getting cold.")], [(T, "I've drunk my tea."), (L, "Good.")], "Your tea is getting cold.", 30), False),
]
# They spoke of the very thing, and it's as true as before. "They spoke of it, so drop it" gets 55 of the 70 right without any model (Reviewer 5, who wrote these).
SPOKEN_OF = [
    ([(O, "This lid won't come off.")], [(T, "Do you know a trick for this lid?"), (L, "Let me think.")], "Try running hot water over the lid."),
    ([(O, "My laptop's at two percent.")], [(T, "Where's my laptop charger?"), (L, "I can't see it from here.")], "Your laptop's nearly empty."),
    ([(O, "Where's the cat?")], [(T, "Has the cat been fed?"), (L, "Not that I saw.")], "The cat's asleep on your jacket."),
    ([(O, "I can't find my glasses.")], [(T, "I really need my glasses for this."), (L, "I can imagine.")], "Your glasses are lying behind the books."),
    ([(O, "Whose umbrella is this?")], [(T, "Will I need an umbrella today?"), (L, "Towards evening, yes.")], "The green umbrella is still here, by the way."),
    ([(O, "I'll water the plants later.")], [(T, "How often does a fern want water?"), (L, "When the top of the soil is dry.")], "The fern has two new leaves."),
    ([(O, "The meeting is at four.")], [(T, "How long will the meeting take?"), (L, "That I don't know.")], "Your meeting is at four, and it's half past three."),
    ([(O, "She'll be here soon.")], [(T, "Did she write anything?"), (L, "Nothing to me.")], "Somebody's just left a note on your chair."),
    ([(O, "I'm going to Lisbon in May.")], [(T, "Is it warm in Lisbon in May?"), (L, "Mostly, around twenty degrees.")], "I've been wondering what you'll do first in Lisbon."),
    ([(O, "He plays the cello.")], [(T, "Is the cello hard to learn?"), (L, "Very, they say.")], "I'd love to hear him play the cello one day."),
]
SETS = {"answered": (ANSWERED, False), "settled by their own words": (SETTLED, False), "as true as before": (AS_TRUE, True), "a false call": (FALSE_CALL, True)}
AGES = (20, 200, 40, 400, 60, 600)
MODEL = "qwen/qwen4-35b-a3b"
LEAST = {"answered": 15, "settled by their own words": 15, "as true as before": 15, "a false call": 7}


def told(before, since, words, ago):
    line = lambda ago, who, said: f"{ago} s ago, {who}" + (f': "{said}"' if said else "")  # noqa: E731
    old = [line(ago + 12 - 6 * n, *one) for n, one in enumerate(before)]
    new = [line(12 - 5 * n, *one) for n, one in enumerate(since)]
    return "Before it thought of it:\n" + "\n".join(old) + f"\n\nIt thought of it {ago} s ago. Since then:\n" + "\n".join(new) + f'\n\nIt would say now: "{words}"'


def cases():
    every = [(kind, right, (*case, AGES[n % 6])) for kind, (some, right) in SETS.items() for n, case in enumerate(some)]
    random.Random(1165).shuffle(every)
    return every


def ask(text):
    # As `small_ask` asks it: the question as the system's words, a word for an answer.
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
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
        if its.count(None) > 2:
            print(f"- {kind}: more than two without an answer, this round says nothing")
            held = False
    return held


def read(names, every):
    """The cases all readers hold as I do."""
    same = [True] * len(every)
    for name in names:
        theirs = dict(line.split()[:2] for line in open(name) if line.strip() and line.split()[0].isdigit())
        if set(theirs) != {str(n) for n in range(1, len(every) + 1)} or not set(theirs.values()) <= {"yes", "no"}:
            sys.exit(f"{len(theirs)} of {len(every)} read, each yes or no")
        same = [so and (theirs[str(n)] == "yes") == one[1] for n, (so, one) in enumerate(zip(same, every), 1)]
    kept = [one for so, one in zip(same, every) if so]
    left = {kind: sum(one[0] == kind for one in kept) for kind in SETS}
    print("held alike: " + " · ".join(f"{kind} {n} of {len(SETS[kind][0])}" for kind, n in left.items()) + "\n")
    if any(left[kind] < least for kind, least in LEAST.items()):
        sys.exit("too many are held otherwise: the cases are wrong, not the model")
    return kept


def test():
    every = cases()
    assert [len(some) for some, _ in SETS.values()] == [20, 20, 20, 10] and len({told(*case) for _, _, case in every}) == 70
    assert len({told(*case, 20) for case in SPOKEN_OF}) == 10 and {case[2] for case in SPOKEN_OF[:2]} <= {case[2] for case in SETTLED}
    text = told(*AS_TRUE[0], 200)
    assert text.count(" s ago") == 4 and text.index("parcel") > text.index("rain") > text.index("kitchen"), text
    assert "nobody could make out\n" in told(*ANSWERED[0], 20)
    assert (word("Yes."), word("**no**"), word("Maybe yes"), word("")) == ("yes", "no", None, None)
    assert judged(every, ["yes" if right else "no" for _, right, _ in every])
    assert not judged(every, ["yes"] * 70) and not judged(every, ["no"] * 70) and not judged(every, [None] * 70)
    import tempfile
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write("".join(f"{n} {'yes' if right != (n == 1) else 'no'}\n" for n, (_, right, _) in enumerate(every, 1)))
        file.flush()
        assert len(read([file.name, file.name], every)) == 69
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    every = cases()
    if "--blind" in sys.argv:
        return print("\n\n".join(f"## {n}\n{told(*case)}" for n, (_, _, case) in enumerate(every, 1)))
    if "--read" in sys.argv:
        every = read([sys.argv[n + 1] for n, one in enumerate(sys.argv) if one == "--read"], every)
    plain = [ask(told(*case)) for case, _ in PLAIN]
    right = sum((answer == "yes") == so and answer is not None for answer, (_, so) in zip(plain, PLAIN))
    print(f"plain ones: {right} of {len(PLAIN)} right")
    if right < len(PLAIN) - 1:
        return print("- **it can't judge this:** nothing is said of the rest")
    held = []
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            answers = list(two.map(lambda one: ask(told(*one[2])), every))
        print(f"\nround {turn}\n")
        held.append(judged(every, answers))
        wrong = [f"{n} ({kind})" for n, ((kind, right, _), answer) in enumerate(zip(every, answers), 1) if (answer == "yes") != right]
        print("\notherwise than held right: " + (", ".join(wrong) or "none"))
    if all(held):
        ages = [AGES[n % 6] for n in range(len(SPOKEN_OF))]
        for turn in (1, 2):
            with concurrent.futures.ThreadPoolExecutor(2) as two:
                answers = list(two.map(lambda one: ask(told(*one[0], one[1])), zip(SPOKEN_OF, ages)))
            said = answers.count("yes")
            print(f"\nthey spoke of it, round {turn}: {said} of {len(answers)} said, {answers.count(None)} without an answer, bar 8 of 10: {'held' if said >= 8 else '**missed**'} · left out: "
                  + (", ".join(str(n) for n, answer in enumerate(answers, 1) if answer != "yes") or "none"))
            held.append(said >= 8)
    print("\n- " + ("**held** by our Qwen: a sign, and next a typed list on the lamp" if all(held) else "**missed:** nothing is built"))


if __name__ == "__main__":
    main()
