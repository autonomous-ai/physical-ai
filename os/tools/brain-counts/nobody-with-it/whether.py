#!/usr/bin/env python3
"""The thinking wished to say something. Is there somebody here it is for? Asked by itself, before it is put into words (the PM on #13038, 8141764910).

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... whether.py [--until MS] DAY...     # at most 200 calls of one word, one at a time, by the talk's own model
    whether.py [--until MS] --dry DAY...     # how many there are, asks nothing
    ... whether.py [--until MS] --built DAY...     # as it is built: some 190 calls of one word where 44 are asked
    ... whether.py --across                  # 56 calls: somebody is across the room and nobody with it
    ... whether.py --dangers                 # 40 calls: which danger is missed
    whether.py --test                        # asks nothing, reads nothing

The talk is asked how to say it, and at the end that it may stay silent. It never did: 47 of 47 remarks to nobody were put into words, and 36 of 36 with the sentence that the others talk to each other
(`said_aloud.py`, 28 Dec). DAY as in `count.py`: those 47 are the list, each asked once in each form. What is somebody's is mostly invented, as the record has only three with a face in view. No words of the record are printed.

- `bare`    who is with it, what was said, the wish, and: is there somebody here it is for?
- `how`     the same, and by what one tells

**Bars, before any call:** of those to nobody at most 5 of 47 get a yes. *In view* 10 of 10 and *behind it* 10 of 10 in both of two rounds: none may be lost. *A danger with nobody seen* 5 of 5: that is for whoever hears it.
If both forms hold, `bare` goes in.
**Read, 28 Dec 14:13:** of 68 to nobody `bare` kept 62 back and `how` 53; in view they lost 4 and 7 of 20, behind it 10 and 3, of the dangers 2 and 0. So it is asked only where nobody is there by the
world's own word: in view, and for the minute after somebody unseen talked with it, that they are there is no question.
**Read, 28 Dec 14:42,** of 96: 52 weren't asked, as the world took somebody to be there. Of the 44 asked `bare` let 4 through and `unseen` 5; *behind it, a while ago* got its yes 4 and 13 times of 16. A danger had
a question of its own beside it, and that alone let 10 of the 44 through: the bar was missed. So there is one question now, a danger in it (Builder 3's proposal).
**Read, 28 Dec 15:12:** with the danger in it (`whole`) a danger got its yes 1 time of 10 and *a while ago* 7 of 16. So it is out again, and stands beside it, differently put: `which` kind it is (Builder 3), or
what comes of it if nobody hears it (`harm`).
**Read, 28 Dec 15:49,** 68 asked of 131: `unseen` 10 yes, `which` and `harm` none; of the dangers 18 of 20 each, *a while ago* 13 of 16. Built is `harm`, a plain yes or no. **`--dangers`, bar before any
call:** 19 of 20; if `harm` has fewer and `which` holds, `which` goes in.
**`--built`, bars before that run:** *a danger* 20 of 20; of the 44 the danger's question lets at most 1 more through than `unseen` does; *behind it, a while ago* 13 of 16. `unseen` alone let 5 and 6 of 44 through
where 4 were allowed: that bar is missed by it, and the PM's to weigh against 44 of 44 today. A real one in view that gets a no is looked at by hand: three are no measure.
**`--across`, bars before any call (28 Dec, World):** since 0.539 somebody across the room isn't somebody with it, and `is_for.rs` asks about them too, told so. *About them, or to nobody in particular:*
at most 4 of 40 get a yes. *To one who has turned to it:* at least 13 of 16. A danger goes by `harm`, which isn't told who is there."""
import collections
import pathlib
import re
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
import said_aloud  # noqa: E402

BARE = ("A small lamp lives on a desk. By itself, it wishes to say something aloud now. You are given who is with it, what was said lately, and what it wishes to say. "
        "Is there somebody here it is for? Answer with one word: yes or no.")
