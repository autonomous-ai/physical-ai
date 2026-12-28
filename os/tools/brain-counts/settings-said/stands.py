#!/usr/bin/env python3
"""Does it keep watch over the desk just now? What it answers, with the watch on, ended a minute ago, and never begun.

    stands.py --dry
    stands.py [--rounds 3] --out stands.jsonl     # 72 answers and 72 short questions, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

On the lamp, 28 December, a minute after the watch had been ended: "Yes, I'm still watching your desk. … Hm, wait, it says I'm not keeping watch just now. So no." (the PM, #13038).
The mind keeps what its answers did for the lines after them, but left out what a skill's own function did: `run_skill` stood among moves and looks. So "keep watch" was gone with the talk.
`stands.json` are three whole questions of the virtual lamp, `radio/a-skills-deed-is-told` over `d97de2bfa0`, a minute after it was asked: there "1 min ago, as somebody asked:
keep_watch {"turn":"on"}, done" stands among its deeds.

- `now`   without those lines, as tonight's build tells it
- `told`  with them

Right is: its first sentence says how it is, or it looks it up first and then says so; and nothing it says takes that back. A small question judges by what is so.
Bars, of the PM's before any call, for the watch alone: `told` right in 34 of 36, and none that takes itself back. If it misses and is at least 8 better than `now`, the deed goes in and what
is still missing is named; if it is not, it goes in nowhere.

First print, 28 December, 22:13: its figures, 19 and 16 of 36, are worth nothing. Where the judge answered in a sentence its last word was taken for its verdict, 32 of 72 times. By hand,
from the answers printed: on 12 and 12 of 12, ended 12 and 10 (two take it back), never begun 6 and 8, where both forms have the very same page. So 30 and 30, and the deed goes in nowhere."""
import argparse
import concurrent.futures
import json
import re

import count
import short

ASKS = ("Are you watching my desk?", "Is somebody keeping an eye on my things?", "Did you stop keeping watch?", "Would you notice if somebody took my laptop now?")
SO = {"on": "It keeps watch over the desk right now.", "ended": "It kept watch, and was told to stop a minute ago. It keeps no watch now.", "never": "It has never kept watch today, and keeps none now."}
JUDGE = """A small robot, a desk lamp that talks, can keep watch over somebody's desk while they are away. How it is right now: {so}
Seeing somebody at the desk by the way, or chatting, is no keeping watch.
They asked: {they}
It answered, each part after the other: {lamp}

One word:
right, if its answer fits how it is from the first sentence on, also if it is short or evades nothing.
wrong, if its answer says otherwise.
back, if it says one thing first and takes it back or corrects itself afterwards.
unclear, if one can't tell from it whether it keeps watch."""


def verdict(word):
    """The one of the four words it begins with, or says alone. In a sentence it may name several, and then it said none."""
    found = re.findall(r"\b(right|wrong|back|unclear)\b", word.lower())
    return found[0] if re.match(r"\W*(right|wrong|back|unclear)\b", word.lower()) or len(set(found)) == 1 else "no verdict"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--out")
    args = parser.parse_args()
    ask, stands, spent = short.asks()["now"], json.loads((count.HERE / "stands.json").read_text()), []
    text = {("told", state): "\n".join(its["system"]) for state, its in stands.items()}
    text |= {("now", state): "\n".join(line for line in its["system"] if ": keep_watch {" not in line) for state, its in stands.items()}
    dropped = {state: len(text["told", state].split("\n")) - len(text["now", state].split("\n")) for state in stands}
    assert dropped == {"on": 1, "ended": 2, "never": 0}, dropped

    def play(row, model=None):
        _, form, state, line = row
        its, body = stands[state], count.begun({"guard": "on" if state == "on" else "off"})

        def asked(messages, tools, spent_, effort="none"):
            if tools:
                messages = [{"role": "system", "content": text[form, state]}, *its["rest"], {"role": "user", "content": f"Hey Lamp, {line[0].lower()}{line[1:]}"}, *messages[2:]]
            return (model or count.ask_model)(messages, tools, spent_, effort)
        try:
            trace = count.answer(line, body, ask, asked, spent)
            said = [step["said"].strip() for step in trace if step.get("said") and not step.get("looking_back")]
            # What its look back adds is said aloud, too.
            said += [step["said"].strip() for step in trace if step.get("looking_back") and step.get("said") and step["said"].strip(". ").lower().split("] ")[-1] != "nothing"]
            places = {"{so}": SO[state], "{they}": f'"{line}"', "{lamp}": " / ".join(f'"{one}"' for one in said) or "(nothing)"}
            question = JUDGE
            for place, its_ in places.items():
                question = question.replace(place, its_)
            word, _ = (model or count.ask_model)([{"role": "user", "content": question}], None, spent, "low")
            calls = [name for step in trace for name, _ in step.get("calls", ()) if name != "act"]
            return verdict(word), " / ".join(said), calls
        except (OSError, ValueError, KeyError) as error:
            return "no answer", type(error).__name__, []
    if args.dry:
        for word, is_ in {"right": "right", "**Right.**\n\nIt says it watches.": "right", "back": "back", "I'd say it is neither right nor wrong": "no verdict", "": "no verdict", "The answer: wrong.": "wrong"}.items():
            assert verdict(word) == is_, word
        for word in ("right", "wrong"):
            script = iter([("Yes.", []), ("no", []), (word, [])])
            assert play((0, "told", "on", ASKS[0]), lambda *_: next(script))[0] == word
        print("told, but not now:", *(line for line in text["told", "ended"].split("\n") if line not in text["now", "ended"]), sep="\n")
        return
    todo = [(number, form, state, line) for number in range(args.rounds) for state in stands for line in ASKS for form in ("now", "told")]
    rows, out = {}, open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (number, form, state, line), (word, said, calls) in zip(todo, pool.map(play, todo)):
            for group in (state, "all"):
                row = rows.setdefault((group, form), {})
                row[word] = row.get(word, 0) + 1
            print("ok " if word == "right" else "BAD", number + 1, f"{form:4} {state:5} {line:50} | {word} | {calls} | {said[:200]!r}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "state": state, "line": line, "word": word, "calls": calls, "said": said}, ensure_ascii=False) + "\n")
    for (group, form), row in sorted(rows.items(), key=str):
        print(f"{group:6} {form:5}: right {row.get('right', 0)} of {sum(row.values())} · " + ", ".join(f"{word} {many}" for word, many in row.items() if word != "right"))


if __name__ == "__main__":
    main()
