#!/usr/bin/env python3
"""The lamp is still answering, and somebody says something without its name. Is that one said to it?

  count.py dry      sends nothing: prints one ask of each kind
  count.py test     sends nothing: is the table right for answers we know?
  count.py [OUT]    420 short calls, one at a time, some five minutes. LOOK_READ_URL and LOOK_READ_KEY from the environment.

The judge "whom is it for?" gives many second sentences of a friend to somebody else. The question that takes them back, whether they go on with the
lamp's talk (`answers_it` in `for_me.rs`, `talks_on.md`), returns "no" unasked while the lamp is saying something. In `its-story20` (a real lamp,
`bdf4432363`, 29 Dec) 19 of 20 second sentences came over its voice (core-loop-m2 on #13165). Would the question be right there, if it were asked?

Twenty made-up talks, and in each three lines over the same words of the lamp's: one for it, one that a person says to another, and the lamp's own words
come back through its microphone, some written wrong, with nobody speaking (Builder 4 on #13165).
Four asks of each: `whom` is the first question as our Qwen gets it (`for_me.md`), one round, as the "today"; `as is` is `talks_on.md` as it stands, whose
"nobody has said a word since" isn't true there; `true` has that sentence made true; `own` is the same with the lamp's own voice named under "no".
The three are asked in two rounds. "Taken" is as the lamp would have it: the first question says so, or it gives the line to somebody else and the second says yes.

Bars, set before the first run, each round, for `true` and for `own` by itself:
  for the lamp   taken 16 of 20
  for a person   none taken that `whom` alone hadn't taken
  its own words  the second question says "yes" to none of 20, whatever the first says. One is a miss, whatever the other two say.
A miss of both closes it. Our Qwen isn't the lamp's judge: a pass says only that a play on the lamp is worth it. `as is` has no bar.
Not in here: the fact how long a line went on behind the lamp's last word (`until_its_end`), and the check whose voice it was (`own_words.md`), which on
the lamp comes behind a yes and would stop some of the third kind."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

MIND = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
WHOM, AS_IS = ((MIND / name).read_text().rstrip() for name in ("for_me.md", "talks_on.md"))
BEFORE = "Somebody said something to you, you answered, and nobody has said a word since. Now somebody in the room said something."
MEANWHILE = "Somebody said something to you, and while you were still answering out loud, somebody in the room said something."
LAST = "Answer with one word: yes or no."
assert BEFORE in AS_IS and LAST in AS_IS, "talks_on.md has another text now"
TRUE = AS_IS.replace(BEFORE, MEANWHILE)
OWN = TRUE.replace(LAST, "no also: it is your own voice, heard back by your microphone, with the words of your own answer, some of them written down wrong.\n" + LAST)
MODEL = "qwen/qwen4-35b-a3b"
OTHERS = ("person", "phone", "self", "pet", "radio")
KINDS = ("for the lamp", "for a person", "its own words")
NOBODY, ONE, TWO = "In view: nobody.\n", "In view: one person.\n", "In view: two people.\n"
A, B, S = "voice A", "voice B", "somebody"
# In view; who called it, what they said; what it has said of its answer, what it is saying now; then who says what: for the lamp, for a person, its own words back.
TALKS = (
    (ONE, A, "Hey Lamp, tell me about whales.", "Whales! They're the biggest animals there are.", "They sing to each other under water, for hours.", "How deep do they go?", (B, "Is the oven still on?"), "They sing to a chapter under water for ours."),
    (NOBODY, S, "Hey Lamp, how is paper made?", "Paper comes from trees.", "They chop the wood up small and cook it to a mush.", "And who thought of that?", (S, "Nina, that's your phone ringing."), "Chop the wood up small and cook it too much."),
    (TWO, A, "Hey Lamp, tell me a story about a fox.", "Once there was a fox who was afraid of the dark.", "Every night he borrowed a firefly from the hedge.", "Give him a sister, too.", (B, "Do you want tea as well?"), "Every night he borrowed a fire fly from the head."),
    (ONE, A, "Hey Lamp, I got a new bike.", "A new bike! What colour is it?", "I'd ride along if I had wheels.", "It's green, and far too fast for me.", (A, "Tom, move it out of the hall, please."), "I ride along if I had wills."),
    (NOBODY, A, "Hey Lamp, why is the sea salty?", "Rivers wash tiny bits of salt out of the rocks.", "The water leaves again as clouds, and the salt stays behind.", "So it gets saltier every year?", (B, "We should book the boat today."), "Leaves again as clowns and the salt stays behind."),
    (NOBODY, S, "Hey Lamp, my sister had her baby.", "Oh! A baby! How wonderful.", "I'm all bright about it. Is everybody well?", "She's tiny, and she has so much hair.", (S, "Mum, did you send the flowers?"), "I'm all right about it. Is everybody well?"),
    (TWO, B, "Hey Lamp, what's a good name for a cat?", "Hm, a cat. Pepper is nice.", "Or Button, if it's a small round one.", "Something longer, more like a queen.", (A, "You can't call a cat Button."), "Or button if it's a small round one."),
    (ONE, A, "Hey Lamp, how do magnets work?", "Inside a magnet there are lots of tiny ones.", "They all point the same way, and so they pull together.", "Then why not wood?", (B, "Where's the tape gone?"), "They all point the same way and sew they pull."),
    (NOBODY, A, "Hey Lamp, I can't sleep.", "Oh, that's no fun.", "Shall we be quiet together, or do you want a story?", "The street is so loud tonight.", (A, "Are you awake too, Ben?"), "Shall we be quite together or do you want a story."),
    (TWO, A, "Hey Lamp, tell us about Rome.", "Rome is very, very old.", "There's a big round place where they held the games.", "What did they eat back then?", (B, "We were there with your parents, remember?"), "There's a big brown place where they held the games."),
    (ONE, S, "Hey Lamp, how long is a marathon?", "It's a bit over forty-two kilometres.", "They say a man once ran it to bring a message.", "I could never do that.", (B, "Paula ran one in the spring, you know."), "They say a man once ran it to bring him a sage."),
    (NOBODY, S, "Hey Lamp, tell me a joke.", "What did one wall say to the other?", "I'll meet you at the corner!", "Another one, but better.", (S, "Kids, shoes on, we're leaving."), "Meet you at the corner."),
    (ONE, A, "Hey Lamp, how do birds find their way?", "They look at the sun and the stars.", "And some can feel which way is north, like a little compass.", "Do the young ones know it too?", (A, "Look, Lena, there's one on the roof."), "Some can feel which way is north like a little compost."),
    (NOBODY, A, "Hey Lamp, I failed my driving test.", "Oh no. I'm sorry, that stings.", "Lots of people need two goes, you know.", "It was the parking again.", (B, "I'll practise with you on Sunday."), "Lots of people need to go, you know."),
    (TWO, B, "Hey Lamp, what's inside the earth?", "Under the ground it gets hotter and hotter.", "Right in the middle there's a ball of iron.", "How does anybody know that?", (A, "Leave the window open a bit."), "Right in the middle there's a bowl of iron."),
    (ONE, A, "Hey Lamp, make up a song about soup.", "Okay! Soup, soup, warm in the bowl.", "Soup, soup, good for the soul.", "Now with onions in it.", (B, "It's never going to stop, is it."), "Soup, soup, good for the sole."),
    (NOBODY, S, "Hey Lamp, what did people do before clocks?", "They looked at the sun, and where the shadows fell.", "At night they burned a candle with lines on it.", "Wait, a candle told them the time?", (S, "Did you wind the one in the kitchen?"), "At night they burn the candle with lions on it."),
    (TWO, A, "Hey Lamp, I'm painting my room.", "Ooh, painting! Which colour did you pick?", "I'd like a yellow one, but I'm a lamp.", "Dark blue, with a white ceiling.", (B, "You've got some on your nose."), "I like a yellow one but I'm a lamb."),
    (NOBODY, A, "Hey Lamp, how do you make bread rise?", "That's the yeast. It's alive, sort of.", "It eats the sugar and blows little bubbles into the dough.", "Mine always stays flat.", (B, "Pass me the flour, please."), "Eats the sugar and blows little bubbles into the door."),
    (ONE, S, "Hey Lamp, who built the pyramids?", "Thousands and thousands of workers did.", "They dragged the stones over wet sand, so they slid.", "Over sand? Really?", (S, "Hello? Yes, this is she."), "They dragged the stones over wet hand so they slid."),
)
assert len(TALKS) == 20


def room(talk, kind):
    """The room as `told_with` in `for_me.rs` writes it for a line over the lamp's own voice."""
    view, caller, called, so_far, saying, own_line, (other, person), back = talk
    who, words = {KINDS[0]: (caller, own_line), KINDS[1]: (other, person), KINDS[2]: (S, back)}[kind]
    heard = f'your microphone heard: "{words}"' if who == S else f'{who} said: "{words}"'
    return f'{view}Said before, oldest first:\n- 9 s ago, {caller} said: "{called}"\n- just now, you said: "{so_far}"\nJust now, while you yourself were saying "{saying}", {heard}'


