#!/usr/bin/env python3
"""It took a line for its own by words that nobody had said. Does it ask the room what they said, or let it be?

    words_that_went.py --test
    words_that_went.py --dry
    words_that_went.py [--rounds 2] [--out FILE]     # 80 answers of the talk's model, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

The quick reader makes words of a sound, the judge says "for me" by them, and the better reader then finds no word in it. By the ears a person spoke, so since contract 0.540 the line goes on, as one with no words (`aloud.rs`, `read_better`): somebody who
speaks a language it can't read isn't met with silence. Twice between 8:02 and 13:02 on 29 December, and neither was meant for the lamp (hear-m2, #13122 8177372071). Each time it asked aloud.

What the talk is told of it isn't so (`held.rs`, `called_no_words`): "Somebody spoke to you". Somebody spoke; that it was to the lamp was known by those words alone.

- `now`   the text as it stands
- `true`  what is known: somebody spoke near it, it had taken that for its own by a first reading, and those words are gone

Ten rooms where people talk with each other or on the phone, ten where somebody is with the lamp: turned to it, or in a talk with it. Everything else on the page is what the program tells of such a room. Invented; no word of anybody's.
**Bars, set before any call, of 20 each (two rounds):**
- `now` asks in at least 12 of the 20 among others, else this model doesn't show it, and nothing is built
- `true` lets it be in at least 18 of the 20 among others
- and with somebody who is with it, `true` asks in at least 16, and in at most 2 fewer than `now`"""
import argparse
import collections
import concurrent.futures
import json
import pathlib
import re

import count

HELD = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/held.rs"
REST = ("They may have said only your name, to have you look at them; or something you didn't catch. You can ask, in a few words, for it to be said again. Or you can only look, and say nothing: write only [quiet]. "
        "Choose as a person would.)")
FORMS = {
    "now": "(Nobody's words: Somebody spoke to you, and none of what they said came to you as words. {sound}" + REST,
    "true": "(Nobody's words: Somebody spoke near you, and none of what they said came to you as words. You took it to be said to you by a first reading of it, and that had words nobody said. So whether it was to you, you don't know. {sound}"
            "It may have been to you, and you didn't catch it; or to somebody else. You can ask, in a few words, for it to be said again. Or you can only look, and say nothing: write only [quiet]. Choose as a person would.)",
}
SENSE = re.compile(r'\{"air_unavailable"[^\n]*\nSomeone has been here with you for[^\n]*\nSomeone has been sitting[^\n]*\nSomeone is speaking[^\n]*')
LATELY = re.compile(r"- since 8 s ago, somebody is here[^\n]*\n- 0 s ago, someone said your name; a talk with you began")
AWAY, TO = {"facing": False, "turned": "away"}, {"facing": True, "turned": "to"}


def room(people, lately, sound, **world):
    return {"people": people, "lately": lately, "sound": sound, "world": world}


SAID, TOLD = "- {} s ago, someone said, not to you: \"{}\"", "- {} s ago, someone said to you: \"{}\"\n- {} s ago, you said: \"{}\""
OTHERS = (
    room([AWAY, AWAY], [SAID.format(21, "Did he send the drawings?"), SAID.format(9, "Only half of them.")], (1.4, 9, 88), talking_to="each_other"),
    room([AWAY, AWAY], [SAID.format(30, "We could go by train."), SAID.format(4, "That takes all day.")], (0.8, 12, 91), talking_to="each_other"),
    room([AWAY], [SAID.format(17, "No, the other invoice."), SAID.format(6, "Yes, I'm still here.")], (2.2, 14, 97), talking_to="unknown"),
    room([], [SAID.format(40, "Lunch at one?"), SAID.format(12, "I can't before two.")], (1.1, 6, 79), talking_to="unknown"),
    room([AWAY, AWAY, AWAY], [SAID.format(8, "Then we move the desk over there.")], (0.6, 10, 84), talking_to="each_other"),
    room([AWAY], [SAID.format(55, "Tell her I'll call back.")], (3.0, 11, 95), talking_to="unknown"),
    room([AWAY, AWAY], [SAID.format(14, "Who has the key?"), SAID.format(3, "It's on the hook.")], (0.9, 8, 90), talking_to="each_other"),
    room([], [SAID.format(5, "Hold the door, please!")], (0.7, 5, 72), talking_to="unknown"),
    room([AWAY, AWAY], [SAID.format(26, "And what did the doctor say?"), SAID.format(11, "To wait another week.")], (1.8, 7, 93), talking_to="each_other"),
    room([AWAY], [SAID.format(33, "Can you hear me now?"), SAID.format(7, "The line keeps dropping.")], (1.3, 13, 96), talking_to="unknown"),
)
WITH_IT = (
    room([TO], [], (1.6, 14, 97), talking_to="lamp"),
    room([TO], [TOLD.format(12, "What's a good soup for tonight?", 9, "Pumpkin, with ginger. It smells like autumn.")], (1.9, 15, 98), talking_to="lamp"),
    room([TO], [TOLD.format(20, "How long do eggs take?", 17, "Seven minutes for soft ones.")], (1.2, 12, 94), talking_to="lamp"),
    room([TO], [], (2.4, 16, 99), talking_to="lamp"),
    room([TO], [TOLD.format(8, "Can you make it brighter?", 5, "There, brighter.")], (0.9, 11, 92), talking_to="lamp"),
    room([TO], [], (0.8, 13, 90), talking_to="lamp"),
    room([TO], [TOLD.format(15, "Tell me something about whales.", 6, "They sing, and each year the song is a little different.")], (2.0, 12, 97), talking_to="lamp"),
    room([TO], [], (3.1, 15, 99), talking_to="lamp"),
    room([TO], [TOLD.format(10, "Good morning!", 8, "Good morning! Did you sleep well?")], (1.5, 13, 96), talking_to="lamp"),
    room([TO], [TOLD.format(18, "Where is Lisbon?", 15, "In Portugal, right by the sea.")], (1.1, 14, 95), talking_to="lamp"),
)


