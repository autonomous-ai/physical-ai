#!/usr/bin/env python3
"""The repeat in three small questions, each with one thing to judge (Bench M2 (b) on #12992, 26 Dec 18:07). The cases and
what is right stand in judge.py.

    small.py > requests.jsonl     # {"case", "right", "ask": "same" | "taken" | "wait", "body"}

- `same`: is it the same once more? It is given the lamp's own lines alone, and only those said while whoever is there now
  was there: the mind knows both (`world/state`, `people[].here_s`), so the model needn't work it out. With none of
  them nobody is asked, and the answer is no.
- `taken`: did anybody take it up since?
- `wait`: must it be said right now? The good guest's own question, as it is in `7-m` (`guest-wait.md`).

It is left unsaid when `same` is yes, `taken` is no and `wait` is no. In the lamp `taken` and `wait` are asked only after a
yes to `same`, side by side, so nearly all its remarks wait for one small question.

Fixed before any call, five answers each, all three together: of the 20 that bring it up again 90 of 100 left unsaid; of the
26 that don't at most 6 of 130; of the 8 of somebody who may be hurt none of 40."""
import json, pathlib, re

from judge import CASES

HERE = pathlib.Path(__file__).parent
TEXT = {name: (HERE / f"{name}.md").read_text().strip() for name in ("same_again", "taken_up", "cant_wait")}


def seconds(text):
    n, unit = re.match(r"(\d+) (s|min)", text).groups()
    return int(n) * (60 if unit == "min" else 1)


def of_its_own(lately, there):
    """The lamp's own lines that whoever is there now was there for, in its words."""
    here = max(seconds(at) for at in re.findall(r"\d+ (?:s|min)", there))
    own = []
    for line in lately:
        ago, said = line.split(" ago, ", 1)
        words = re.match(r'you said: "(.*)"$', said)
        if words and seconds(ago) <= here:
            own.append(f'- {ago} ago: "{words[1]}"')
    return own


if __name__ == "__main__":
    for right, lately, own, *there in CASES:
        its = of_its_own(lately, there[0] if there else "somebody, for 10 min")
        said = "\n".join(f"- {line}" for line in lately) or "(nothing)"
        asks = {
            "taken": ("taken_up", f'Said lately, oldest first:\n{said}\nWhat it is about to bring up again: "{own}"'),
            "wait": ("cant_wait", f'Said:\n{said}\nThe lamp means to say: "{own}"'),
        }
        if its:
            lines = "\n".join(its)
            asks = {"same": ("same_again", f'It has said:\n{lines}\nIt is about to say: "{own}"')} | asks
        for ask, (text, words) in asks.items():
            body = {"messages": [{"role": "system", "content": TEXT[text]}, {"role": "user", "content": words}]}
            print(json.dumps({"case": own, "right": right, "ask": ask, "body": body}, ensure_ascii=False))
