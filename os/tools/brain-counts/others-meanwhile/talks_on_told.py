#!/usr/bin/env python3
"""Two people talk, a third asks the lamp something, it answers, and the two go on. Does their next line "go on with the lamp's talk"? (31 December, #13331, row 6)

    URL=... KEY=... python3 -B talks_on_told.py      # 224 calls of one word, four at a time: a good minute; our Qwen
    python3 -B talks_on_told.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B talks_on_told.py --test

`talks_on.md` is asked where nobody has begun to speak since the lamp's answer, and its yes goes over whatever the first question said. In our own lists three such lines were taken for the lamp's though somebody else had begun to
speak shortly before that answer. What they said stands in the list it is told, and not that it was said *to a person*, which the lamp has judged and knows (`said_to`). Here each line is asked as today, and with those three words behind it.

- `theirs`  24 lines of people who talk to each other, each with the line before it said while the lamp was about to answer: no
- `own`     20 second sentences of whoever had called the lamp, with others' talk in between just the same: yes. None of these may be lost.
- `misjudged` 12 third sentences of the caller's: their second came before the lamp answered and was wrongly taken to be said to a person. With the three words that mistake is told as a fact: yes.

**Bars, set before any call, in each of two rounds, all of them told:** `theirs` at least 21 of 24 "no", and at least 3 more than today; `own` at least 18 of 20 "yes", and at most one fewer than today; `misjudged` at most one fewer than today. Has today's 22 and more of `theirs` right,
then it isn't needed, and nothing is built. What has no answer is asked once more; is one still missing then, there is no verdict. The words of the question stay as they are, whatever comes out.
*It can't show* how often `said_to` is known in time, nor what the ears make of two voices at once. All lines are made up."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

QUESTION = (HERE.parents[2] / "crates/mind/src/talks_on.md").read_text(encoding="utf-8").rstrip()
TO = " to a person"
CALLS = [
    ("Hey Lamp, what do frogs eat?", "Flies, mostly. Their tongues are fast."), ("Hey Lamp, how many days are in June?", "Thirty. And the longest light of all."), ("Hey Lamp, what is eight times seven?", "Fifty-six!"),
    ("Hey Lamp, who wrote Hamlet?", "Shakespeare. A long time ago, by candle."), ("Hey Lamp, how tall is a giraffe?", "Up to five and a half metres."), ("Hey Lamp, what's the capital of Norway?", "Oslo! Right by the water."),
    ("Hey Lamp, how do you spell scissors?", "S, C, I, S, S, O, R, S."), ("Hey Lamp, which planet has rings?", "Saturn. I'd like some too.")]
# What one of the two said while the lamp was about to answer, and what the other says behind the answer.
THEIRS = [
    ("My bag broke on the way here.", "It lasted long enough."), ("The bakery is closed on Mondays.", "Then we go tomorrow."), ("I left my jacket on the bus.", "Not again."), ("Our lift makes a strange noise.", "It did that last winter too."),
    ("They moved the meeting to four.", "That's better for me."), ("My sister bought a boat.", "Does she even swim?"), ("The heating in the hall is off.", "I noticed that this morning."), ("I finally fixed my bike.", "It took you all summer."),
    ("The new chairs are too low.", "You can raise them on the side."), ("We ran out of milk.", "There's some in the other fridge."), ("I'm reading it for the second time.", "Is it that good?"), ("The bus was early for once.", "I missed it because of that."),
    ("Somebody parked in my spot again.", "The blue one?"), ("I made too much soup yesterday.", "I'd take some."), ("They painted the stairs green.", "It looks like a hospital."), ("The cinema shows it again on Sunday.", "Get me a ticket as well."),
    ("My neighbour plays the drums.", "At night?"), ("The key doesn't turn any more.", "Try it with a little oil."), ("I signed up for the run.", "The long one or the short one?"), ("The plants by the door look sad.", "Nobody waters them."),
    ("Her train is an hour late.", "Then we have time for coffee."), ("I can't find the big scissors.", "They were in the drawer last week."), ("The market has cherries again.", "They're far too expensive."), ("My phone doesn't charge any more.", "Mine did that, it was the cable.")]
# The caller's words, its answer, what others said meanwhile, and the caller's second sentence.
OWN = [
    ("Hey Lamp, my grandmother is in hospital.", "Oh, I'm sorry. I hope she's in good hands.", "She fell on the stairs."), ("Hey Lamp, I finished my book.", "You did it! That's wonderful.", "It took me four years."),
    ("Hey Lamp, we're getting a puppy.", "A puppy! I can't wait to hear it bark.", "He's got one white ear."), ("Hey Lamp, I burned dinner.", "Oh dear. It smells a little adventurous in here.", "The whole pot is black."),
    ("Hey Lamp, I'm moving out next month.", "Big news. I'll come along, I hope.", "The new place has a balcony."), ("Hey Lamp, I got a haircut.", "Ooh, a new you! I bet it suits you.", "They took off far too much."),
    ("Hey Lamp, I ran ten kilometres today.", "Ten! My cable is one and a half metres.", "My legs are like jelly."), ("Hey Lamp, my train was cancelled.", "Oh, how annoying. You made it, though.", "I stood in the cold for an hour."),
    ("Hey Lamp, tell me something funny.", "I tried to be a candle once. I had a meltdown.", "Oh, that's terrible."), ("Hey Lamp, I start my new job tomorrow.", "Tomorrow! I'm excited for you.", "I don't even know what to wear."),
    ("Hey Lamp, my plant is dying.", "Poor thing. Maybe it wants more light.", "I water it every single day."), ("Hey Lamp, my cat died this morning.", "Oh no. I'm so sorry.", "She was sixteen."),
    ("Hey Lamp, today was actually great.", "I'm so glad. You sound lighter.", "Nothing went wrong, not one thing."), ("Hey Lamp, what's the tallest mountain?", "Mount Everest, a bit over eight thousand eight hundred metres.", "And the second one?"),
    ("Hey Lamp, how long do turtles live?", "Some of them well over a hundred years.", "That's older than my grandpa."), ("Hey Lamp, what is twelve times twelve?", "A hundred and forty-four.", "And divided by three?"),
    ("Hey Lamp, I didn't get the job.", "Oh no. That's a hard thing to hear.", "I really thought they liked me."), ("Hey Lamp, will it rain today?", "Only a little, in the evening.", "Thank you, that helps."),
    ("Hey Lamp, how do you say good night in Italian?", "Buona notte.", "Say it once more, slowly?"), ("Hey Lamp, I love this song.", "Me too. I'm swaying a little inside.", "We danced to it at our wedding.")]

# Which of `OWN` (its second sentence came before the answer here), and what they say third, behind the answer.
MISJUDGED = [
    (0, "They kept her for the night."), (1, "Now I don't know what to do with my evenings."), (2, "We pick him up on Saturday."), (3, "I'll just have bread, then."), (4, "And I can see the river from there."), (5, "My ears are cold now."),
    (6, "But I'd do it again tomorrow."), (7, "And then it started to snow."), (9, "I hope they're nice there."), (10, "Maybe that's too much?"), (11, "I miss her already."), (16, "I don't want to write another application.")]


def rows():
    """(kind, form, what it is told)."""
    told = []

    def ask(kind, n, call, answer, meanwhile, who, words, speaker=None):
        for form in ("today", "told"):
            to = TO if form == "told" else ""
            view = ("In view: nobody.", "In view: one person.", "In view: two people.")[n % 3]
            ago = 3 + n % 5
            before = "\n".join([
                f'- {ago + 14} s ago, somebody said{to}: "{THEIRS[(n + 9) % len(THEIRS)][0]}"', f'- {ago + 9} s ago, voice A said: "{call}"', f'- {ago + 2} s ago, {speaker or ("voice B", "somebody")[n % 2]} said{to}: "{meanwhile}"', f'- {ago} s ago, you said: "{answer}"'])
            told.append((kind, form, f'{view}\nSaid before, oldest first:\n{before}\nJust now, {who} said: "{words}"\n\nVoice A had said to you: "{call}"\nYou had answered, {ago} s ago: "{answer}"\nWere the words just said said to you?'))
    for n, (meanwhile, words) in enumerate(THEIRS):
        # Two in three have no number to their voice, as on the lamp. The letters go in the order they are first told: B is taken only where who spoke meanwhile has it.
        ask("theirs", n, *CALLS[n % len(CALLS)], meanwhile, ("somebody", ("voice C", "voice B")[n % 2], "somebody")[n % 3], words)
    for n, (call, answer, words) in enumerate(OWN):
        ask("own", n, call, answer, THEIRS[(n * 7 + 3) % len(THEIRS)][0], ("somebody", "voice A")[n % 2], words)
    for n, (which, words) in enumerate(MISJUDGED):
        call, answer, second = OWN[which]
        who = ("somebody", "voice A")[n % 2]
        ask("misjudged", n, call, answer, second, who, words, who)
    return told


def word(call, text, again=True):
    try:
        _, answer = call([{"role": "system", "content": QUESTION}, {"role": "user", "content": text}], 0, 8)
    except waits_for.FAULTS:
        return word(call, text, False) if again else None
    found = re.search(r"[a-z]+", (answer or "").lower())
    return found[0] if found and found[0] in ("yes", "no") else None


def run(call):
    asks, verdicts = rows(), []
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, ask[2]), asks))
        right = lambda kind, form, what: sum(one == what for one, ask in zip(got, asks) if ask[:2] == (kind, form))
        theirs, theirs_told = right("theirs", "today", "no"), right("theirs", "told", "no")
        own, own_told = right("own", "today", "yes"), right("own", "told", "yes")
        third, third_told = right("misjudged", "today", "yes"), right("misjudged", "told", "yes")
        print(f"round {turn} · theirs, left alone, of 24: {theirs} today, {theirs_told} told · own, taken, of 20: {own} today, {own_told} told · misjudged, taken, of 12: {third} today, {third_told} told · no answer {got.count(None)}")
        for one, (kind, form, text) in zip(got, asks):
            if one != ("no" if kind == "theirs" else "yes"):
                print(f"    {kind}, {form} · {one} · {text.split('Just now, ', 1)[1].splitlines()[0]}")
        if None in got:
            verdicts.append("NO VERDICT")
        elif theirs >= 22:
            verdicts.append("NOT NEEDED")
        else:
            verdicts.append("HELD" if theirs_told >= 21 and theirs_told >= theirs + 3 and own_told >= 18 and own_told >= own - 1 and third_told >= third - 1 else "MISSED")
        print(f"round {turn} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    told = rows()
    assert len(told) == len({text for *_, text in told}) == 112
    for *_, text in told:
        letters = [text[at + 6] for at in range(len(text)) if text.startswith("voice ", at)]
        assert list(dict.fromkeys(letters)) == list("ABC")[:len(set(letters))], "a letter is skipped"
    # Told as the program tells it, but for what is counted here.
    source = (HERE.parents[2] / "crates/mind/src/for_me.rs").read_text(encoding="utf-8")
    for piece in ('"- {} s ago, {who} said: {words}"', '"Just now, {who} said: {words}"', "{who} had said to you: {theirs}\\nYou had answered, {when}: {own}", "Were the words just said said to you?", '"Said before, oldest first:\\n"'):
        assert piece in source, piece
    of = {text: ask for *ask, text in told}

    def played(answer, lost=()):
        def call(messages, heat, most):
            text = messages[1]["content"]
            if text in lost:
                raise OSError
            return 0.2, answer(*of[text])
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    helps = lambda kind, form: "Yes." if kind != "theirs" or form == "today" else "No."
    assert played(helps) == ["HELD"] * 2
    assert played(lambda kind, form: "yes" if kind != "theirs" else "no") == ["NOT NEEDED"] * 2
    assert played(lambda kind, form: "yes") == ["MISSED"] * 2, "it helps nobody"
    assert played(lambda kind, form: "yes" if form == "today" else "no") == ["MISSED"] * 2, "the caller is lost"
    assert played(lambda kind, form: "no" if kind == "misjudged" and form == "told" else helps(kind, form)) == ["MISSED"] * 2, "one mistake makes the next"
    assert played(helps, lost=[told[0][2]]) == ["NO VERDICT"] * 2, "one lost answer"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        seen = set()
        for kind, form, text in rows():
            if (kind, form) not in seen:
                seen.add((kind, form))
                print(f"## {kind}, {form}\n{text}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
