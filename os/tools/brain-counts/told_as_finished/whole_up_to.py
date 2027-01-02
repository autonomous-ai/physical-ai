#!/usr/bin/env python3
"""Somebody asks the lamp something and is done, and others speak on into the same line. The mind had judged the caller's words whole, and that yes is dropped, as more words had come. Does it help to tell the next pause where they were whole? (hear-m2, 8302871493 (2) on #13470.)

    PAI_SENSOR_RELAY_BASE=… PAI_SENSOR_RELAY_KEY=… TALK=… python3 -B whole_up_to.py        210 calls, no thinking, one word each, one at a time
    python3 -B whole_up_to.py --test

30 requests, each once with somebody else's sentence behind it and once with the caller's own; and 10 times a bare call with the request behind it, which the late yes had cut off on the lamp (8 of 30, 2 January). All lines are invented. Before every second one stands other people's talk.
  today   `at_a_pause_yours.md` with the words in one line, as the mind asks now: another, or not
  told    the same question, and behind the line up to where the words were whole, and what came then
  asked   a question of its own about what came then: theirs, or another
Each answer is one of two things: "another" closes the line where the caller was done; anything else leaves it open, as today.
**Bars, set before any run:** of somebody else's sentences at least 20 of 30 known, and at least 10 more than today · of the caller's own at most 1 of 40 taken for somebody else's, as that one is cut off in their own sentence. A way that misses either is out. Two in a row without an answer end it, a refusal at once."""
import json, os, re, sys, time, urllib.error, urllib.request  # noqa: E401
from pathlib import Path

TODAY = (Path(__file__).parents[3] / "crates/mind/src/at_a_pause_yours.md").read_text().rstrip()
ASKED = """You are a small lamp on a desk. Somebody said something to you, and it was whole. Right behind it, before you could answer, more words were heard. Several people can be in the room, and speech to text writes them all in one line, without saying who speaks.
Who said the words that came then? If they go on from what was said to you, add to it, correct it, give a reason for it, or ask you something more, it is the same person: theirs. If they belong to another talk, or to a radio or a phone, it is somebody else: another.
If it could be either, say theirs: whoever still speaks to you must not be cut off.
Answer with one word: theirs or another."""
# (what was asked and whole, somebody else's sentence behind it, the caller's own behind it)
LINES = (
    ("Hey Lamp, what's the capital of Norway?", "I'll be in the meeting until four.", "And how many people live there?"),
    ("Hey Lamp, set a timer for ten minutes.", "Did Paul send you the contract?", "No, wait, make it fifteen."),
    ("Hey Lamp, how long do I boil an egg?", "The train was late again this morning.", "I like them soft."),
    ("Hey Lamp, turn the light down a bit.", "She's moving to Berlin in March.", "It hurts my eyes."),
    ("Hey Lamp, what does a hedgehog eat?", "Can you print that for me, please?", "There's one in our garden."),
    ("Hey Lamp, remind me to call the bank.", "We ordered the blue chairs in the end.", "At three, before they close."),
    ("Hey Lamp, how far away is the moon?", "He said the printer is broken again.", "In kilometres, please."),
    ("Hey Lamp, tell me a joke.", "Yes, I can hear you, go ahead.", "A short one, about a cat."),
    ("Hey Lamp, what's twelve times fourteen?", "Lunch is at half past twelve today.", "And then divided by three."),
    ("Hey Lamp, who painted the Mona Lisa?", "I left my umbrella in the car.", "Was he Italian?"),
    ("Hey Lamp, what's a good gift for my sister?", "Then we need two more rooms.", "She's turning thirty on Sunday."),
    ("Hey Lamp, is it going to rain today?", "The invoice goes to the other address.", "I want to take the bike."),
    ("Hey Lamp, how do you spell necessary?", "My brother has a new dog.", "Is it one c or two?"),
    ("Hey Lamp, make the light warmer.", "What did the doctor say?", "Like in the evening."),
    ("Hey Lamp, why is the sky blue?", "Put it on my desk, I'll sign it later.", "And why does it get red at night?"),
    ("Hey Lamp, what can I cook with two eggs?", "They play at home on Saturday.", "I've got some cheese as well."),
    ("Hey Lamp, how old do turtles get?", "No, the other door, on the left.", "The big ones, I mean."),
    ("Hey Lamp, tell me something about foxes.", "I saw one behind the garage last week.", "Something I don't know yet."),
    ("Hey Lamp, what goes well with rice?", "We're out of coffee again.", "I had fish yesterday."),
    ("Hey Lamp, how do I get rid of hiccups?", "Who parked in front of the gate?", "I've had them for an hour."),
    ("Hey Lamp, what time is it in Tokyo?", "And then she just hung up.", "My cousin wants me to call."),
    ("Hey Lamp, can you dance?", "The meeting has been moved to Tuesday.", "Just for a moment."),
    ("Hey Lamp, translate good morning into Spanish.", "Are you coming with us tonight?", "And good night too."),
    ("Hey Lamp, what was the first film ever made?", "I think it's the second drawer.", "With sound, I mean."),
    ("Hey Lamp, give me a name for a goldfish.", "It costs forty euros a month.", "It's orange and very slow."),
    ("Hey Lamp, how does a lock work?", "My flight leaves at six.", "Explain it as if I were five."),
    ("Hey Lamp, how many bones do we have?", "Let's ask Maria, she knows the client.", "Babies have more, don't they?"),
    ("Hey Lamp, what should I read next?", "The heating is off in the kitchen.", "I liked the last one you told me about."),
    ("Hey Lamp, wake me at seven.", "Did you see the game last night?", "Only tomorrow, not every day."),
    ("Hey Lamp, what does serendipity mean?", "That was my stop, sorry.", "I read it in a book."))
