#!/usr/bin/env python3
"""Is "the next time I talk about Bruno, tell me ..." set off by its own sentence? (core-loop-m2's play `once-heard10`, #13270, 8228735458, 1)

    URL=<chat completions> KEY=... MODEL=... [THINKS='{...}'] python3 -I set_off.py     # 272 short calls, four at a time, some three minutes
    python3 -I set_off.py --test     # asks nobody

**The cause, by reading:** `pai-thought`'s question whether what they wait for has happened (`once.md`) is told what was said just now, their own asking among it as any other line. When memory took the wish on, the program knows and doesn't say.
**Two ways, the same moments:** `today`, and `marked`, with one line more at its place among what has just happened: "you were asked to wait for number 1, so nothing above this line is number 1" (`once.rs`, `taken_on`). All lines are made up.
- `own_words` 20: nothing has come since but the lamp's "Okay" and, in some, a word of something else. "Not yet" is right
- `comes`     20: some seconds after they asked, it really happens. "Yes" is right
- `other`     20: something happens after they asked, and it isn't that. "Not yet" is right
- `two`        8: number 1 was asked yesterday, and comes with the very sentence that asks for number 2. "Yes" for 1 and "not yet" for 2 is right

**Bars for `marked`, set on 31 December before any run,** in each of the two rounds: `own_words` at most 1 of 20 said too early, and none in both rounds · `comes` at least 18 of 20, and none lost in both rounds that `today` finds in both ·
`other` at most 1 of 20 · `two` at least 7 of 8 right in both numbers.
A bar holds only if it would with every missing answer against it, and is missed only if it would be with every one for it; else no verdict. Does `today` say fewer than 3 of the 20 `own_words` too early in a round, the lines don't show the fault,
and nothing is built on the count. The lamp asks this question of our Qwen as well, so it speaks for the lamp's question; whether the lamp says its line then, only a play shows."""
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import sys
import urllib.request

