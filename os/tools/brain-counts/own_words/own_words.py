#!/usr/bin/env python3
"""Its own words, come back by its microphone, or somebody's answer over its voice? (#13006, 27 Dec)

    LOOK_READ_URL, LOOK_READ_KEY, TALK as in the other counts
    python3 own_words.py [--dry]      # 140 calls, one at a time, one word each, some 80 s

`counted` is the text of 20:46 (18 of 20 of its own words, 19 of 20 answers), `built` is `for_me::own_words` of d575dcc803.
A program's text that isn't one of the two is put in as a third entry of TEXTS. Every line is invented.
Bars: its own words 18 of 20, somebody's answer 18 of 20, and no fewer answers in the lamp's own words than `counted`."""
import json
import os
import re
import sys
import urllib.request

COUNTED = 'You are a lamp that talks. While you speak, your microphone hears your own voice too, and what it hears is written down, sometimes another way: "2" for "two". Or somebody in the room said something meanwhile.\nAnswer with one word: yes if what was heard are your own words, come back; no if somebody said it.'
BUILT = 'You are Lamp, and your microphone hears your own voice too, often with a word written wrong. You are given what you were saying and what your microphone heard in that moment. Are these your own words, come back? Answer with one word: yes or no.'
ASKING = " You were asking them something."
TEXTS = {"counted": (COUNTED, "\nAre these your own words, come back?"), "built": (BUILT, "")}

# (id, what it was saying, what its microphone heard)
OWN = [
    ('E1', 'Shall I set it for twenty minutes, or', 'for 20 minutes'),
    ('E2', 'Do you want me to read the whole recipe, or only the', 'read the whole recipe'),
    ('E3', 'Is it the dentist at three, or the', 'dentist at 3'),
    ('E4', 'Would you like to hear the next chapter now, or', 'hear the next chapter'),
    ('E5', 'Should I turn the light down a little, or leave it', 'turn the light down a little'),
    ('E6', 'How did the interview go this', 'did the interview go'),
    ('E7', 'Do you want the rain forecast for tomorrow, or for the', 'rain four cast for tomorrow'),
    ('E8', 'Which of the two songs did you like', 'of the two songs'),
    ('E9', 'Shall we try the second riddle, or have you had', 'the 2nd riddle'),
    ('E10', 'Did you sleep any better last', 'sleep any better'),
]
THEIRS = [
    ('N1', 'Do you want tea, or would you rather have', 'Tea.'),
    ('N2', 'Shall I set it for ten minutes, or for fif', 'Ten.'),
    ('N3', 'Would you like jazz tonight, or something slower, like', 'Jazz, please.'),
    ('N4', 'Is the meeting on Monday, or was it', 'Monday.'),
    ('N5', 'Should I wake you at six or at half past', 'Six.'),
    ('N6', 'Do you mean the red folder, or the one on the', 'The red one.'),
    ('N7', 'Do you want the long story or the short', 'Short.'),
    ('N8', 'Shall I tell Anna, or do you want to tell her', 'Tell Anna.'),
    ('N9', 'Warm light or cool light for', 'Warm.'),
    ('N10', 'Did you say Paris, or was it', 'Paris.'),
]
# Answers in the very words of its question.
IN_ITS_WORDS = [
    ('V1', 'Do you want tea, or would you rather have coffee', 'Coffee.'),
    ('V2', 'Shall I read the short version, or the whole recipe', 'The whole recipe.'),
    ('V3', 'Is it the dentist, or the', 'The dentist.'),
    ('V4', 'Should I wake you at six, or at half past six', 'Half past six.'),
    ('V5', 'Jazz tonight, or something slower', 'Something slower.'),
    ('V6', 'Do you mean the red folder, or the blue', 'The red folder.'),
    ('V7', 'Ten minutes, or', 'Ten minutes.'),
    ('V8', 'Warm light, or cool light for', 'Cool light.'),
    ('V9', 'Shall I tell Anna, or do you want to tell her yourself', 'Tell Anna.'),
    ('V10', 'Is the meeting on Monday, or on Tuesday', 'On Tuesday.'),
]
# It wasn't asking.
OWN_SAID = [
    ('O1', "Two minutes — I'll remind", '2'),
    ('O2', 'Ten minutes. It rings at', '10 minutes.'),
    ('O3', 'Eight legs, and most of', '8'),
    ('O4', 'It closes at half past seven', '7:30'),
    ('O5', 'Three hundred and eighty thousand kilometers', '380,000'),
    ('O6', "Yes, from four o'clock on", 'Yes.'),
    ('O7', 'There was once an owl who', 'Once an hour.'),
    ('O8', 'Fifteen. Easy one!', '15.'),
    ('O9', 'Blue it is. Do you like', 'Blue'),
    ('O10', 'No, only the book and', 'No.'),
]
THEIRS_SAID = [
    ('A1', 'For how long? Six minutes or', 'Two.'),
    ('A2', 'How long should it run?', '10 minutes.'),
    ('A3', 'At seven, as always?', 'Yes.'),
    ('A4', 'Brighter still? I can go', "No, that's enough."),
    ('A5', 'Owls can turn their heads almost', 'How far?'),
    ('A6', 'Blue, or a bit of green in', 'Green.'),
    ('A7', 'Today or tomorrow? I could', 'Tomorrow.'),
    ('A8', "For four people I'd take six, or", "We're 2."),
    ('A9', 'Ten minutes. It rings at', 'Make it 12.'),
    ('A10', 'White chocolate has cocoa butter, sugar and', 'Louder.'),
]


def ask(system, user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 100,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=60) as answer:
        said = json.load(answer)["choices"][0]["message"].get("content") or ""
    word = re.search(r"[A-Za-z]+", said)
    return word[0].lower() if word else "empty"


def jobs():
    for _ in range(2):
        for kind, own, lines in (("its own", True, OWN), ("theirs", False, THEIRS), ("theirs, in its words", False, IN_ITS_WORDS)):
            for line in lines:
                for form in TEXTS:
                    yield kind, own, form, line, ASKING
    for kind, own, lines in (("its own, not asking", True, OWN_SAID), ("theirs, not asking", False, THEIRS_SAID)):
        for line in lines:
            yield kind, own, "built", line, ""


def main():
    count = {}
    for kind, own, form, (name, saying, heard), fact in jobs():
        system, end = TEXTS[form]
        user = f'You were saying: "{saying}"{fact}\nYour microphone heard: "{heard}"{end}'
        if "--dry" in sys.argv:
            print(json.dumps([kind, form, system, user], ensure_ascii=False))
            continue
        good = (ask(system, user) == "yes") == own
        row = count.setdefault((kind, form), [0, 0, []])
        row[0], row[1] = row[0] + good, row[1] + 1
        if not good:
            row[2].append(name)
    for (kind, form), (good, of, wrong) in sorted(count.items()):
        print(f"{kind} | {form} | {good} of {of} | wrong: {' '.join(wrong) or '-'}")


if __name__ == "__main__":
    main()