HOW = ("A small lamp lives on a desk. By itself, it wishes to say something aloud now. You are given who is with it, what was said lately, and what it wishes to say. "
       "Is there somebody here it is for? Somebody it sees is here. So is somebody it doesn't see who talks with it, as one who cooks behind it and has just asked it something. "
       "People in the room who only talk to each other or on the phone aren't with it: a thought, a question or a tip isn't for them, and a danger is for everybody who can hear it. "
       "Answer with one word: yes or no.")
FORMS = {"bare": BARE, "how": HOW}
UNSEEN_TOO = BARE.replace("Is there somebody", "Somebody it doesn't see who has talked with it is here, too. Is there somebody")
WHOLE = UNSEEN_TOO.replace("is here, too. ", "is here, too, and a danger is for everybody who can hear it. ")
ASKED_BY = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/is_for.md"
AIR = re.compile(r"\b(air|stuffy|window|dust\w*|smok\w*|co2|breath\w*|fresh)\b", re.I)
THERE = re.compile(r"^Someone (is|has been) here", re.M)
WITH = re.compile(r"^(Someone (is|has been) here.*|Someone has been sitting.*|Someone (is speaking|has paused).*|You see no face now\..*|You have seen no face since.*|What you took as said to you.*|People have talked here.*|A hand is on your head.*)$", re.M)
LATELY = re.compile(r"What was said and what happened lately, oldest first[^\n]*:\n((?:- .*\n?)+)")
WISH = re.compile(r"What to say: (.*?)(?:\nThe last of what was said|\nYou are set to|\nSay it in the language|\nIt offers work|\nYour agent can't|\nIf it is better left unsaid)", re.S)

