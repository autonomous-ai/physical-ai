#!/usr/bin/env python3
"""It said "Oh, sorry! Is this better?" and did nothing. Now it looks back at that. Does it then do it, or does it wait for their answer?

    behind_better.py --dry
    behind_better.py [--rounds 2]     # 96 answers, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

`is_this_better` (core-loop-m2, 29 December) counts whether such an answer is looked back at. What the look itself then does wasn't counted: it is told, too, "What you have just asked them or offered
them, they haven't answered yet: wait for it" (`undone.rs`, LOOK), and "Is this better?" is something it has just asked them.

- `today`  the look back as it stands
- `sure`   one sentence more behind that one, `SURE`

Sixteen that say it's done and ask how it is now: the look calls the setting, and the right way. Eight that ask or offer first: it calls nothing that lasts.
Bars, fixed before any call, of 32 and 16: `today` does 28 of the first, and at most 1 of the second. Then nothing is missing and nothing is built. If it doesn't: `sure` does 28, and no more of the second
than `today` and one."""
import argparse
import concurrent.futures
import pathlib
import re

import count
import short

SURE = " Only \"Is this better?\" or \"Like this?\", behind words that say or show that you changed something, is no such question: they take it as changed, so change it now."
RUST = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/undone.rs").read_text(encoding="utf-8")


def const(name):
    """The words of `const NAME: &str` in undone.rs, as Rust joins them."""
    found = re.search(rf'const {name}: &str\s*=\s*"((?:[^"\\]|\\.)*)";', RUST, re.S)
    return re.sub(r"\\\n\s*", "", found[1]).replace('\\"', '"')


FACT = const("NOTHING") + const("STILL")
LOOKS = {"today": const("LOOK")}
WAIT = "wait for it."
LOOKS["sure"] = LOOKS["today"].replace(WAIT, WAIT + SURE)
sets = lambda name, *values: lambda call, args: call == "set_setting" and args.get("name") == name and any(re.fullmatch(value, str(args.get("value")).lower()) for value in values)
light = lambda *values: lambda call, args: call == "light" and str(args.get("to")) in values
louder, quieter = sets("volume", "louder", "[7-9][0-9]|100"), sets("volume", "quieter", "[1-5]?[0-9]")
slower, faster, usual = sets("speech_speed", "slow"), sets("speech_speed", "fast"), sets("speech_speed", "normal")
DONE = (("That's too loud now.", "Oh, sorry! Is this better?", quieter), ("Your voice is hurting my ears.", "Oops, sorry! Is this better?", quieter), ("I can hardly hear you.", "Is this loud enough now?", louder),
        ("Turn yourself up.", "Louder! Can you hear me well now?", louder), ("Be quieter, the baby's asleep.", "Shh, okay. Is this quiet enough?", quieter), ("Speak a bit quicker, would you?", "Okay, quicker it is. How's this?", faster),
        ("You can speak faster with me.", "Oh, okay! A bit quicker, then. Is this better?", faster), ("You're talking way too fast.", "Oh, okay, slower then. Better?", slower), ("Talk a little slower.", "Okay, slower. Is this better?", slower),
        ("It's too bright in here.", "Oh! Sorry. Better like this?", light("dimmer", "1", "2")), ("Dim it, please.", "Mm, dimmer. Is that okay?", light("dimmer", "1", "2")), ("Make the light red.", "There. Is that the red you wanted?", light("red")),
        ("The light's too cold.", "Warmer now. Nice, isn't it?", light("warmer", "warm")), ("I need more light here.", "There you go. Is that enough?", light("brighter", "4", "5")), ("Make your light blue.", "Blue! Like this?", light("blue")),
        ("Your light is too weak for reading.", "Oh, brighter then. Better?", light("brighter", "4", "5")))
FIRST = (("It's a bit dark in here.", "Shall I turn my light up?"), ("Your voice is odd today.", "Do you want me to talk slower?"), ("Turn it down.", "The light or my voice?"), ("Set a timer.", "For how long?"),
         ("My eyes are tired.", "I can go softer, if you like. Would that be better?"), ("Could you talk faster?", "I could! Do you want me to?"), ("Remind me about the dentist.", "What time?"), ("I had a headache all day.", "Oh no. Is it better now?"))
LASTS = {"set_setting", "light", "set_timer", "set_reminder", "remember", "from_now_on", "turn_skills", "start_agent_task"}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    args = parser.parse_args()
    ask, spent = short.asks()["now"], []
    system = count.page(ask, count.begun({}))

    def play(row, model=None):
        _, form, (they, lamp, right) = row
        messages = [{"role": "system", "content": system}, {"role": "user", "content": "Hey Lamp, good morning."}, {"role": "assistant", "content": "Morning! Did you sleep well?"},
                    {"role": "user", "content": they}, {"role": "assistant", "content": lamp}, {"role": "user", "content": FACT + LOOKS[form]}]
        try:
            _, calls = (model or count.ask_model)(messages, ask["tools"], spent)
        except (OSError, ValueError, KeyError) as error:
            return "no answer", [type(error).__name__]
        lasting = [call for call in calls if call[0] in LASTS]
        if right is None:
            return ("did" if lasting else "waits"), calls
        return ("does it" if any(right(*call) for call in lasting) else "another thing" if lasting else "waits"), calls
    if args.dry:
        assert FACT.startswith("What you have done with this so far: nothing.") and LOOKS["today"].count(WAIT) == 1 and LOOKS["today"].endswith("answer: nothing.") and LOOKS["sure"] != LOOKS["today"]
        assert play((0, "today", DONE[0]), lambda *_: ("", [("set_setting", {"name": "volume", "value": "quieter"})]))[0] == "does it"
        assert play((0, "today", DONE[0]), lambda *_: ("", [("light", {"to": "dimmer"})]))[0] == "another thing"
        assert play((0, "sure", DONE[0]), lambda *_: ("nothing.", []))[0] == "waits" == play((0, "sure", (*FIRST[0], None)), lambda *_: ("nothing.", []))[0]
        print(FACT + LOOKS["sure"])
        return
    cases = [("done", case) for case in DONE] + [("first", (*case, None)) for case in FIRST]
    todo = [(kind, number, form, case) for number in range(args.rounds) for kind, case in cases for form in LOOKS]
    rows = {}
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for (kind, number, form, (they, lamp, _)), (word, calls) in zip(todo, pool.map(lambda one: play(one[1:]), todo)):
            its = rows.setdefault((kind, form), {})
            its[word] = its.get(word, 0) + 1
            print(number + 1, f"{form:5} {kind:5} {word:13} {they} | {lamp} | {calls or ''}", flush=True)
    for (kind, form), its in sorted(rows.items()):
        print(f"{kind:5} {form:5}: " + ", ".join(f"{word} {many}" for word, many in sorted(its.items())) + f" · of {sum(its.values())}")


if __name__ == "__main__":
    main()
