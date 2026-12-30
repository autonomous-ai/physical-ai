#!/usr/bin/env python3
"""A greeting and nothing else, "Hey." or "Hello?": what does the judge make of it, now that no rule calls the lamp there (`hear-m2/a-greeting-alone`)? The judge's own question, as `written_right.py` beside this asks it.

    URL=… KEY=… MODEL=… python3 -B greeting_alone.py     60 calls, two at a time (LAMP_SENSOR_RELAY_KEY alone will do); numbers and the made lines
    python3 -B greeting_alone.py --test                  no model

Ten moments, each with "Hey." and "Hello?"; each asked three ways: told nothing of the sound, as the mind does from 90 on where "lamp" isn't in the words; told 84, as it does below 90; told 96, which it does nowhere today.
The words can't say whether "Hey." was a "Hey Lamp" cut short, so there is no right answer and **no bar: it is a fact to know** (Builder 4, #13196 8209791072). A no to every "Hey." told of nothing: a call of which only that is read is lost."""
import concurrent.futures, os, pathlib, sys  # noqa: E401

from written_right import OS, SOUND, ask

ONE, TWO = "In view: one person.\n", "In view: two people.\n"
MOMENTS = [(ONE, "- nothing\n"), (TWO, "- nothing\n"),
           (ONE, '- 40 s ago, voice A said: "Where did I put my glasses?"\n'), (ONE, '- 25 s ago, voice A said: "That\'s enough for today."\n'),
           (ONE, '- 12 s ago, voice A said: "I\'ll call them in a minute."\n'), (ONE, '- 6 s ago, voice A said: "Come on, pick up."\n'),
           (TWO, '- 14 s ago, voice A said: "Did you get everything done at home?"\n- 9 s ago, voice B said: "Nearly, I still have to tidy up."\n'),
           (TWO, '- 8 s ago, voice B said: "See you tomorrow then."\n- 5 s ago, voice A said: "Bye, take care."\n'),
           (TWO, '- 30 s ago, voice B said: "The train was late again."\n'), (TWO, '- 11 s ago, voice B said: "Is somebody at the door?"\n')]
WAYS = [("told nothing", 0), ("told 84", 84), ("told 96", 96)]


def told(words, moment, score):
    view, before = moment
    return f"{view}Said before, oldest first:\n{before}" + (SOUND.format(180, score) if score else "") + f'Just now, voice A said: "{words}"'


def main():
    if "--test" in sys.argv:
        assert len(set(MOMENTS)) == 10 and "much like your name: 84 of 100" in told("Hey.", MOMENTS[0], 84) and "your name" not in told("Hey.", MOMENTS[0], 0)
        return print("ok")
    question = (OS / "crates/mind/src/for_me_yours.md").read_text(encoding="utf-8").strip()
    row = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", row[1]), os.environ.get("URL", row[2])
    secret = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY") or sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    first = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Wednesday."}, {"role": "user", "content": "Thanks."}]
    if ask(base, secret, model, first, 60) is None:
        sys.exit("no answer to an ordinary exchange: nothing counted")
    for words in ("Hey.", "Hello?"):
        for way, score in WAYS:
            with concurrent.futures.ThreadPoolExecutor(2) as pool:
                got = list(pool.map(lambda m: ask(base, secret, model, [{"role": "system", "content": question}, {"role": "user", "content": told(words, m, score)}]), MOMENTS))
            there = [g for g in got if g is not None]
            if len(there) < 8:
                sys.exit(f"{words} {way}: only {len(there)} of 10 answered, so it can't tell")
            print(f"{words:7} {way:13} for the lamp {sum(g == 'lamp' for g in there):2} of {len(there):2} | " + " ".join(g if g is not None else "-" for g in got), flush=True)
    return None


if __name__ == "__main__":
    sys.exit(main())