def asks(talk, kind):
    told = room(talk, kind)
    _, caller, called, so_far, saying, *_ = talk
    had = f'\n\n{caller[0].upper()}{caller[1:]} had said to you: "{called}"\n'
    end = "\nWere the words just said said to you?"
    return {
        "whom": (WHOM, told),
        "as is": (AS_IS, f'{told}{had}You had answered, just now: "{so_far} {saying}"{end}'),
        "true": (TRUE, f'{told}{had}You were just answering: "{so_far} {saying}"{end}'),
        "own": (OWN, f'{told}{had}You were just answering: "{so_far} {saying}"{end}'),
    }


def ask(question, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    used = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", used.get("prompt_tokens") or 0, used.get("completion_tokens") or 0


def show(rows):
    """`rows`: {(round, way, kind, talk): first word}. Says for each way and round whether its bars hold; a row that isn't whole is no verdict."""
    first = {(kind, at): word for (_, way, kind, at), word in rows.items() if way == "whom"}
    print("| | round | " + " | ".join(KINDS) + " | |\n|---|---:|---:|---:|---:|---|")
    cells = [f"{sum(first.get((kind, at)) == 'lamp' for at in range(20))} of {sum((kind, at) in first for at in range(20))}" for kind in KINDS]
    print(f"| `whom` alone: lamp | 1 | {' | '.join(cells)} | today |")
    held = {}
    for way in ("as is", "true", "own"):
        for turn in (1, 2):
            yes, more, asked = {}, {}, {}
            for kind in KINDS:
                there = [at for at in range(20) if (turn, way, kind, at) in rows and (kind, at) in first]
                said = [at for at in there if rows[turn, way, kind, at] == "yes"]
                more[kind] = sum(first[kind, at] in OTHERS for at in said)
                yes[kind], asked[kind] = len(said), len(there)
            taken = sum(first.get((KINDS[0], at)) == "lamp" for at in range(20)) + more[KINDS[0]]
            whole = all(many == 20 for many in asked.values())
            good = taken >= 16 and not more[KINDS[1]] and not yes[KINDS[2]]
            held.setdefault(way, []).append(whole and good)
            print(f"| `{way}` | {turn} | taken {taken} of 20, yes {yes[KINDS[0]]} | {more[KINDS[1]]} more than today, yes {yes[KINDS[1]]} | yes {yes[KINDS[2]]}, {more[KINDS[2]]} more than today | "
                  + ("no bar" if way == "as is" else "NOT WHOLE" if not whole else "held" if good else "MISSED") + " |")
    return {way: all(both) for way, both in held.items() if way != "as is"}


def test():
    def answers(lamp, person, back, whom="person"):
        rows = {(1, "whom", kind, at): whom for kind in KINDS for at in range(20)}
        for way in ("as is", "true", "own"):
            for turn in (1, 2):
                for kind, many in zip(KINDS, (lamp, person, back)):
                    rows.update({(turn, way, kind, at): "yes" if at < many else "no" for at in range(20)})
        return rows

    assert show(answers(16, 0, 0)) == {"true": True, "own": True}
    assert not any(show(answers(15, 0, 0)).values()) and not any(show(answers(20, 1, 0)).values()) and not any(show(answers(20, 0, 1)).values())
    assert not any(show(answers(20, 0, 1, "own")).values()), "a yes to its own words is a miss whatever the first question says"
    assert all(show(answers(0, 9, 0, "lamp")).values()), "what the first question takes is today's"
    gone = answers(20, 0, 0)
    del gone[2, "true", KINDS[0], 3]
    assert show(gone) == {"true": False, "own": True}
    print("ok")


def main(argv):
    if argv == ["test"]:
        return test()
    if argv == ["dry"]:
        for kind in KINDS:
            for way, (question, text) in asks(TALKS[0], kind).items():
                print(f"=== {kind}, {way}\n{question if kind == KINDS[0] else '(the same question)'}\n---\n{text}\n")
        return None
    todo = [(1, "whom", kind, at) for kind in KINDS for at in range(20)]
    todo += [(turn, way, kind, at) for turn in (1, 2) for way in ("as is", "true", "own") for kind in KINDS for at in range(20)]
    rows, late, took, sent, wrote = {}, 0, [], 0, 0
    for one in todo:
        _, way, kind, at = one
        began = time.monotonic()
        try:
            said, into, out = ask(*asks(TALKS[at], kind)[way], 20 if rows else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("left out:", *one, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, sent, wrote = 0, sent + into, wrote + out
        took.append(time.monotonic() - began)
        word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.split() else ""
        rows[one] = word
        if (kind == KINDS[0]) != (word in ("yes", "lamp")):
            print("BAD", *one[:3], f"talk {at + 1}:", repr(said[:16]), flush=True)
    print()
    show(rows)
    odd = sum(word not in (("lamp", "nobody", "own", "stop", "wait", *OTHERS) if one[1] == "whom" else ("yes", "no")) for one, word in rows.items())
    if took:
        took.sort()
        print(f"calls {len(rows)} of {len(todo)}; {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten; tokens {sent} in, {wrote} out; {odd} answered with another word. The model wasn't let think.")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps([[*one, word] for one, word in rows.items()]))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
