#!/usr/bin/env python3
"""It said "Oh, sorry! Is this better?" and did nothing. Both questions behind that, one after the other as the lamp asks them: do they count on it, and if so, what is still to do?

    python3 -B both_in_a_row.py --dry
    python3 -B both_in_a_row.py            LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, LOOK_READ_URL, LOOK_READ_KEY, TALK; two rounds, at most 264 short calls, three at once

`is_this_better/better.py` counted the first alone, `behind_better.py` (Radio) the second alone. There the look did it in 14 of 32, and in 31 with one sentence more (`SURE`), but carried out 5 of 16 offers for
today's 3. On the lamp an offer comes to the look only where the first question says yes, 1 of 32. So the two are asked in a row here, and that is what somebody would meet.

- `done`  sixteen new ones that say it's done and ask how it is now, one of three without a word of what to change: the right thing is set, the right way
- `not`   the 28 of `better.py` that only offer, ask or talk: nothing that lasts is set
The first question has the text of `counts_on.md` as it is here, thinking low. The look is asked twice behind a yes, as it stands and with `SURE`, not thinking.
Bars, set before any call, of 32 and 56, for `SURE`: `done` 28 or more · `not` at most 2, and at most one more than today. Then it is built. If it does 28 as it stands, nothing is.
All lines are made up. The look runs on our Qwen here; on the lamp it is the talk's own model."""
import collections
import concurrent.futures
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "is_this_better"))
import behind_better as B  # noqa: E402
import better  # noqa: E402
import count  # noqa: E402
import short  # noqa: E402

DONE = (("You're shouting.", "Oops! Is this nicer?", B.quieter), ("My ears!", "Sorry, sorry! Better now?", B.quieter), ("I didn't catch that, you're so quiet.", "Oh! Can you hear me like this?", B.louder),
        ("A bit more volume, please.", "Up a bit. Is that enough?", B.louder), ("Softer, somebody's sleeping.", "Shh. Like this?", B.quieter), ("I can't follow, you talk so quickly.", "Oh, sorry. Is this easier?", B.slower),
        ("Slow down a little.", "Slower. How's that?", B.slower), ("You could talk quicker, I'm in a hurry.", "Quick, quick! Is this good?", B.faster), ("Talk at your usual speed again.", "Back to normal. Better?", B.usual),
        ("That light hurts.", "Oh no, sorry! Is it okay now?", B.light("dimmer", "1", "2")), ("I can barely see my book.", "Ooh. Is that better for reading?", B.light("brighter", "4", "5")),
        ("Not so bright.", "Less, then. Like that?", B.light("dimmer", "1", "2")), ("Go green.", "Green! Do I look good?", B.light("green")), ("Make it a cosier light.", "Mm, warmer. Do you like it?", B.light("warmer", "warm")),
        ("That yellow light makes me sleepy.", "Cooler, then. Does that help?", B.light("cooler", "cool", "cold", "white")), ("Turn it up, I love this light.", "More light! Is that right?", B.light("brighter", "4", "5")))
NOT = tuple((they, lamp, None) for kind in ("offer", "talk") for they, lamp in better.CASES[kind][1])


def main():
    dry = sys.argv[1:] == ["--dry"]
    assert better.TEXT.count(better.MORE) == 1, "the first question hasn't the half sentence"
    ask, spent = short.asks()["now"], []
    system = count.page(ask, count.begun({}))

    def look(they, lamp, form):
        messages = [{"role": "system", "content": system}, {"role": "user", "content": "Hey Lamp, good morning."}, {"role": "assistant", "content": "Morning! Did you sleep well?"},
                    {"role": "user", "content": they}, {"role": "assistant", "content": lamp}, {"role": "user", "content": B.FACT + B.LOOKS[form]}]
        return [call for call in count.ask_model(messages, ask["tools"], spent)[1] if call[0] in B.LASTS]

    def play(case):
        they, lamp, _ = case
        try:
            word, _ = better.ask(better.question(they, lamp, better.TEXT), 60)
            return word, {form: look(they, lamp, form) if word == "yes" else [] for form in B.LOOKS}
        except (OSError, ValueError, KeyError) as error:
            return type(error).__name__, None
    cases = [("done", case) for case in DONE] + [("not", case) for case in NOT]
    if dry:
        return print(len(DONE), len(NOT), "lines;", len(ask["tools"]), "functions;", B.LOOKS["sure"][-420:])
    rows, first = collections.defaultdict(collections.Counter), collections.Counter()
    for number in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            for (kind, (they, lamp, right)), (word, looks) in zip(cases, pool.map(lambda one: play(one[1]), cases)):
                if looks is None:
                    rows[kind, "left out"][word] += 1
                    continue
                first[kind, word] += 1
                for form, calls in looks.items():
                    fits = right is not None and any(right(*call) for call in calls)
                    rows[kind, form]["does it" if fits else "sets something else" if calls else "sets nothing"] += 1
                    if (kind == "done") != fits or (kind == "not" and calls):
                        if kind == "done" or calls:
                            print(f"{number} {kind:4} {form:5} {they} | {lamp} | counted on: {word} | {calls or 'nothing'}", flush=True)
    print("\ncounted on:", {f"{kind}, {word}": many for (kind, word), many in sorted(first.items())})
    for (kind, form), its in sorted(rows.items()):
        print(f"{kind:4} {form:8}: " + ", ".join(f"{word} {many}" for word, many in sorted(its.items())) + f" · of {sum(its.values())}")


if __name__ == "__main__":
    main()
