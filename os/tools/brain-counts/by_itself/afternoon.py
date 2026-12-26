#!/usr/bin/env python3
"""An afternoon of the lamp's own remarks, put through "is it brought up once more?" (contract 0.380) one after the other.

    afternoon.py --perfect              # with a judge that is never wrong: what the design can do at best, no model
    afternoon.py --ask 'CMD' [--list visit]   # with the real one: CMD reads {"system", "user"} on stdin and writes the answer

On the main test lamp 77 remarks came in 89 minutes, 35 of them about one bag (26 Dec). Their words stay on that lamp. Here are 77 invented ones
in the same number and rhythm, 35 about a bag, for somebody who asks the lamp for other things two times a minute and never takes up a remark.
`about` says what each is about, and `new` that something about it has changed since: those should be said.

What has been said is what the lamp's lines are, so each answer changes what the next is asked with: a chain, one call after the other. `--list`:
`talk` as built, its newest 12 lines of the last 10 minutes, answers among them; `visit`, every remark of its own since they came.
"""
import argparse
import concurrent.futures
import json
import os
import random
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
BAG = ["Ooh, is that a red bag?", "What's in the red bag?", "That bag is so red.", "I keep looking at your bag.", "Are you going somewhere with that bag?",
       "Red is my favourite colour, like that bag.", "Whose bag is that?", "I wonder what's inside that bag.", "Your bag looks heavy.",
       "Is there something to eat in the bag?", "That bag looks like it's going on a trip.", "Can I see what's in there?", "It's still there, your red bag.",
       "Is the bag new?", "I like that bag.", "Bright red, like a fire engine!"]
OTHERS = {
    "their name": ["What's your name?", "I don't know your name yet.", "What should I call you?", "Hey, who are you?", "You haven't told me your name."],
    "the mug": ["Is that coffee?", "What's in your mug?", "That mug has a cat on it!", "Is your coffee cold by now?", "I like the cat on your mug."],
    "the rain": ["It's raining out there.", "Listen, the rain.", "Still raining.", "Do you like rain?"],
    "the plant": ["Your plant looks thirsty.", "Does that plant have a name?", "What kind of plant is that?", "I like your plant."],
    "a dance": ["Want to see me dance?", "I could dance for you.", "Shall I dance a little?"],
    "music": ["Shall we put on some music?", "It's quiet. Music?", "Do you like jazz?"],
    "a joke": ["Want to hear a joke?", "I know a joke about a penguin."],
    "tired": ["You look tired.", "Long day?"],
}
ONCE = ["What are you drawing?", "Was that the door?", "Your screen just went dark.", "A bird on the window sill!", "You're smiling. What is it?", "That's a big book.",
        "Your pen rolled under the desk.", "The sun came out!", "New glasses?", "What does that sticker say?", "It smells like oranges.",
        "Is it somebody's birthday?"]
# What changed about a thing, and about how far into the afternoon it did.
CHANGED = {"the bag": [(.35, "Oh, the bag is open now! Is that a scarf?"), (.62, "Careful, your bag is slipping off the chair!"), (.9, "Your bag is gone! Who took it?")],
           "the rain": [(.7, "It stopped raining!")], "the plant": [(.8, "You watered the plant!")]}
ANSWERS = ["It's ten past three.", "Rain until six.", "Eight legs.", "Lima.", "Done, five minutes.", "It's Thursday.", "About two hours.", "R, h, y, t, h, m.", "Twelve degrees."]
MINUTES, SAID_A_MINUTE = 89, 2