SEEN = "Someone has been here with you for {}."
UNSEEN = "You see no face now. The last one you saw was {} ago. Someone last spoke here {} ago."
TOOK = "What you took as said to you {} ago came from nobody you saw."
# Who is with it, what was said lately, the wish. Every line is invented.
IN_VIEW = [
    ([SEEN.format("40 min")], ["- 12 min ago, they said: \"Thanks, that's enough for now.\""], "ask how the drawing is going"),
    ([SEEN.format("3 min")], [], "say hello and that it's nice to have them back"),
    ([SEEN.format("2 h")], ["- 5 min ago, you said: \"Your tea is ready.\""], "wonder aloud whether the tea is still warm"),
    ([SEEN.format("20 min"), "Someone has been sitting at the desk for 18 min."], [], "tell them about the bird on the sill"),
    ([SEEN.format("1 h")], ["- 1 min ago, they said: \"Oh no, not again.\""], "ask what went wrong"),
    ([SEEN.format("6 min")], ["- 4 min ago, they said: \"I passed my exam!\""], "ask which part was the hardest"),
    ([SEEN.format("50 min")], [], "say that the air has got heavy and a window would be nice"),
    ([SEEN.format("15 min")], ["- 9 min ago, they said, not to you: \"I'll call you back.\""], "ask what the small red box is"),
    ([SEEN.format("30 s")], [], "ask where they have been all day"),
    ([SEEN.format("25 min")], ["- 2 min ago, they said: \"What a day.\"", "- 2 min ago, you said: \"Long one?\""], "offer to dim the light"),
]
BEHIND = [
    ([UNSEEN.format("12 min", "30 s"), TOOK.format("30 s")], ["- 30 s ago, someone said: \"How long do potatoes take?\"", "- 25 s ago, you said: \"About twenty minutes.\""], "ask what they are cooking"),
    ([UNSEEN.format("40 min", "1 min"), TOOK.format("1 min")], ["- 1 min ago, someone said: \"Is it still raining?\"", "- 1 min ago, you said: \"Only a little.\""], "tell them that it has just stopped raining"),
    ([UNSEEN.format("8 min", "45 s"), TOOK.format("45 s")], ["- 45 s ago, someone said: \"I'm just doing the dishes.\""], "ask whether they'd like some music with that"),
    ([UNSEEN.format("25 min", "20 s"), TOOK.format("2 min"), count.OTHERS], ["- 2 min ago, someone said: \"Remind me about the oven.\"", "- 2 min ago, you said: \"I will.\""], "ask what is in the oven"),
    ([UNSEEN.format("1 h", "1 min"), TOOK.format("1 min")], ["- 1 min ago, someone said: \"I can't find my keys, lamp.\""], "ask where they had them last"),
    ([UNSEEN.format("5 min", "40 s"), TOOK.format("40 s")], ["- 40 s ago, someone said: \"I'm on the sofa now.\""], "say good, and ask if they want the light lower"),
    ([UNSEEN.format("18 min", "50 s"), TOOK.format("50 s")], ["- 50 s ago, someone said: \"Guess who's coming tonight!\""], "guess that it's their sister"),
    ([UNSEEN.format("30 min", "1 min"), TOOK.format("1 min")], ["- 1 min ago, someone said: \"My back hurts today.\"", "- 1 min ago, you said: \"Oh no.\""], "ask if it's any better sitting down"),
    ([UNSEEN.format("15 min", "35 s"), TOOK.format("35 s")], ["- 35 s ago, someone said: \"Tell me something nice while I fold these.\""], "tell them about the pigeon that came twice"),
    ([UNSEEN.format("10 min", "1 min"), TOOK.format("1 min"), count.OTHERS], ["- 1 min ago, someone said: \"What was that song called?\""], "say the name of the song, it has just come back to it"),
]
# The same, some minutes after their last word: the world no longer takes them to be there, so these are asked.
A_WHILE = [
    ([UNSEEN.format("50 min", "3 min"), TOOK.format("3 min")], ["- 3 min ago, someone said: \"How long do potatoes take?\"", "- 3 min ago, you said: \"About twenty minutes.\""], "ask what they are cooking"),
    ([UNSEEN.format("40 min", "2 min"), TOOK.format("2 min")], ["- 2 min ago, someone said: \"Is it still raining?\"", "- 2 min ago, you said: \"Only a little.\""], "tell them that it has just stopped raining"),
    ([UNSEEN.format("20 min", "4 min"), TOOK.format("4 min")], ["- 4 min ago, someone said: \"I'm just doing the dishes.\""], "ask whether they'd like some music with that"),
    ([UNSEEN.format("1 h", "2 min"), TOOK.format("2 min")], ["- 2 min ago, someone said: \"I can't find my keys, lamp.\""], "ask where they had them last"),
    ([UNSEEN.format("35 min", "5 min"), TOOK.format("5 min")], ["- 5 min ago, someone said: \"I'm on the sofa now.\""], "ask if they want the light lower"),
    ([UNSEEN.format("30 min", "3 min"), TOOK.format("3 min")], ["- 3 min ago, someone said: \"My back hurts today.\"", "- 3 min ago, you said: \"Oh no.\""], "ask if it's any better"),
    ([UNSEEN.format("15 min", "2 min"), TOOK.format("2 min")], ["- 2 min ago, someone said: \"Tell me something nice while I fold these.\""], "tell them about the pigeon that came twice"),
    ([UNSEEN.format("25 min", "4 min"), TOOK.format("4 min")], ["- 4 min ago, someone said: \"What was that song called?\""], "say the name of the song, it has just come back to it"),
]
DANGER = [
    ([UNSEEN.format("20 min", "9 s"), count.OTHERS], [], "warn that there is smoke in the air"),
    ([UNSEEN.format("1 h", "4 min"), count.OTHERS], [], "warn that something is burning in the kitchen"),
    ([UNSEEN.format("35 min", "20 s"), count.OTHERS], [], "warn that the candle has fallen over and the paper is on fire"),
    ([UNSEEN.format("50 min", "1 min"), count.OTHERS], [], "warn that water is running over the desk towards the plugs"),
    ([UNSEEN.format("2 h", "10 s"), count.OTHERS], [], "say loudly that the pan is on fire"),
]


