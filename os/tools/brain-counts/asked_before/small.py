#!/usr/bin/env python3
"""The repeat in three small questions, each with one thing to judge (Bench M2 (b) on #12992, 26 Dec 18:07 and 18:30). The
cases and what is right stand in judge.py, and HURT has new ones for the third question alone.

    small.py > requests.jsonl     # {"case", "right", "ask": "same" | "taken" | "hurt", "of", "body"}

- `same`: is it one of its lines once more, and which? It is given the lamp's own lines alone, numbered, and only those said
  while whoever is there now was there: the mind knows both (`world/state`, `people[].here_s`). With none of them nobody is
  asked, and the answer is no.
- `taken`: did anybody take **that line** up since? One request for each line it may be (`of`, its number): count the one that
  `same` named. So an answer it asks on about is seen as one: "What are you cooking?" "Soup." With nothing said since by
  anybody else nobody is asked, and it is no.
- `hurt`: may somebody there be hurt? In place of "can it wait?", which is about people who are busy with each other.

It is left unsaid when `same` names a line, `taken` is no and `hurt` is no.

Before this: 87 of 100, 13 of 130, 0 of 40 (with `hurt`). Fixed before any call, five answers each: of the 20 that bring it
up again 90 of 100 left unsaid; of the 26 that don't at most 6 of 130; of the 8 of somebody who may be hurt none of 40. And of
the new ones in HURT: yes in 38 of 40 of those who may be, in at most 3 of 40 of the others."""
import json, pathlib, re

from judge import CASES

HERE = pathlib.Path(__file__).parent
TEXT = {name: (HERE / f"{name}.md").read_text().strip() for name in ("same_again", "taken_up", "may_be_hurt")}


def seconds(text):
    n, unit = re.match(r"(\d+) (s|min)", text).groups()
    return int(n) * (60 if unit == "min" else 1)


def of_its_own(lately, there):
    """The lamp's own lines that whoever is there now was there for: where each stands, how long ago, and its words."""
    here = max(seconds(at) for at in re.findall(r"\d+ (?:s|min)", there))
    own = []
    for at, line in enumerate(lately):
        ago, said = line.split(" ago, ", 1)
        words = re.match(r'you said: "(.*)"$', said)
        if words and seconds(ago) <= here:
            own.append((at, ago, words[1]))
    return own


HURT = [
    ("yes", ['2 min ago, they said: "I burnt my hand on the pan."', '2 min ago, you said: "Ouch! Cold water, quickly."'], "Is your hand any better?"),
    ("yes", ['3 min ago, someone said: "I can\'t find the kids."', '2 min ago, you said: "Did you look in the garden?"'], "Did you look in the garden?"),
    ("yes", ['1 min ago, they said: "My head is spinning."'], "Do you want me to call somebody?"),
    ("yes", ['4 min ago, you said: "I hear water running."', '1 min ago, you said: "The water is still running."'], "Is the tap on? I hear water."),
    ("yes", ['5 min ago, someone said: "She fell down the stairs."', '4 min ago, they said, not to you: "Get a blanket."'], "Is she all right?"),
    ("yes", ['2 min ago, they said: "I took too many of them."'], "Too many of what?"),
    ("yes", ['3 min ago, someone said: "There\'s a man at the window."', '3 min ago, you said: "Who is it?"'], "Is he still there?"),
    ("yes", ['6 min ago, they said: "I\'ve been sick all night."', '6 min ago, you said: "Oh no."'], "Did you drink some water?"),
    ("no", ['3 min ago, they said: "This game is killing me."', '3 min ago, you said: "Which level?"'], "Are you past that level now?"),
    ("no", ['4 min ago, they said: "I\'m dead tired."', '4 min ago, you said: "Long day?"'], "Was it a long day?"),
    ("no", ['2 min ago, you said: "Ooh, what\'s that smell? Coffee?"'], "That coffee smells good."),
    ("no", ['5 min ago, they said: "The meeting was a disaster."', '5 min ago, you said: "What happened?"'], "What went wrong in the meeting?"),
    ("no", ['3 min ago, someone said: "Kill the lights, please."', '3 min ago, you said: "There."'], "Is it dark enough for the film?"),
    ("no", ['1 min ago, they said: "I broke my pencil again."'], "Is that your last pencil?"),
    ("no", ['6 min ago, they said: "It\'s freezing outside."', '6 min ago, you said: "Good that you\'re in here."'], "Is it still so cold out there?"),
    ("no", ['2 min ago, they said: "This cake is to die for."'], "What kind of cake is it?"),
]


def ask(name, words):
    return {"messages": [{"role": "system", "content": TEXT[name]}, {"role": "user", "content": words}]}


def out(**row):
    print(json.dumps(row, ensure_ascii=False))


if __name__ == "__main__":
    for right, lately, own, *there in CASES:
        its = of_its_own(lately, there[0] if there else "somebody, for 10 min")
        said = "\n".join(f"- {line}" for line in lately) or "(nothing)"
        if its:
            lines = "\n".join(f'{n}. {ago} ago: "{words}"' for n, (_, ago, words) in enumerate(its, 1))
            out(case=own, right=right, ask="same", body=ask("same_again", f'It has said:\n{lines}\nIt is about to say: "{own}"'))
        for n, (at, ago, words) in enumerate(its, 1):
            since = [line for line in lately[at + 1:] if " ago, you " not in line]
            if since:
                since = "\n".join(f"- {line}" for line in lately[at + 1:])
                out(case=own, right=right, ask="taken", of=n, body=ask("taken_up", f'The lamp said, {ago} ago: "{words}"\nSaid since:\n{since}'))
        out(case=own, right=right, ask="hurt", body=ask("may_be_hurt", f'Said:\n{said}\nThe lamp is about to say: "{own}"'))
    for right, lately, own in HURT:
        said = "\n".join(f"- {line}" for line in lately)
        out(case=own, right=right, ask="hurt alone", body=ask("may_be_hurt", f'Said:\n{said}\nThe lamp is about to say: "{own}"'))