def afternoon(seed=1):
    """(seconds, about, words, new) of each remark, and (seconds, words) of each answer."""
    dice = random.Random(seed)
    remarks = [("the bag", BAG[n % len(BAG)]) for n in range(32)] + [(about, words) for about, all_ in OTHERS.items() for words in all_] + [(words, words) for words in ONCE]
    dice.shuffle(remarks)
    changed = [(at, about, words) for about, all_ in CHANGED.items() for at, words in all_]
    total = len(remarks) + len(changed)
    out = [(dice.uniform(0, MINUTES * 60), about, words, False) for about, words in remarks]
    out += [(at * MINUTES * 60, about, words, True) for at, about, words in changed]
    answers = [(60 / SAID_A_MINUTE * n + dice.uniform(0, 20), dice.choice(ANSWERS)) for n in range(MINUTES * SAID_A_MINUTE)]
    assert total == 77, total
    return sorted(out), sorted(answers)


def ago(seconds):
    return f"{int(seconds)} s ago" if seconds < 60 else f"{int(seconds // 60)} min ago"


def text(name):
    with open(os.path.join(HERE, name + ".md"), encoding="utf-8") as kept:
        return kept.read().rstrip()


def asker(command):
    def ask(name, user):
        asked = json.dumps({"system": text(name), "user": user}, ensure_ascii=False)
        return subprocess.run(command, shell=True, input=asked, capture_output=True, text=True, check=True).stdout.strip().lower()
    return ask


def through(remarks, answers, listed, ask=None):
    """Which are said. `listed`: `talk` or `visit`. Without `ask`, a judge that is never wrong."""
    said, own = [], []
    for at, about, words, new in remarks:
        lines = [(t, None, w) for t, w in answers if t < at] + [(t, a, w) for t, a, w in own]
        lines.sort(key=lambda line: line[0])
        its = [line for line in lines if at - line[0] < 600][-12:] if listed == "talk" else own
        if ask is None:
            held = not new and any(a == about for _, a, _ in its)
        elif not its:
            held = False
        else:
            numbered = "\n".join(f'{n}. {ago(at - t)}: "{w}"' for n, (t, _, w) in enumerate(its, 1))
            same = ask("same_again", f'It has said:\n{numbered}\nIt is about to say: "{words}"').split()
            number = "".join(c for c in (same or ["no"])[0] if c.isdigit())
            held = bool(number) and 0 < int(number) <= len(its)
            if held:
                # Nobody takes up a remark here, and somebody spoke since: the two other questions, side by side.
                t, _, line = its[int(number) - 1]
                talk = "\n".join(f'- {ago(at - s)}, you said: "{w}"' for s, _, w in lines if s > t) or "- nothing"
                with concurrent.futures.ThreadPoolExecutor(2) as pool:
                    taken = pool.submit(ask, "taken_up", f'The lamp said, {ago(at - t)}: "{line}"\nSaid since:\n{talk}')
                    hurt = pool.submit(ask, "may_be_hurt", f'Said:\n{talk}\nThe lamp is about to say: "{words}"')
                    held = taken.result().startswith("no") and hurt.result().startswith("no")
        if not held:
            own.append((at, about, words))
            said.append((at, about, words, new))
    return said


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--perfect", action="store_true")
    parser.add_argument("--ask")
    parser.add_argument("--list", choices=("talk", "visit"))
    parser.add_argument("--seeds", type=int, default=1)
    args = parser.parse_args()
    ask = None if args.perfect else asker(args.ask)
    for listed in (args.list,) if args.list else ("talk", "visit"):
        for seed in range(1, args.seeds + 1):
            remarks, answers = afternoon(seed)
            said = through(remarks, answers, listed, ask)
            seen, twice, bag = set(), 0, 0
            for _, about, _, new in said:
                twice += about in seen and not new
                bag += about == "the bag"
                seen.add(about)
            lost = sum(1 for r in remarks if r[3]) - sum(1 for s in said if s[3])
            first = len({r[1] for r in remarks}) - len(seen)
            print(json.dumps({"list": listed, "seed": seed, "of": len(remarks), "said": len(said), "bag": bag, "twice with nothing new": twice,
                              "changes not told": lost, "things never spoken of": first}))
            if not args.perfect:
                for s in said:
                    print("   ", json.dumps(s, ensure_ascii=False))


if __name__ == "__main__":
    main()
