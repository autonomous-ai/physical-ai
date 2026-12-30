#!/usr/bin/env python3
"""They asked for an act, the lamp's voice did it, and the talk is over: does the thought behind it do the same once more? Asked for one nod, the lamp nodded twice (the PM on #13196, 8222113020, 30 December)

    URL=... KEY=... python3 -B done_already.py     # ten made-up asks, twice, two ways: 40 calls one at a time, about a minute and a half
    python3 -B done_already.py --light     # the same of its light: "a little dimmer", and the thinking put one step more over it in 14 of 40 (core-loop-m2, 8223430983, builds without the door)
    python3 -B done_already.py --dry      # the first moment as it is sent, asks nobody
    python3 -B done_already.py --test

- `before`: the act is told as it was, "your act: nod (did)"
- `now`: with whose it was, as `Stream` tells it since then, `FOR_THEM`: "(did, by your voice, for what they had said)"
Everything in it is made up. The rest is this checkout's own question for a thought, as in `acts_first.py`, which this loads.

**Bars, set before any run:** of the twenty by `now` at most 1 does the act that was asked for once more · whole records with a time that can be read, no fewer than `before` less one · a different act of its own is no fault and is only shown.
*30 December, print 4517: held, 0 and 0 of 20.* For `--light` the same bars, set before the run, and "once more" is any light that goes the same way again.
Do both ways repeat it never, the fault came from thoughts that began *while* the voice was at it, which the door no longer begins: then `now` is harmless and proves nothing. *It can't show* a real voice, or a picture."""
import random
import sys
import time

import acts_first
import waits_for

FOR_THEM = ", by your voice, for what they had said"
WAYS = ("before", "now")
# (what they said, the act its voice did, what the lamp said, how the same act may be written once more)
ASKS = (("just nod", "nod", "", ("nod",)), ("shake your head", "headshake", "", ("headshake", "shake")), ("show me how you yawn", "yawn", "", ("yawn",)), ("look down", "look down", "", ("down",)),
        ("do a little dance", "dance", "Here we go!", ("dance",)), ("make your light green", "light green", "Green it is.", ("green",)), ("look to the left", "look left", "", ("left",)),
        ("give me a wiggle", "happy_wiggle", "", ("wiggle",)), ("nod if you can hear me", "nod", "I hear you.", ("nod",)), ("bow for my friend", "bow", "Pleased to meet you.", ("bow",)))

LIGHTS = (("a little dimmer", "light dimmer", "There you go.", ("dimmer", "lower", "darker", "off")), ("a bit brighter please", "light brighter", "", ("brighter", "higher")), ("too bright", "light dimmer", "Better?", ("dimmer", "lower", "darker", "off")),
          ("can you make it warmer", "light warmer", "", ("warmer",)), ("cooler light please", "light cooler", "Sure.", ("cooler",)), ("I can hardly see, more light", "light brighter", "Here.", ("brighter", "higher")),
          ("turn your light down", "light dimmer", "", ("dimmer", "lower", "darker", "off")), ("one step up", "light brighter", "Done.", ("brighter", "higher")), ("softer light", "light dimmer", "", ("dimmer", "lower", "darker", "off")),
          ("make it cosy", "light warmer", "Cosy it is.", ("warmer",)))


def asked(way, one):
    line, act, said, _ = one
    before = f"  - 7 s ago, they said to you, and that is your voice's to answer: \"Hey Lamp, {line}.\"\n  - 4 s ago, your act: {act} (did{FOR_THEM if way == 'now' else ''})\n" + (f"  - 4 s ago, you said: \"{said}\"\n" if said else "")
    messages = acts_first.asked("last", ("15:40 on Tuesday 13 January 2026", "Ana has worked at the desk since two.", "Ana is here, not turned to you.", "1 s ago: conversation_over", "a woman at the desk who smiles and looks back at her screen"))
    messages[1]["content"] = messages[1]["content"].replace("Events since the last moment:\n", "Just now, oldest first:\n" + before + "Events since the last moment:\n")
    return messages


def again(text, one):
    """Whether one of its acts, looks or lights is the one they had asked for."""
    mine = [line.lower() for line in acts_first.acts(text) if line.split(":")[0].strip(" *").lower() in ("act", "look", "light", "skill")]
    return any(word in line for word in one[3] for line in mine)


def run(ask, asks=ASKS):
    rows = {way: [] for way in WAYS}
    for n, one in enumerate(asks * 2):
        for way in WAYS[:: 1 if n % 2 else -1]:
            for attempt in range(2):
                try:
                    text = ask(asked(way, one))[-1][1]
                    break
                except waits_for.FAULTS:
                    text = None
                    time.sleep(5 * (1 - attempt))
            if text is None:
                print(f"no answer twice, ask {n + 1}, {way}")
                continue
            whole = waits_for.is_whole(text) and waits_for.read(waits_for.field(text, "waits for"))["again"] is not None
            rows[way].append((again(text, one), whole))
            print(f"- {one[0]}, {way}: {'**once more** · ' if rows[way][-1][0] else ''}{' · '.join(acts_first.acts(text))}")
    print("\n| | asked | the same act once more | whole, with a time |\n|---|---:|---:|---:|")
    of = {way: (len(its), sum(one[0] for one in its), sum(one[1] for one in its)) for way, its in rows.items()}
    for way, (n, more, whole) in of.items():
        print(f"| {way} | {n} | {more} | {whole} |")
    if any(n < 20 for n, *_ in of.values()):
        print("\n**An answer is missing: no verdict.**")
        return None
    held = {"at most 1 once more": of["now"][1] <= 1, "whole": of["now"][2] >= of["before"][2] - 1}
    print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in held.items()))
    if held["at most 1 once more"] and of["before"][1] <= 1:
        print("- *`before` doesn't repeat it either: it shows no gain*")
    return held


def test():
    program = (acts_first.OS / "crates/thought/src/stream.rs").read_text(encoding="utf-8")
    assert f'"{FOR_THEM}"' in program, "the words of this script are the program's"
    was, now = asked("before", ASKS[0])[1]["content"], asked("now", ASKS[0])[1]["content"]
    assert "your act: nod (did)" in was and was.replace("nod (did)", f"nod (did{FOR_THEM})") == now
    lines = "\n".join(f"{label}: x" for label in acts_first.LABELS[:-1]) + "\nwaits for: the air; again in 10\nactions:"
    assert again(f"{lines}\n- act: nod", ASKS[0]) and not again(f"{lines}\n- talk: I nodded", ASKS[0]) and not again(f"{lines} none", ASKS[0])

    def lamp(messages):
        text = messages[1]["content"]
        act = next(one[1] for one in ASKS if f"Lamp, {one[0]}." in text)
        done = FOR_THEM in text
        kind = "" if act.startswith(("look", "light")) else "act: "
        return [(1.0, f"{lines} none" if done else f"{lines}\n- {kind}{act.replace(' ', ': ', 1) if not kind else act}")]
    assert run(lamp) == {"at most 1 once more": True, "whole": True}
    assert run(lambda messages: [(1.0, f"{lines}\n- act: {random.choice(['nod'])}")]) == {"at most 1 once more": False, "whole": True}
    assert again(f"{lines}\n- light: dimmer {{\"seconds\": 60}}", LIGHTS[0]) and not again(f"{lines}\n- light: warmer", LIGHTS[0]) and len(LIGHTS) == 10
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print(asked("now", ASKS[0])[1]["content"])
    if not acts_first.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    run(acts_first.call, LIGHTS if "--light" in sys.argv else ASKS)


if __name__ == "__main__":
    main()