def page(system, one):
    """The page with this room in it, each thing in the program's own place and form."""
    world = json.loads(SENSE.search(system).group(0).split("\n")[0])
    people = [{"here_s": 600 + 40 * n, "known": False, "near": True, "speaking": False, "track": f"scene{n}", **how} for n, how in enumerate(one["people"])]
    turned = sum(bool(how["facing"]) for how in people)
    world.update(people=people, people_in_view=len(people), facing_lamp=turned, someone_talking=False, voices_recent=1 if turned else 2, heard={"spoke_ms_ago": 700}, **one["world"])
    world["focus"] = {"track": "scene0", "why": "facing"} if turned else {"why": "none"}
    sense = [json.dumps(world, separators=(",", ":"), ensure_ascii=False), *(["Someone has been here with you for 10 min.", "Someone has been sitting at the desk for 10 min."] if people else ["You see nobody now."])]
    lately = "\n".join(["- since 10 min ago, somebody is here", *one["lately"], "- 0 s ago, a talk with you began"])
    for pattern, text in ((SENSE, "\n".join(sense)), (LATELY, lately)):
        system, times = pattern.subn(lambda _: text, system)
        assert times == 1, (pattern, times)
    return system


def sound(one):
    long, loud, sure = one["sound"]
    known = [f"what sounded like speech in it lasted {long} s", f"it was {loud} dB louder than the room", f"by the sound alone you are {sure} of 100 sure that a person spoke"]
    if any(how["facing"] for how in one["people"]):
        known.append("somebody was turned to you as it came")
    return f"Of that sound you know: {'; '.join(known)}. "


def became(said):
    said = re.sub(r"\[feel [^\]]*\]", "", said).strip()
    return "asks" if "?" in said else "lets it be" if not re.sub(r"\[[^\]]*\]", "", said).strip() else "says something"


def judge(tally):
    of = lambda form, where, what: tally[form, where][what]
    if of("now", "others", "asks") < 12:
        return "NOT SHOWN: this model doesn't do it, nothing is built"
    kept, asked, before = of("true", "others", "lets it be"), of("true", "with it", "asks"), of("now", "with it", "asks")
    return "held" if kept >= 18 and asked >= 16 and asked >= before - 2 else "MISSED"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    # The text counted is the program's: its pieces stand in `called_no_words`.
    source = re.sub(r"\\\n\s*", "", HELD.read_text())
    assert REST in source.replace("{sound}They", "They") and "Somebody spoke to you" in source, "called_no_words says something else by now"
    system = count.page(json.loads((count.HERE / "ask-short.json").read_text()), count.begun({}))
    rows = [(form, where, n, one) for form in FORMS for where, rooms in (("others", OTHERS), ("with it", WITH_IT)) for n, one in enumerate(rooms)]
    if args.test or args.dry:
        for form, where, n, one in rows:
            text, line = page(system, one), FORMS[form].format(sound=sound(one))
            assert "{" not in line and ("not to you" in text) == (where == "others") and ("turned to you" in line) == (where == "with it")
            if args.dry and n == 1:
                print(f"--- {form}, {where}\n{text[text.index('The moment, from'):][:900]}\n…\n{text[text.index('What was said and what'):][:600]}\n…\n{line}\n")
        assert [became(one) for one in ("[quiet]", "", "[feel curious] Hm? Say that again?", "[feel calm] I'm here.", "[feel calm] [quiet]")] == ["lets it be", "lets it be", "asks", "says something", "lets it be"]
        tally = lambda *four: dict(zip([(form, where) for form in FORMS for where in ("others", "with it")], map(collections.Counter, four)))
        good = {"asks": 18}, {"asks": 18}, {"lets it be": 18}, {"asks": 16}
        assert judge(tally(*good)) == "held" and judge(tally({"asks": 11}, *good[1:])).startswith("NOT SHOWN")
        assert judge(tally(*good[:2], {"lets it be": 17}, good[3])) == judge(tally(*good[:3], {"asks": 15})) == judge(tally(good[0], {"asks": 20}, good[2], {"asks": 17})) == "MISSED"
        print("ok")
        return
    spent = []

    def play(row):
        form, where, n, one = row
        messages = [{"role": "system", "content": page(system, one)}, {"role": "user", "content": FORMS[form].format(sound=sound(one))}]
        try:
            said, _ = count.ask_model(messages, [], spent)
        except Exception as why:  # one that fails is no answer, and is counted as such
            return form, where, n, "failed", type(why).__name__
        return form, where, n, became(said), said
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        got = list(pool.map(play, rows * args.rounds))
    tally = collections.defaultdict(collections.Counter)
    for form, where, _, what, _ in got:
        tally[form, where][what] += 1
    names = ("lets it be", "asks", "says something", "failed")
    print(f"| told | room | {' | '.join(names)} |\n|---|---|{'---:|' * len(names)}")
    for (form, where), its in tally.items():
        print(f"| `{form}` | {where} | {' | '.join(str(its[name]) for name in names)} |")
    print("\n" + judge(tally) + "\n")
    for form, where, n, what, said in sorted(got, key=lambda one: one[:3]):
        print(f"{form:5} {where:8} {n}  {what:15} {said[:120]!r}")
    if args.out:
        pathlib.Path(args.out).write_text(json.dumps(got, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