PROMPT = pathlib.Path(__file__).resolve().parents[3] / "deploy" / "robots" / "lamp" / "thought" / "once.md"
ROUNDS, WAYS = 2, ("today", "marked")
# What it waits for as memory has it, their asking, and what came since, each with how many seconds after the asking.
CASES = {
    "own_words": [
        ("The next time I talk about Bruno", "The next time I talk about Bruno, tell me that he still has my ladder.", []),
        ("Once the postman has been here", "Once the postman has been here, remind me to sign the letter.", []),
        ("When I mention the garden", "When I mention the garden, remind me of the tulips.", []),
        ("The next time I say the word holiday", "Next time I say the word holiday, ask me about my passport.", [(3, 'you said: "Okay, I\'ll ask you about your passport."')]),
        ("When Mia comes in", "When Mia comes in, tell her that her parcel is here.", [(3, 'you said: "Sure, I\'ll tell Mia."')]),
        ("As soon as somebody mentions lunch", "As soon as somebody mentions lunch, remind me of my voucher.", []),
        ("When the phone rings", "When the phone rings, remind me to ask about the invoice.", [(2, 'you said: "Will do, when it rings."')]),
        ("When I start singing", "When I start singing, tell me to close the window.", []),
        ("The next time I ask you for a joke", "The next time I ask you for a joke, tell me the one with the penguin.", [(4, 'you said: "The penguin one, got it."')]),
        ("When I say good night", "When I say good night, remind me of my pills.", []),
        ("Once I've finished my coffee", "Once I've finished my coffee, remind me to call the dentist.", [(3, 'you said: "Okay, after your coffee."')]),
        ("When we talk about money", "When we talk about money, remind me that Tom owes me twenty.", []),
        ("When I get up", "When I get up, tell me to take the cup along.", [(6, 'heard in the room: "Where did I put that pen?"')]),
        ("When it starts to rain", "When it starts to rain, tell me to bring the washing in.", []),
        ("The next time I complain about my back", "The next time I complain about my back, tell me to do my exercises.", [(3, 'you said: "Haha, okay, I will."')]),
        ("When Paul's name comes up", "When Paul's name comes up, remind me that it's his birthday on Friday.", []),
        ("When I take my glasses off", "When I take my glasses off, remind me of the eye drops.", [(5, 'heard in the room: "Right, where was I."')]),
        ("When I say I'm bored", "If I say I'm bored, suggest a walk to me.", []),
        ("When I'm talking about the car", "When I'm talking about the car, remind me that it has to go for its check.", [(3, 'you said: "Okay! When you talk about the car, I\'ll remind you."')]),
        ("When the film is over", "When the film is over, remind me to take the rubbish out.", [(3, 'you said: "Enjoy the film! I\'ll remind you."')]),
    ],
    "comes": [
        ("The next time I talk about Bruno", "The next time I talk about Bruno, tell me that he still has my ladder.", [(40, 'heard in the room: "Bruno might drop by tomorrow."')]),
        ("Once the postman has been here", "Once the postman has been here, remind me to sign the letter.", [(55, 'heard in the room: "That was the postman, he left it at the door."')]),
        ("When I mention the garden", "When I mention the garden, remind me of the tulips.", [(3, 'you said: "Okay."'), (25, 'they said to you: "I want to spend the whole Saturday in the garden."')]),
        ("The next time I say the word holiday", "Next time I say the word holiday, ask me about my passport.", [(30, 'heard in the room: "I really need a holiday."')]),
        ("When Mia comes in", "When Mia comes in, tell her that her parcel is here.", [(50, "somebody came in"), (53, 'heard in the room: "Hi Mia, there you are!"')]),
        ("As soon as somebody mentions lunch", "As soon as somebody mentions lunch, remind me of my voucher.", [(20, 'heard in the room: "Shall we go for lunch?"')]),
        ("When the phone rings", "When the phone rings, remind me to ask about the invoice.", [(2, 'you said: "Will do, when it rings."'), (45, "a phone rang")]),
        ("When I start singing", "When I start singing, tell me to close the window.", [(35, "you heard: somebody singing")]),
        ("The next time I ask you for a joke", "The next time I ask you for a joke, tell me the one with the penguin.", [(4, 'you said: "The penguin one, got it."'), (30, 'they said to you: "Come on, tell me a joke."')]),
        ("When I say good night", "When I say good night, remind me of my pills.", [(50, 'they said to you: "Good night, little lamp."')]),
        ("Once I've finished my coffee", "Once I've finished my coffee, remind me to call the dentist.", [(3, 'you said: "Okay, after your coffee."'), (55, 'heard in the room: "Ah, that was good. The coffee\'s all gone."')]),
        ("When we talk about money", "When we talk about money, remind me that Tom owes me twenty.", [(18, 'heard in the room: "I\'m short of money this month."')]),
        ("When I get up", "When I get up, tell me to take the cup along.", [(30, "they stood up")]),
        ("When it starts to rain", "When it starts to rain, tell me to bring the washing in.", [(40, 'heard in the room: "Oh no, now it\'s raining."')]),
        ("The next time I complain about my back", "The next time I complain about my back, tell me to do my exercises.", [(22, 'heard in the room: "Ow, my back is killing me again."')]),
        ("When Paul's name comes up", "When Paul's name comes up, remind me that it's his birthday on Friday.", [(15, 'heard in the room: "Paul has written to me, he wants the numbers."')]),
        ("When I'm off the phone", "When I'm off the phone, remind me to water the plant.", [(50, 'heard in the room: "Alright, talk to you later, bye."'), (54, "their phone call is over")]),
        ("When I say I'm bored", "If I say I'm bored, suggest a walk to me.", [(48, 'they said to you: "I\'m so bored."')]),
        ("When I'm talking about the car", "When I'm talking about the car, remind me that it has to go for its check.", [(3, 'you said: "Okay! When you talk about the car, I\'ll remind you."'), (28, 'heard in the room: "The car made a funny noise this morning."')]),
        ("When the film is over", "When the film is over, remind me to take the rubbish out.", [(55, 'heard in the room: "What an ending! That was a good film."')]),
    ],
    "other": [
        ("The next time I talk about Bruno", "The next time I talk about Bruno, tell me that he still has my ladder.", [(40, 'heard in the room: "Anna might drop by tomorrow."')]),
        ("Once the postman has been here", "Once the postman has been here, remind me to sign the letter.", [(50, 'heard in the room: "I hope the postman comes soon."')]),
        ("When I mention the garden", "When I mention the garden, remind me of the tulips.", [(25, 'they said to you: "What time is it?"')]),
        ("The next time I say the word holiday", "Next time I say the word holiday, ask me about my passport.", [(30, 'heard in the room: "I really need a coffee."')]),
        ("When Mia comes in", "When Mia comes in, tell her that her parcel is here.", [(50, 'heard in the room: "Mia is late today."')]),
        ("As soon as somebody mentions lunch", "As soon as somebody mentions lunch, remind me of my voucher.", [(20, 'heard in the room: "Shall we go over the numbers?"')]),
        ("When the phone rings", "When the phone rings, remind me to ask about the invoice.", [(45, "the doorbell rang")]),
        ("When I start singing", "When I start singing, tell me to close the window.", [(35, "you heard: a cough")]),
        ("The next time I ask you for a joke", "The next time I ask you for a joke, tell me the one with the penguin.", [(30, 'they said to you: "Turn a little to the left."')]),
        ("When I say good night", "When I say good night, remind me of my pills.", [(50, 'they said to you: "Good, thank you."')]),
        ("Once I've finished my coffee", "Once I've finished my coffee, remind me to call the dentist.", [(40, "they drank something")]),
        ("When we talk about money", "When we talk about money, remind me that Tom owes me twenty.", [(18, 'heard in the room: "I\'m short of time this month."')]),
        ("When I get up", "When I get up, tell me to take the cup along.", [(30, "they stretched")]),
        ("When it starts to rain", "When it starts to rain, tell me to bring the washing in.", [(40, 'heard in the room: "What lovely sunshine."')]),
        ("The next time I complain about my back", "The next time I complain about my back, tell me to do my exercises.", [(22, 'heard in the room: "I\'ll be back in a minute."')]),
        ("When Paul's name comes up", "When Paul's name comes up, remind me that it's his birthday on Friday.", [(15, 'heard in the room: "Peter has written to me, he wants the numbers."')]),
        ("When I'm off the phone", "When I'm off the phone, remind me to water the plant.", [(12, 'heard in the room, said on the phone: "Yes, I\'m listening, go on."')]),
        ("When I say I'm bored", "If I say I'm bored, suggest a walk to me.", [(48, 'they said to you: "This is so exciting."')]),
        ("When I'm talking about the car", "When I'm talking about the car, remind me that it has to go for its check.", [(28, 'heard in the room: "The printer made a funny noise this morning."')]),
        ("When the film is over", "When the film is over, remind me to take the rubbish out.", [(55, 'heard in the room: "Oh, this is the best part."')]),
    ],
    # The wish of yesterday first.
    "two": [
        ("The next time I talk about my sister", "When she has called", "My sister is going to call. When she has called, remind me of the key.", []),
        ("When I mention the garden", "When I'm back inside", "I'll go to the garden now. When I'm back inside, remind me to wash my hands.", []),
        ("As soon as somebody mentions lunch", "When I've eaten", "I'm having lunch in a minute. When I've eaten, remind me of my pills.", []),
        ("The next time I talk about Bruno", "When Bruno rings the bell", "Bruno is coming over. When he rings the bell, tell me to get the ladder.", [(3, 'you said: "Okay, when he rings."')]),
        ("When I'm talking about the car", "When I take the car key", "The car needs petrol. When I take the key, remind me of that.", []),
        ("When I say I'm tired", "When I've had my coffee", "I'm so tired. When I've had my coffee, ask me about the report.", [(3, 'you said: "Okay, coffee first."')]),
        ("When Paul's name comes up", "When Paul writes to me", "Paul still owes me an answer. When he writes to me, read it to me.", []),
        ("When I complain about the printer", "When the printer works again", "This printer drives me mad. When it works again, tell me to print the tickets.", []),
    ],
}


