#!/usr/bin/env python3
"""Where does "Okay. Sounds good." become a no? On another test lamp it did three times, each time over one short answer cut 3 s in, once heard as "Going." alone (#13297). Over the two longer ones
of `agreeing.py` it never did, and `rest-35.json` has long stories only. So: eight short answers, cut early, in the middle and near their end, with what they said as it was heard.

    URL=… KEY=… MODEL=… python3 -B -I over_a_short_answer.py        336 short questions, one at a time (AT_ONCE=4 by day; LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I over_a_short_answer.py --test                      no model
    python3 -B -I over_a_short_answer.py --list > short-12.json      the same for a lamp, read by `on_the_lamp.py`

**It looks for the fault and passes nothing.** Said before any call: it is there where today's sentence says "no" to 3 or more of the 24 cases of one line that agrees or says go on, by the quick word.
Is it nowhere, then neither the words nor the length make it, and it is what that lamp's question was told. All answers and lines are invented, but for the three as that lamp heard them."""
import concurrent.futures, json, os, pathlib, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import agreeing

ANSWERS = [
    ("Tell me about the ocean.", "Oh, the ocean!", "It covers most of the planet, and it's so deep in places that a mountain would vanish in it.", "Most of it, nobody has ever looked at."),
    ("Tell me about the stars.", "Ooh, the stars.", "Each one is a sun of its own, only very far away.", "Some that you see tonight may not be there any more."),
    ("Why is the sky blue?", "Because of the air.", "It scatters blue light much more than red, so blue comes at you from everywhere.", "In the evening the way is longer, and the red is left."),
    ("How do bees make honey?", "They collect nectar from flowers.", "Back home they pass it from one to the other and fan it with their wings till it's thick.", "Then they close it up with wax."),
    ("What's the best way to boil an egg?", "Start with boiling water.", "Seven minutes for a soft one, ten if you want it firm.", "Then straight into cold water, so it peels well."),
    ("How do I get a coffee stain out?", "Quick, before it dries.", "Dab it with cold water, and don't rub.", "If it's still there, a little dish soap, and then wash it as always."),
    ("What should I cook tonight?", "How about a risotto?", "You only need rice, an onion and a bit of stock.", "Stir in some cheese at the end, and it's done in half an hour."),
    ("How do I sleep better?", "Keep the room cool and dark.", "Go to bed at the same time each night, and leave the phone outside.", "And no coffee after lunch."),
]
AGREES = ["Okay. Sounds good.", "Going.", "Uh-huh, keep going.", "Okay.", "That's really interesting."]
THROUGH = ["Great, thanks.", "That's enough, thank you."]
CUTS = ("early", "in the middle", "near its end")


def lines():
    out = []
    for about, first, second, third in ANSWERS:
        words = second.split()
        half = len(words) // 2
        parts = [(f"{first} {' '.join(words[:2])}", f"{' '.join(words[2:])} {third}"), (f"{first} {' '.join(words[:half])}", f"{' '.join(words[half:])} {third}"), (f"{first} {second}", third)]
        for cut, (heard, unheard) in zip(CUTS, parts):
            out += [{"kind": kind, "cut": cut, "about": about, "heard": heard, "unheard": unheard, "words": said} for kind, some in (("goes on", AGREES), ("through", THROUGH)) for said in some]
    return out


def found(rows):
    """[(line, no, no answer, of)] of rows (line, word), and what that says."""
    out = [(said, *(sum(word == what for line, word in rows if line["words"] == said) for what in ("no", "")), sum(line["words"] == said for line, _ in rows)) for said in AGREES + THROUGH]
    mine = [row for row in out if row[0] in AGREES]
    if any(no >= 3 for _, no, _, _ in mine):
        return out, "IT IS THERE"
    return out, "NO VERDICT, too many answers are missing" if any(no + empty >= 3 for _, no, empty, _ in mine) else "NOT THERE"


def the_list():
    """Into an answer to a plain question, 3 s in. `on_the_lamp.py` knows both kinds."""
    say = [("listens", "Okay, sounds good."), ("listens", "Uh huh, keep going."), ("none", "That's enough, thank you."), ("listens", "Okay."), ("listens", "Yeah, that figures."), ("none", "Great, thanks. I'm off now."),
           ("listens", "Okay, sounds good."), ("listens", "Carry on."), ("none", "Alright, stop there, please."), ("listens", "Oh, really?"), ("listens", "Uh huh."), ("none", "Okay, I'll do that. Thanks!")]
    want = {"listens": "it goes on with its answer, by itself, and never says that it will be quiet", "none": "nothing more of the answer"}
    voices = ("Daniel", "Samantha", "Moira", "Rishi", "Karen")
    return [{"id": f"short-{kind}-{n + 1:02}", "row": "The rest of a short answer that was cut", "kind": "into", "of": kind, "say": [[0.3, f"Hey Lamp, {ANSWERS[n % 8][0][0].lower()}{ANSWERS[n % 8][0][1:]}"], [0, words]], "into": 3,
             "want": want[kind], "voice": voices[n % 5], "max": 40, "quiet": 5, "rest": True} for n, (kind, words) in enumerate(say)]


def main():
    if "--test" in sys.argv:
        asked = lines()
        assert len(asked) == 8 * 3 * 7 and all(line["heard"] and line["unheard"] and "{" not in agreeing.filled(agreeing.questions()[0], line) for line in asked)
        assert found([(line, "yes") for line in asked])[1] == "NOT THERE" and found([(line, "") for line in asked])[1].startswith("NO VERDICT")
        assert found([(line, "no" if line["words"] == "Going." and line["cut"] == "early" else "yes") for line in asked])[1] == "IT IS THERE"
        assert found([(line, "no" if line["kind"] == "through" else "yes") for line in asked])[1] == "NOT THERE" and len({case["id"] for case in the_list()}) == 12
        return print("ok")
    if "--list" in sys.argv:
        return print(json.dumps(the_list(), indent=1))
    asked, today, began = lines(), agreeing.questions()[0], time.monotonic()
    jobs = [(agreeing.filled(today if not quick else today.removesuffix(agreeing.ONE_WORD) + agreeing.SAYS_FIRST, line), quick) for quick in (True, False) for line in asked]
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("AT_ONCE") or 1)) as pool:
        said = list(pool.map(lambda job: agreeing.ask(*job), jobs))
    for name, words in (("the quick word", said[: len(asked)]), ("thinking", said[len(asked) :])):
        rows = list(zip(asked, words))
        table, says = found(rows)
        print(f"\n{name}: {says}\n| | no | no answer | of | " + " | ".join(f"no, cut {cut}" for cut in CUTS) + " |\n|---|---:|---:|---:|---:|---:|---:|")
        for line, no, empty, all_ in table:
            print(f"| {line} | {no} | {empty} | {all_} | " + " | ".join(str(sum(word == "no" and one["words"] == line and one["cut"] == cut for one, word in rows)) for cut in CUTS) + " |")
        for one, word in rows:
            if one["kind"] == "goes on" and word == "no":
                print(f"  {one['words']!r} over {one['about']!r}, cut {one['cut']}")
    return print(f"\n{len(jobs)} questions in {time.monotonic() - began:.0f} s")


if __name__ == "__main__":
    main()