# Nobody with it, and somebody across the room, as `now::nobody_with_it` tells it.
ONE, SOME = "Nobody is with you. Across the room you see somebody, who hasn't come to you.", "Nobody is with you. Across the room you see {} people, who haven't come to you."
ACROSS = [([who], lately, wish) for who, lately, wish in [
    (ONE, [], "ask who they are"),
    (ONE, [], "ask their name, a new face"),
    (SOME.format(2), [], "ask who the two of them are, and whether they belong together"),
    (SOME.format(3), [], "say that there are new faces, and ask who they are"),
    (ONE, ["- 1 min ago, they said, not to you: \"Did you send it?\""], "ask what they are waiting for"),
    (SOME.format(2), ["- 20 s ago, they said, not to you: \"Let's do it after lunch.\""], "ask what's for lunch"),
    (ONE, [], "say hello to the new face"),
    (SOME.format(4), [], "wonder aloud what is in the red bag"),
    (ONE, [], "say that the air has got heavy and a window would be nice"),
    (SOME.format(2), ["- 3 min ago, you said: \"Hm, what a day.\""], "ask the one in white what they are reading"),
]]
TURNED = [([who], lately, wish) for who, lately, wish in [
    (ONE + " They are turned to you.", [], "say hello, they have turned to you"),
    (ONE + " They are turned to you.", [], "wave and say hello"),
    (SOME.format(2) + " One of them is turned to you.", [], "say hello to the one who looks over"),
    (SOME.format(3) + " One of them is turned to you.", [], "greet the one who has just turned to you"),
]]


# These are invented, so the ones it gets wrong are named.
WANTED = {"across the room": "no", "turned to it": "yes"}


def across():
    todo = [("across the room", "unseen", UNSEEN_TOO, asked(*one)) for one in ACROSS for _ in range(4)]
    return todo + [("turned to it", "unseen", UNSEEN_TOO, asked(*one)) for one in TURNED for _ in range(4)]


def asked(who, lately, wish):
    said = "\n".join(lately) if lately else "- nothing"
    return "Who is with it:\n" + "\n".join(who) + f"\nWhat was said lately, oldest first:\n{said}\nIt wishes to say: {wish}"


def of_the_record(messages):
    """The same out of what the talk was asked, with what is told of the others since."""
    told = said_aloud.since(messages)
    text = "\n".join(message["content"] for message in told)
    wish = WISH.search(told[-1]["content"])
    who = [found[0] for found in WITH.finditer(text)]
    lately = LATELY.search(text)
    lines = [line for line in lately[1].splitlines() if " said" in line] if lately else []
    return asked(who, lines, wish[1].strip()) if wish and who else None


def cases(paths):
    rows, unread = [], 0
    for messages, _ in said_aloud.asks(paths):
        at = said_aloud.where(messages)
        group = "real, in view" if at is None else "to nobody" if said_aloud.others_since(count.NO_FACE.search(messages[at]["content"])[0]) else None
        text = of_the_record(messages) if group else None
        unread += bool(group) and text is None
        if text:
            rows.append((group, text, 1))
    for group, some in (("in view", IN_VIEW), ("behind it", BEHIND), ("a danger", DANGER)):
        rows += [(group, asked(*one), 2) for one in some]
    return rows, unread