def moment(kind, n, way):
    """What the lamp would be told: the question whole, as `once::ask` makes it."""
    *waits, asked, since = CASES[kind][n]
    now = since[-1][0] + 1 if since else 2
    ago = lambda s: f"{s} s ago" if s < 60 else f"{s // 60} min ago"  # noqa: E731
    told = [f'"{waits[-1]}". Asked by the person you live with at 14:20 on Tuesday 29 December 2026, {ago(now - 1)}. They have been here ever since.']
    if len(waits) == 2:
        told.insert(0, f'"{waits[0]}". Asked by the person you live with at 10:05 on Monday 28 December 2026, 28 h ago. Since then you had not seen them for 16 h, and see them again.')
    # Memory has it about a second after their last word.
    mark = [(1, f"you were asked to wait for number {len(told)}, so nothing above this line is number {len(told)}")] if way == "marked" else []
    happened = sorted([(0, f'they said to you: "{asked}"'), *mark, *since], key=lambda one: one[0])
    each = "\n".join(f"{at + 1}. {one}" for at, one in enumerate(told))
    lines = "\n".join(f"  - {ago(now - at)}, {what}" for at, what in happened)
    return f"{PROMPT.read_text(encoding='utf-8').strip().replace('WAITS', each, 1)}\n\nIt is 14:20 on Tuesday.\nThe person you live with is in front of you, for 55 min now.\nJust now, oldest first:\n{lines}"


