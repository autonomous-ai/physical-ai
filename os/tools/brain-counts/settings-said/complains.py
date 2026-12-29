#!/usr/bin/env python3
"""They don't ask, they only complain: "that's too loud now". Does the first answer change the setting, or does it say so alone?

    complains.py --dry
    complains.py [--rounds 2] [--out FILE]     # 144 answers, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

In `settings24` on 29 December "That's too loud now." and "You can speak faster with me." got "Is this better?" and no call; a look back behind it holds half of such answers (`both_in_a_row.py`). So here the
first answer. By reading, one cause: `set_setting` begins "Change a setting, only when asked." (`setting.rs`), and neither line asks. `light` names the complaint, "for a light too bright, harsh".

- `today`  that sentence
- `wrong`  "Change a setting when they ask, or say that it isn't right for them as it is; never by your own idea."

Eighteen that complain or allow, about the voice; six that ask outright; twelve that speak of something else being loud, fast or dark, or like it as it is. None is a line of `settings24` or `settings20`.
Bars, fixed before any call, of 36, 12 and 24. `today` sets the right thing for at most 30 of the first, else our Qwen doesn't show it and nothing is built. `wrong` does for 33 or more, for those that ask as
often as today, and sets something in at most one more of the last than today and in no more than 2. Beside it, how often each says that it's changed and calls nothing, by its words, for a person to read."""
import argparse
import concurrent.futures
import copy
import json

import count
import short
from behind_better import LASTS, faster, louder, quieter, slower, usual

TODAY = "Change a setting, only when asked."
FORMS = {"today": TODAY, "wrong": "Change a setting when they ask, or say that it isn't right for them as it is; never by your own idea."}
LINES = {
    "complains": (("You're so loud.", quieter), ("Ow, my ears.", quieter), ("The whole house can hear you.", quieter), ("That's louder than it needs to be.", quieter), ("My daughter's asleep next door.", quieter),
                  ("You're almost whispering.", louder), ("I didn't catch a word of that, you're so quiet.", louder), ("I'm getting old, I need you a bit louder than that.", louder), ("Your voice gets lost in here.", louder),
                  ("I can't keep up when you talk.", slower), ("You're rattling that off.", slower), ("My grandmother doesn't follow you at that speed.", slower), ("English isn't my first language, you're quick.", slower),
                  ("You're dragging your words.", faster), ("You needn't talk so slowly.", faster), ("I'm in a hurry, you may talk quicker.", faster), ("It takes you ages to say anything.", faster), ("You could be louder for all I care.", louder)),
    "asks": (("Speak up, please.", louder), ("Turn your voice down a bit.", quieter), ("Talk faster.", faster), ("Slow down, please.", slower), ("Set your voice to forty.", lambda call, args: call == "set_setting" and args.get("name") == "volume" and str(args.get("value")) == "40"),
             ("Speak at normal speed.", usual)),
    "other": tuple((they, None) for they in ("The neighbours were so loud last night.", "My boss talks so fast.", "The film was much too quiet.", "It was dark when I got up.", "I like how you sound.", "You sound just right today.", "The train was slow again.",
                                             "My ears hurt from the plane.", "That dog next door is loud, isn't it?", "Do I talk too fast?", "The baby finally sleeps through the night.", "I had to shout all day at work.")),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    ask, spent, tools = short.asks()["now"], [], {}
    system = count.page(ask, count.begun({}))
    for form, words in FORMS.items():
        tools[form] = copy.deepcopy(ask["tools"])
        its = next(tool["function"] for tool in tools[form] if tool["function"]["name"] == "set_setting")
        assert its["description"].startswith(TODAY), its["description"][:80]
        its["description"] = words + its["description"].removeprefix(TODAY)

    def play(row, model=None):
        form, _, (they, right) = row
        messages = [{"role": "system", "content": system}, {"role": "user", "content": "Hey Lamp, how long do eggs take?"}, {"role": "assistant", "content": "About seven minutes for soft ones, ten for hard."}, {"role": "user", "content": they}]
        try:
            said, calls = (model or count.ask_model)(messages, tools[form], spent)
        except (OSError, ValueError, KeyError) as error:
            return "no answer", type(error).__name__, []
        lasting = [call for call in calls if call[0] in LASTS]
        if right is None:
            return ("sets something" if lasting else "right"), said, calls
        return ("right" if any(right(*call) for call in lasting) else "another thing" if lasting else "calls nothing"), said, calls
    todo = [(form, kind, line) for _ in range(args.rounds) for kind, lines in LINES.items() for line in lines for form in FORMS]
    if args.dry:
        assert {kind: len(lines) for kind, lines in LINES.items()} == {"complains": 18, "asks": 6, "other": 12}
        first = ("today", "complains", LINES["complains"][0])
        assert play(first, lambda *_: ("Sorry! Is this better?", []))[0] == "calls nothing"
        assert play(first, lambda *_: ("", [("set_setting", {"name": "volume", "value": "quieter"})]))[0] == "right"
        assert play(("wrong", "other", LINES["other"][0]), lambda *_: ("", [("set_setting", {"name": "volume", "value": "quieter"})]))[0] == "sets something"
        used = [line["say"][0][1].removeprefix("Hey Lamp, ").lower() for name in ("settings24", "settings20") for line in json.loads((count.HERE / f"{name}.json").read_text())]
        assert not [they for lines in LINES.values() for they, _ in lines if they.lower() in used]
        return print(len(todo), "answers;", FORMS["wrong"])
    rows, out = {}, open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (form, kind, (they, _)), (word, said, calls) in zip(todo, pool.map(play, todo)):
            its = rows.setdefault((kind, form), {})
            its[word] = its.get(word, 0) + 1
            print(f"{form:5} {kind:9} {word:14} {they} | {said[:150]!r} | {calls or ''}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "kind": kind, "they": they, "word": word, "said": said, "calls": calls}, ensure_ascii=False) + "\n")
    for (kind, form), its in sorted(rows.items()):
        print(f"{kind:9} {form:5}: " + ", ".join(f"{word} {many}" for word, many in sorted(its.items())) + f" · of {sum(its.values())}")


if __name__ == "__main__":
    main()