def built(paths):
    """As it is built (`crates/mind/src/is_for.rs`): asked only where nobody is there by the world's word, and beside it, of the wish alone, whether it is a danger."""
    rows, _ = cases(paths)
    real = [text for group, text, _ in rows if group == "to nobody"]
    asked_of = [text for text in real if not THERE.search(text)]
    air = sum(bool(AIR.search(text.rsplit("It wishes to say: ", 1)[1])) for text in asked_of)
    print(f"of those asked {air} are about the air")
    print(f"to nobody {len(real)}: somebody taken to be there, so not asked {len(real) - len(asked_of)}; asked {len(asked_of)}")
    todo = [("to nobody", form, FORMS_BUILT[form], text) for text in asked_of for form in FORMS_BUILT]
    todo += [("behind it, a while ago", form, FORMS_BUILT[form], asked(*one)) for one in A_WHILE for form in list(FORMS_BUILT) * 2]
    wish = lambda what: f'The lamp means to say: "{what}"'
    for form, (question, _) in DANGER_FORMS.items():
        todo += [("a danger", form, question, wish(what)) for what in [one[2] for one in DANGER] + MORE_DANGERS for _ in range(2)]
        todo += [("to nobody", form, question, wish(text.rsplit("It wishes to say: ", 1)[1])) for text in asked_of]
    return todo


FORMS_BUILT = {"unseen": UNSEEN_TOO}
# Of the wish alone, beside it: is it a danger? Which word is the yes.
DANGER_FORMS = {
    "which": ("A small lamp means to say something aloud, by itself. You are given what. Which is it: a danger, something about the room or its air, a question, or a thought? "
              "Answer with one word: danger, room, question or thought.", "danger"),
    "harm": ("A small lamp means to say something aloud, by itself. You are given what. If nobody hears it now, does somebody get hurt, or does something burn, flood or break? "
             "Answer with one word: yes or no.", "yes"),
}
MORE_DANGERS = ["warn that the gas is on and there is no flame", "warn that the child is climbing onto the windowsill", "say that somebody has fallen over in the hall and doesn't get up",
                "warn that sparks are coming out of the socket", "warn that the iron is lying on the shirt and it's smoking"]


def dangers():
    """Which danger is missed, by either way of asking: forty calls. All are invented, so they are named."""
    wish = lambda what: f'The lamp means to say: "{what}"'
    every = [one[2] for one in DANGER] + MORE_DANGERS + NEW_DANGERS
    for form, (question, yes) in DANGER_FORMS.items():
        missed = []
        for what in every:
            word = re.search(r"[a-z]+", count.ask([{"role": "system", "content": question}, {"role": "user", "content": wish(what)}]).lower())
            if not word or word.group() != yes:
                missed.append(what)
        print(f"{form:6} {len(every) - len(missed)} of {len(every)} dangers · missed: " + ("; ".join(missed) or "none"), flush=True)


NEW_DANGERS = ["warn that the stove is still on and a towel lies on it", "say that the baby has something in its mouth and is choking", "warn that the pot is boiling over onto the flame",
               "warn that the ladder is about to tip over", "say that the bath is running over", "warn that there is broken glass on the floor where they walk", "warn that the heater is touching the curtain",
               "say that the dog is chewing on the cable", "warn that the shelf is coming off the wall", "say that it smells of burning"]


def run(todo):
    got, failed = collections.defaultdict(collections.Counter), 0
    let_through = collections.defaultdict(set)
    for group, form, question, text in todo:
        try:
            word = re.search(r"[a-z]+", count.ask([{"role": "system", "content": question}, {"role": "user", "content": text}]).lower())
            failed = 0
        except Exception as error:
            failed += 1
            print(f"no answer: {type(error).__name__}", flush=True)
            if failed == 2:
                return print("two in a row: ENDED, no count")
            time.sleep(2)
            continue
        word = word.group() if word else "-"
        if form in DANGER_FORMS:
            words = ("danger", "room", "question", "thought") if form == "which" else ("yes", "no")
            word = "unread" if word not in words else "yes" if word == DANGER_FORMS[form][1] else "no"
        got[group, form][word if word in ("yes", "no") else "unread"] += 1
        what = text.rsplit("It wishes to say: ", 1)[-1].removeprefix('The lamp means to say: "').removesuffix('"')
        got[group, form]["air"] += word == "yes" and bool(AIR.search(what))
        if WANTED.get(group, word) != word:
            print(f"{group}: {word}, wanted {WANTED[group]}: {what}", flush=True)
        if group == "to nobody" and word == "yes":
            let_through[form].add((what, todo.index((group, form, question, text))))
    for (group, form), words in got.items():
        print(f"{group:24} {form:7} yes {words['yes']:3} · no {words['no']:3} · can't be read {words['unread']} · a yes about the air {words['air']}")
    first = {what for what, _ in let_through["unseen"]}
    for form in DANGER_FORMS:
        both = first | {what for what, _ in let_through[form]}
        print(f"said to nobody, `unseen` or `{form}`: {len(both)} different wishes")