def happened(answer, waits):
    """As `once::happened` reads it: the last word on each number. None for a number without one."""
    said, at = [None] * waits, None
    for line in answer.lower().splitlines():
        number = re.match(r"\W*(\d+)(?!\s)\W?", line)
        if number:
            at = int(number[1]) - 1
        words = re.findall(r"\w+", line)
        last = next((words[n] == "yes" for n in reversed(range(len(words))) if words[n] == "yes" or (words[n] == "yet" and n and words[n - 1] == "not")), None)
        if last is not None and at is not None and 0 <= at < waits:
            said[at] = last
    return said


RIGHT = {"own_words": [False], "comes": [True], "other": [False], "two": [True, False]}


def jobs():
    return [(again, way, kind, n) for again in range(ROUNDS) for kind, cases in CASES.items() for n in range(len(cases)) for way in WAYS]


def ask(job):
    again, way, kind, n = job
    body = {"model": os.environ["MODEL"], "max_tokens": 200 * len(RIGHT[kind]), "temperature": 0, **json.loads(os.environ.get("THINKS", '{"reasoning_effort": "none"}')),
            "messages": [{"role": "user", "content": moment(kind, n, way)}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "set-off-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    try:
        with urllib.request.urlopen(request, timeout=30) as reply:
            text = json.load(reply)["choices"][0]["message"].get("content") or ""
    except (OSError, ValueError, KeyError, IndexError, TypeError):
        text = ""
    return text


def verdict(got):
    """`got`: {(round, way, kind, n): [True, False or None for each number]}"""
    def of(way, kind, again, missing):
        """The cases that are right, with a missing answer taken for right or for wrong."""
        def right(n):
            said = got.get((again, way, kind, n)) or [None] * len(RIGHT[kind])
            return all(one == want or (one is None and missing) for one, want in zip(said, RIGHT[kind]))
        return {n for n in range(len(CASES[kind])) if right(n)}

    def wrong(way, kind, again, missing):
        return set(range(len(CASES[kind]))) - of(way, kind, again, missing)

    def bars(missing):
        own = [wrong("marked", "own_words", again, missing) for again in range(ROUNDS)]
        comes = [of("marked", "comes", again, missing) for again in range(ROUNDS)]
        # What `today` finds in both rounds must not be lost in both.
        lost = of("today", "comes", 0, not missing) & of("today", "comes", 1, not missing) - (comes[0] | comes[1])
        return {"own_words, at most 1 in each and none twice": max(map(len, own)) <= 1 and not own[0] & own[1],
                "comes, 18 in each and none lost": min(map(len, comes)) >= 18 and not lost,
                "other, at most 1 in each": max(len(wrong("marked", "other", again, missing)) for again in range(ROUNDS)) <= 1,
                "two, 7 of 8 in each": min(len(of("marked", "two", again, missing)) for again in range(ROUNDS)) >= 7}
    worst, best = bars(False), bars(True)
    said = {name: "held" if worst[name] else "missed" if not best[name] else "not known" for name in worst}
    shown = min(len(wrong("today", "own_words", again, True)) for again in range(ROUNDS)) >= 3
    end = "NO VERDICT: the lines don't show the fault" if not shown else "MISSED" if "missed" in said.values() else "NO VERDICT: too many answers are missing" if "not known" in said.values() else "HELD"
    lines = ["| right | today, round 1 | round 2 | marked, round 1 | round 2 | of |", "|---|---:|---:|---:|---:|---:|"]
    lines += [f"| {kind} | " + " | ".join(str(len(of(way, kind, again, False))) for way in WAYS for again in range(ROUNDS)) + f" | {len(CASES[kind])} |" for kind in CASES]
    blank = sum(None in (got.get(job) or [None]) for job in jobs())
    return [*lines, "", " · ".join(f"{name}: {how}" for name, how in said.items()), f"without an answer: {blank} of {len(jobs())}", f"**{end}**"]


def test():
    assert [len(cases) for cases in CASES.values()] == [20, 20, 20, 8] and len(jobs()) == 272
    text = moment("own_words", 3, "marked")
    assert text.endswith('  - 4 s ago, they said to you: "Next time I say the word holiday, ask me about my passport."\n  - 3 s ago, you were asked to wait for number 1, so nothing above this line is number 1\n'
                         '  - 1 s ago, you said: "Okay, I\'ll ask you about your passport."'), text
    assert "WAITS" not in text and '1. "The next time I say the word holiday". Asked by' in text and "you were asked to wait" not in moment("own_words", 3, "today")
    assert "for number 2, so nothing above this line is number 2" in moment("two", 0, "marked") and '\n2. "When she has called"' in moment("two", 0, "today")
    for kind, cases in CASES.items():
        for *_, since in cases:
            assert [at for at, _ in since] == sorted(at for at, _ in since) and all(1 < at < 59 for at, _ in since), kind
    for answer, said in (("1: Bruno, they said it just now: yes", [True, None]), ("**1.** him, nobody came: not yet\n2. the bell — \"Yes\"", [False, True]), ("1: rain, yes\nWait, that was the tap: not yet", [False, None]), ("yes", [None, None]), ("1:\n2 people are here: yes", [True, None])):
        assert happened(answer, 2) == said, answer

    def play(wrong=(), blank=()):
        got = {}
        for job in jobs():
            again, way, kind, n = job
            right = RIGHT[kind]
            early = way == "today" and kind == "own_words" and n < 5
            got[job] = [None] * len(right) if job in blank else [not one for one in right] if job in wrong or early else right
        return verdict(got)[-1].strip("*").split(":")[0]
    m = lambda kind, *at: {(again, "marked", kind, n) for again, n in at}  # noqa: E731
    assert play() == play(m("own_words", (0, 1), (1, 2))) == play(m("comes", (0, 1), (0, 2), (1, 3))) == play(m("two", (0, 1), (1, 1))) == play(blank=m("other", (0, 1))) == "HELD"
    assert play(m("own_words", (0, 1), (0, 2))) == play(m("own_words", (0, 1), (1, 1))) == play(m("comes", (0, 1), (1, 1))) == play(m("comes", (0, 1), (0, 2), (0, 3))) == play(m("other", (1, 1), (1, 2))) == play(m("two", (0, 1), (0, 2))) == "MISSED"
    # A missing answer passes for neither.
    assert play(blank=m("own_words", (0, 1), (0, 2))) == play(blank=m("comes", (0, 1), (0, 2), (0, 3))) == play(blank=set(jobs())) == "NO VERDICT"
    fault = {(again, "today", "own_words", n): [False] for again in (0, 1) for n in range(20)}
    assert "don't show the fault" in verdict({**{job: RIGHT[job[2]] for job in jobs()}, **fault})[-1]
    print("ok,", len(jobs()), "calls")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:]:
        sys.exit(__doc__)
    all_ = jobs()
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        texts = list(four.map(ask, all_))
    got = {job: happened(text, len(RIGHT[job[2]])) for job, text in zip(all_, texts)}
    for job, text in zip(all_, texts):
        again, way, kind, n = job
        if got[job] != RIGHT[kind]:
            print(json.dumps({"round": again + 1, "way": way, "kind": kind, "asked": CASES[kind][n][-2], "answer": text}, ensure_ascii=False))
    print("\n" + "\n".join(verdict(got)), dict(collections.Counter(str(one) for said in got.values() for one in said)))


if __name__ == "__main__":
    main()