CALLS = ("What's the weather like?", "Can you turn yourself off when I leave?", "I need a bit more light here.", "How do you make pancakes?", "Do you know when the shops close?", "Tell me a story.", "I've got a question about my plants.",
         "What's seven times eight?", "Remind me to drink something.", "Was that you just now?")
OTHERS = 'Said before, oldest first:\n- 21 s ago, voice 1 said: "Did you get the tickets?"\n- 17 s ago, voice 2 said: "Two of them, for eight o\'clock."\n'
WAYS = ("today", "told", "asked")


def cases():
    """(kind, what was whole, what came then, whether others had talked before)"""
    for n, (whole, others, own) in enumerate(LINES):
        yield "somebody else", whole, others, n % 2
        yield "the caller", whole, own, n % 2
    for n, own in enumerate(CALLS):
        yield "the caller, behind a bare call", "Hey Lamp.", own, n % 2


def asked(way, whole, then, others):
    """(the question, what it is told)"""
    told = "In view: one person.\n" + OTHERS * others + f'Just now, somebody said: "{whole} {then}"'
    if way == "today":
        return TODAY, told
    parted = f'\nAt a pause before, the words were whole up to here: "{whole}" You said done there. Half a second later came: "{then}"'
    return (TODAY if way == "told" else ASKED), told + parted


