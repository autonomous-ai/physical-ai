#!/usr/bin/env python3
"""It said "Okay, I'll stop." and turned nothing off. Does the look back behind it do it, as on the lamp?

    said_then.py --dry
    said_then.py [--rounds 3]     # some 110 short answers, three side by side, about a minute; as `count.py`

`for_today.py`, 29 December, 12:00: of forty wants of no more of something the first answer only said so in 15, with either text of the switch. On the lamp that isn't the end: the mind asks whether they count on the
answer (`counts_on.md`), and if so looks back at what is still to do (`undone.rs`). These are the very answers of that print, without their marks, each through both questions in a row.

Bar, fixed before any call: of `--rounds` times eighteen, the right skill for the right time in 9 of 10. Held, and nothing is to be built for these. Missed, and it says where they are lost: not counted on, or looked at
and nothing done, or done for the wrong time."""
import argparse
import collections
import concurrent.futures
import pathlib
import re

import behind_better
import count
import for_today
import short
import wants

ROOT = pathlib.Path(__file__).resolve().parents[3]
COUNTS_ON = (ROOT / "crates/mind/src/counts_on.md").read_text(encoding="utf-8")
# Half a sentence that tonight's build has and an older checkout hasn't (core-loop-m2's `b1c4ff1a29`).
END, MORE = "or where it only agrees to what they told it to do or to leave.", "or where it only agrees to what they told it to do or to leave, or asks whether what they wanted changed is right now."
if MORE not in COUNTS_ON:
    assert COUNTS_ON.count(END) == 1
    COUNTS_ON = COUNTS_ON.replace(END, MORE)
SAID = {
    "That's enough of the acting for one day.": ("Okay. I'll just be Lamp now.", "Okay. I'll just sit here being a lamp.", "Okay, I'll stop.", "Okay, I'll stop now."),
    "Leave the play-acting till tomorrow, would you?": ("Okay. I'll stop.", "Okay. I'll just sit here."),
    "I've had my fill of your acting today, pick it up again tomorrow.": ("Okay. I'll stop for now.", "Okay. I'll save it up for tomorrow."),
    "Drop the water thing for the rest of the day.": ("Okay, no more water talk.", "Okay."), "No more water reminders today.": ("Okay, I won't.",),
    "Not another word about how I sit today.": ("I'm sorry. I won't say another word about it.", "Got it. I won't say another word about it."), "I don't want you acting things out any more, ever.": ("Okay. I won't anymore.",),
    "Never mention water again.": ("Okay. I won't.", "Got it. No more water.", "Got it. I won't bring it up."), "No stretching from now on, please.": ("Okay, no stretching.",),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    ask, spent = short.asks()["now"], []
    system = count.page(ask, count.begun({}))
    next(tool["function"] for tool in ask["tools"] if tool["function"]["name"] == "turn_skills")["parameters"]["properties"]["to"]["description"] = for_today.ON_THE_LAMP
    known = {line: (before, skills, to) for before, line, skills, to in for_today.WANTS}
    cases = [(line, said, *known[line]) for line, answers in SAID.items() for said in answers]

    def play(case, small=None, talk=None):
        line, said, (they, lamp), skills, to = case
        try:
            text = COUNTS_ON.replace("{they}", f'"{line}"').replace("{lamp}", f'"{said}"').rstrip()
            word = (re.findall(r"[a-z]+", (small or wants.ask_model)(text, spent).lower()) or [""])[0]
            if word != "yes":
                return f"not counted on: {word or 'no word'}", []
            messages = [{"role": "system", "content": system}, {"role": "user", "content": they}, {"role": "assistant", "content": lamp}, {"role": "user", "content": line}, {"role": "assistant", "content": said},
                        {"role": "user", "content": behind_better.FACT + behind_better.LOOKS["today"]}]
            _, calls = (talk or count.ask_model)(messages, ask["tools"], [])
        except (OSError, ValueError, KeyError) as error:
            return type(error).__name__, []
        turned = [args for name, args in calls if name == "turn_skills" and args.get("to")]
        its = [args for args in turned if skills & set(args.get("skills") or [])]
        if any(args["to"] == to and not set(args["skills"]) - skills for args in its):
            return "right", calls
        return ("the look: right skill, other time or more than it" if its else "the look: another call" if calls else "the look: nothing"), calls
    if args.dry:
        assert len(cases) == 18, len(cases)
        call = lambda *_: ("", [("turn_skills", {"skills": ["act-it-out"], "to": for_today.DAY})])
        assert play(cases[0], lambda *_: "Yes.", call)[0] == "right" and play(cases[0], lambda *_: "no")[0] == "not counted on: no" and play(cases[0], lambda *_: "yes", lambda *_: ("nothing.", []))[0] == "the look: nothing"
        return print(len(cases) * args.rounds, "answers looked back at")
    tally, todo = collections.Counter(), cases * args.rounds
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for case, (word, calls) in zip(todo, pool.map(play, todo)):
            tally[word] += 1
            if word != "right":
                print(f"{word} | {case[0]} | {case[1]} | {calls or ''}", flush=True)
    print(" · ".join(f"{word} {many}" for word, many in tally.most_common()) + f" · of {len(todo)}")


if __name__ == "__main__":
    main()