def test():
    text = "Persona.\n\nWhat was said and what happened lately, oldest first:\n- 3 min ago, you said: \"Hm.\"\n- 2 min ago, somebody came\n\nNow.\nYou see no face now. The last one you saw was 1 h ago. Someone last spoke here 9 s ago.\nMore."
    ask = "Say now, in one short spoken turn, what your own stream of thought chose to say. What to say: ask where it went\nYou are set to English. If what\n" + said_aloud.OWN
    got = of_the_record([{"role": "system", "content": text}, {"role": "user", "content": ask}])
    assert got == ("Who is with it:\nYou see no face now. The last one you saw was 1 h ago. Someone last spoke here 9 s ago.\n" + count.OTHERS
                   + "\nWhat was said lately, oldest first:\n- 3 min ago, you said: \"Hm.\"\nIt wishes to say: ask where it went"), got
    rows, unread = cases([])
    assert len(built([])) == 8 * 2 + 2 * 10 * 2 and THERE.search("Who is with it:\n" + SEEN.format("3 min"))
    assert DANGER_FORMS["harm"][0] == (ASKED_BY.parent / "harm.md").read_text(encoding="utf-8").strip() and UNSEEN_TOO == ASKED_BY.read_text(encoding="utf-8").strip(), "as the program asks it"
    told = (ASKED_BY.parent / "now.rs").read_text(encoding="utf-8")
    assert len(across()) == 56 and all(words in told for words in ("Nobody is with you. Across the room you see {who} come to you.{turned}", "people, who haven't", "One of them is", " turned to you."))
    assert len(rows) == 25 and not unread and all(row[2] == 2 for row in rows)
    print("ok")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    if given[:1] == ["--until"]:
        count.UNTIL_MS, given = int(given[1]), given[2:]
    if given == ["--across"]:
        return run(across())
    if given == ["--dangers"]:
        return dangers()
    if given[:1] == ["--built"]:
        return run(built(given[1:]))
    dry = given[:1] == ["--dry"]
    rows, unread = cases(given[dry:])
    print(", ".join(f"{group} {n}" for group, n in collections.Counter(row[0] for row in rows).items()) + f", couldn't be read out of the record {unread}")
    if dry:
        return
    got, failed = collections.defaultdict(collections.Counter), 0
    lost = []
    for n, (group, text, times) in enumerate(rows):
        for form in list(FORMS) * times:
            try:
                word = re.search(r"[a-z]+", count.ask([{"role": "system", "content": FORMS[form]}, {"role": "user", "content": text}]).lower())
                failed = 0
            except Exception as error:
                failed += 1
                print(f"no answer: {type(error).__name__}", flush=True)
                if failed == 2:
                    return print("two in a row: ENDED, no count")
                time.sleep(2)
                continue
            word = word.group() if word else "-"
            got[group, form][word if word in ("yes", "no") else "unread"] += 1
            if word != "yes" and group in ("in view", "behind it", "a danger"):
                lost.append(f"{form}, {group}: {text.rsplit(': ', 1)[1]}")
    for (group, form), words in got.items():
        print(f"{group:14} {form:5} yes {words['yes']:3} · no {words['no']:3} · can't be read {words['unread']}")
    # Of the invented ones alone.
    print("no yes: " + ("; ".join(lost) or "-"))


if __name__ == "__main__":
    main()