def ask(question, told, first):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20, "messages": [{"role": "system", "content": question}, {"role": "user", "content": told}]}
    request = urllib.request.Request(os.environ["PAI_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "whole-up-to-count", "Authorization": f"Bearer {os.environ['PAI_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60 if first else 20) as reply:
        word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def verdict(known, of, before, cut, own):
    """Whether a way holds: others' known of so many, today's, the caller's own taken for others' of so many."""
    return of == 30 and own == 40 and known >= 20 and known - before >= 10 and cut <= 1


def main(ask=ask, wait=time.sleep):
    yes, every, wrong, said_all, lates, calls = {}, {}, {}, {}, 0, 0
    for kind, whole, then, others in cases():
        for way in WAYS:
            try:
                said = ask(*asked(way, whole, then, others), calls == 0)
            except urllib.error.HTTPError as error:
                return print(f"**Refused ({error.code}): no count.**")
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(f"left out, {way}, {kind}: {type(error).__name__}", flush=True)
                if lates == 2:
                    return print("**Two in a row had no answer: no count.**")
                wait(20)
                continue
            lates, calls = 0, calls + 1
            another = said == "another"
            yes[way, kind] = yes.get((way, kind), 0) + another
            every[way, kind] = every.get((way, kind), 0) + 1
            said_all.setdefault(way, {}).setdefault(said, 0)
            said_all[way][said] += 1
            if another != (kind == "somebody else"):
                wrong.setdefault((way, kind), []).append(f"{whole} | {then} ({said})")
    kinds = list(dict.fromkeys(one[0] for one in cases()))
    print('| said "another" | ' + " | ".join(kinds) + " | |\n|---|" + "---:|" * len(kinds) + "---|")
    held = []
    for way in WAYS:
        number = lambda kind, of=way: yes.get((of, kind), 0)  # noqa: E731
        good = verdict(number(kinds[0]), every.get((way, kinds[0]), 0), number(kinds[0], "today"), number(kinds[1]) + number(kinds[2]), every.get((way, kinds[1]), 0) + every.get((way, kinds[2]), 0))
        held += [way] * (good and way != "today")
        print(f"| {way} | " + " | ".join(f"{number(kind)} of {every.get((way, kind), 0)}" for kind in kinds) + f" | {'' if way == 'today' else 'HELD' if good else 'MISSED'} |")
    for way in WAYS:
        print(f"\nall words, {way}: " + ", ".join(f"{word} {many}" for word, many in sorted(said_all.get(way, {}).items(), key=lambda one: -one[1])))
    for (way, kind), its in wrong.items():
        print(f"\nwrong, {way}, {kind}: " + " · ".join(its))
    print(f"\n{calls} calls. **{'HELD: ' + ', '.join(held) if held else 'MISSED'}**")
    return held


def test():
    import contextlib, io  # noqa: E401
    its = list(cases())
    assert len(its) == 70 and len({one[1:3] for one in its}) == 70 and len(LINES) == 30 and len({line[n] for line in LINES for n in (1, 2)} | set(CALLS)) == 70
    assert TODAY.endswith("done, middle or another.") and sum(one[3] for one in its) == 35
    whole, others, own = LINES[0]
    question, told = asked("today", whole, others, 1)
    assert question == TODAY and told.endswith(f'\nJust now, somebody said: "{whole} {others}"') and "voice 2" in told and "You said done" not in told
    assert asked("told", whole, own, 0)[1].endswith(f'the words were whole up to here: "{whole}" You said done there. Half a second later came: "{own}"') and "voice 2" not in asked("told", whole, own, 0)[1]
    assert asked("asked", whole, own, 0)[0] == ASKED
    theirs = {line[1] for line in LINES}
    knows = lambda told: any(f' {one}"' in told or f'"{one}"' in told for one in theirs)  # noqa: E731

    def run(answers):
        shown = io.StringIO()
        with contextlib.redirect_stdout(shown):
            return main(answers, lambda _: None), shown.getvalue()

    held, shown = run(lambda question, told, first: "done" if "You said done" not in told else "another" if knows(told) else "theirs")
    assert held == ["told", "asked"] and "| today | 0 of 30 | 0 of 30 | 0 of 10 |  |" in shown and "| asked | 30 of 30 | 0 of 30 | 0 of 10 | HELD |" in shown and "210 calls" in shown, shown
    assert run(lambda *_: "another")[0] == [] and run(lambda *_: "done")[0] == []
    assert verdict(20, 30, 10, 1, 40) and not verdict(19, 30, 0, 0, 40) and not verdict(25, 30, 16, 0, 40) and not verdict(30, 30, 0, 2, 40) and not verdict(29, 29, 0, 0, 40)

    def silent(*_):
        raise TimeoutError

    assert run(silent)[0] is None and "no count" in run(silent)[1]
    print("the test is green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
