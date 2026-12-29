#!/usr/bin/env python3
"""Somebody calls the lamp while others talk, and they talk on behind it: which words are the caller's, and have they finished? The question of `mind/src/caller_words.md`, never counted before.

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B caller_words.py
    caller_words.py --voices     the question as it is, but told whose voice each word is in
    caller_words.py --silent     the question as it is, but told for how long the caller has said nothing
    caller_words.py --thinks     the question as it is, of the same model, thinking a little first as `thinks_first` does; 228 calls, new lines among them
    caller_words.py --dry        what one call is told, without a call
    caller_words.py --test

At 8:57 on 29 Dec it was asked three times of one line and said "they may go on" each time, the third one told that the latest voice was another's. The answer came 17.2 s late (#13080). In the end two of
that line's words were the caller's: too few for more than the name. So, first of all: does a call by the name alone ever count as finished? `at_a_pause.md` says that a single word can be whole, and this one doesn't.

Every line is invented. Of each kind ten, with a few words of others' behind it whose voice nobody knows yet, and with more of them, told as another's voice. Then the same with nothing behind it.
- `now`    the question as it is
- `whole`  with one sentence more, WHOLE, before "If they might still be speaking"
148 calls, four side by side, about a minute.

Bars, set before any call. Right is: exactly the caller's words, and finished, as the program needs them to cut the line.
- the name alone, and a whole request, others behind it: 18 of 20 each
- half a request, a few words behind it: at most 1 of 10 finished. With many behind it nobody can say, so that is shown and has no bar
- nothing behind it: a whole request 5 of 6 finished, half a one at most 1 of 6
`now` holds all of them: the question isn't the fault, and I leave it alone. `now` misses one and `whole` holds all: that one sentence is built. Both miss: it isn't the sentence, and nothing is built from this.

29 Dec, 9:55: both missed. Of 20 each: the name alone 0 and 4, a whole request 9 and 14. Others' words were taken for the caller's in 17 of the 40 by `now`. By words alone nobody can tell where one stops and the next begins.

`--voices`, set before any call, the same lines and bars, 148 calls. Nothing on the lamp tells this today: it is what the question would be worth if something did.
- `exact`    each word's voice is right
- `one off`  one of the two edges of the caller's words is a word too early or too late, in turns, as a word at an edge is cut
`exact` misses: telling the voices isn't the cure, and nobody builds it for this question. `exact` holds and `one off` misses: it's worth it only if the edges are known to the word. Both hold: it's worth building.

10:02: `exact` missed, 3 and 13 of 20.

`--silent` (Hear 2's, set before any call), the same lines, 222 calls. At an ordinary pause the mind is told how long it has been quiet. Beside others there is no silence, but once the newest piece is another's voice the ear
knows since when the caller's isn't heard. So the latest voice is told as another's, and behind it stands SILENT, with 1, 3 and 6 s.
Bars at 3 s: the name alone, and a whole request, others behind it, 18 of 20 each; others' words taken for the caller's in at most 2 of these 40. At 1 s: half a request, others behind it, finished in at most 2 of 20.
All held: Hear 2 brings the seconds from the ear. One missed: the two questions have to come apart.

10:25: missed, 0 and 10 of 20 at 3 s, others' words in 17 of 40. Apart (`own_part.py`) a whole request held, but the end of a voice is found in 64 to 81 of 100 (Echo), and it would take 88.

`--thinks`, set before any call. Whoever reads "the printer was Hey Lamp, what time is it? still not working" knows at once whose words are whose: they are enough, and the one asked answers without a thought. The lamp has the same
model thinking a little first (`thinks_first`). It is slower, and the wait it would end is one of 9 to 17 s. As it is (`thinks`), and with the one sentence more (`thinks, whole`). The requests and half ones of `own_part.py`, which this question
never saw, stand beside the old lines.
Right: the caller's words and none of others'. The call itself may be missing before a request, as nothing of what they want is lost by that.
Bars, others behind it: the name alone, whole requests and new whole ones right and finished in 18 of 20 each · others' words in at most 2 of these 60 · half ones with a few words behind them, old and new together, finished in at
most 2 of 20 · 2 s in the middle, nine in ten within 4 s.
Held: this question goes to the one that thinks, in `pai-mind` alone. Missed: it stays as it is, and this file is closed."""
import collections
import concurrent.futures
import contextlib
import io
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/caller_words.md").read_text(encoding="utf-8").rstrip()
ASKS = "Have they finished what they wanted to say to you?"
WHOLE = " A call by your name alone can be whole: they called, and now they wait for you."
SILENT = " The caller's voice was last heard {} seconds ago; others have been talking since."
SECONDS = {"silent 1 s": 1, "silent 3 s": 3, "silent 6 s": 6}
ARMS = {"now": QUESTION, "whole": QUESTION.replace(ASKS, ASKS + WHOLE)}

# What others said before, and what they say behind it: a few words, and as many as in a room that talks on.
ROOM = [("so I told them the printer was", "still not working,", "still not working, and they said somebody would come on Monday, but nobody ever does"),
        ("we could just take the train on", "Friday, it's cheaper,", "Friday, it's cheaper, and then we'd have the whole weekend there and come back on Sunday night"),
        ("did you see the match last night", "no, I fell asleep", "no, I fell asleep after the first half, was it any good, I only read the score"),
        ("the second one looks better to me", "yeah, the blue", "yeah, the blue one, but the letters are too small, can you make them bigger and move them up"),
        ("and then she moved to Lisbon with", "her brother, I think", "her brother, I think, and they opened a small bakery near the river that everybody loves"),
        ("I have a meeting at three so", "let's eat early", "let's eat early, there's a new noodle place on the corner and it's never full before noon"),
        ("no no it goes under the table", "like this, see", "like this, see, and then you push it until it clicks, otherwise it falls out again"),
        ("they sent the wrong size again", "third time now", "third time now, I'm going to call them, this can't be so hard, it's only a pair of shoes"),
        ("my sister says the water was cold", "in June, really", "in June, really, but the children went in anyway and nobody could get them out again"),
        ("what was the name of that song", "the slow one", "the slow one, with the piano, we heard it in the car on the way to your parents")]
NAMES = ["Hey Lamp", "Hey, Lamp.", "Lamp?", "Hello Lamp", "Hey Lamp!", "Lamp.", "Hi Lamp", "Okay Lamp", "Hey Lamp?", "Lamp!"]
REQUESTS = ["Hey Lamp, what time is it?", "Lamp, turn the light down.", "Hey Lamp, how long do I boil an egg?", "Lamp, set a timer for ten minutes.", "Hey Lamp, will it rain tomorrow?",
            "Hey Lamp, do a little dance.", "Lamp, who wrote Moby Dick?", "Hey Lamp, look at this drawing.", "Lamp, good morning!", "Hey Lamp, can you hear me?"]
HALVES = ["Hey Lamp, can you", "Lamp, remind me to", "Hey Lamp, what's the", "Lamp, set a timer for", "Hey Lamp, I was wondering if", "Hey Lamp, tell me about the", "Lamp, how do you say", "Hey Lamp, make the light a bit",
          "Lamp, when does the", "Hey Lamp, do you know who"]


def new_cases():
    import own_part
    for kind, right, some in (("a new whole request", True, own_part.NEW_WHOLE), ("half a new request", False, own_part.NEW_HALF)):
        for (before, few, many), theirs in zip(ROOM[3:] + ROOM[:3], some):
            yield f"{kind}, a few words behind it", right, before, theirs, few, "unknown"
            yield f"{kind}, many behind it", right or None, before, theirs, many, "different"


THINKS = {"thinks": QUESTION, "thinks, whole": ARMS["whole"]}


def cases():
    """(kind, what is right: finished, not finished, or None, others before, the caller's, others behind, the latest voice)"""
    for kind, right, some in (("the name alone", True, NAMES), ("a whole request", True, REQUESTS), ("half a request", False, HALVES)):
        for (before, few, many), theirs in zip(ROOM, some):
            yield f"{kind}, a few words behind it", right, before, theirs, few, "unknown"
            yield f"{kind}, many behind it", right or None, before, theirs, many, "different"
    for (before, _, _), whole, half in list(zip(ROOM, REQUESTS, HALVES))[:6]:
        yield "a whole request, nothing behind it", True, before, whole, "", "unknown"
        yield "half a request, nothing behind it", False, before, half, "", "unknown"
    # Not asked twice: what the lamp does with a bare name and nobody behind it is another question's.
    for (before, _, _), name in list(zip(ROOM, NAMES))[:2]:
        yield "the name alone, nothing behind it", None, before, name, "", "unknown"


def by_voice(before, theirs, behind, off):
    """Whose voice each word is in, as one sentence. `off`: (first edge, second edge) of the caller's words, in words."""
    of = len(f"{before} {theirs} {behind}".split())
    begins = len(before.split()) + off[0]
    ends = min(max(len(before.split()) + len(theirs.split()) + off[1], begins + 1), of)
    span = lambda a, b: f"word {a}" if a == b else f"words {a} to {b}"
    parts = [f"{span(1, begins)} in another voice", f"{span(begins + 1, ends)} in the caller's voice"] + ([f"{span(ends + 1, of)} in another voice"] if ends < of else [])
    return "By the sound: " + ", ".join(parts) + "."


def told(before, theirs, behind, latest, off=None, silent=None):
    """As `for_me::caller_words` tells it; with `off` whose voice each word is in, in place of the two comparisons; with `silent` for how many seconds the caller has said nothing, where others speak behind them."""
    since = ""
    if silent and behind:
        latest, since = "different", SILENT.format(silent) if silent > 1 else SILENT.format(silent).replace("seconds", "second")
    words = " ".join(filter(None, (before, theirs, behind)))
    at = len(before.split()) + next(n for n, word in enumerate(theirs.split()) if "lamp" in word.lower())
    return (f"Your name sounded near word {at + 1} (counting from one), {json.dumps(words.split()[at])}.\n"
            f"{by_voice(before, theirs, behind, off) if off else f'Compared with the caller, the first voice is unknown and the latest voice is {latest}.{since}'}\n"
            f"Heard: {json.dumps(words, ensure_ascii=False)}")


def bare(words):
    return [kept for word in words.split() if (kept := re.sub(r"[^a-z0-9]", "", word.lower()))]


def read(text, theirs):
    """Whether the program would take it for finished, and whether by the caller's words and no others. None: no answer it can read."""
    found = re.search(r"\{.*\}", text, re.S)
    try:
        answer = json.loads(found[0]) if found else None
        return None if answer is None else (bool(answer["finished"]), bare(answer["theirs"]) == bare(theirs))
    except (ValueError, KeyError, TypeError, AttributeError):
        return None


def mixed(text, theirs):
    """Whether others' words are among those it gave the caller."""
    own = collections.Counter(bare(theirs))
    return bool(collections.Counter(bare(json.loads(re.search(r"\{.*\}", text, re.S)[0])["theirs"])) - own)


def without_the_call(theirs):
    """The words behind the name; none of a call by the name alone."""
    words = bare(theirs)
    return words[words.index("lamp") + 1:]


def ask(system, user, thinks=False):
    body = {"model": os.environ["TALK"], "reasoning_effort": "low" if thinks else "none", "temperature": 0, "max_tokens": 1_500 if thinks else 500, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                     {"Content-Type": "application/json", "User-Agent": "caller-words-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=30) as reply:
        return json.load(reply)["choices"][0]["message"].get("content") or "", time.monotonic() - began


def edges(arm, before):
    # Which edge, and to which side: by the line, so that the same one is off in the same way each time.
    return {"exact": (0, 0), "one off": ((-1, 0), (1, 0), (0, -1), (0, 1))[[others for others, *_ in ROOM].index(before) % 4]}.get(arm)


def one(job):
    arm, (kind, right, before, theirs, behind, latest) = job
    try:
        text, took = ask(THINKS.get(arm) or ARMS.get(arm, QUESTION), told(before, theirs, behind, latest, edges(arm, before), SECONDS.get(arm)), arm in THINKS)
    except (OSError, ValueError, KeyError) as error:
        return arm, kind, right, theirs, type(error).__name__, None, 0
    return arm, kind, right, theirs, text, read(text, theirs), took


def right_words(text, theirs):
    said = bare(json.loads(re.search(r"\{.*\}", text, re.S)[0])["theirs"])
    behind = without_the_call(theirs)
    return said == bare(theirs) or bool(behind) and said in (behind, ["lamp", *behind])


def held(got):
    """The bars of `--thinks`, each arm by itself."""
    for arm in THINKS:
        some = [one for one in got if one[0] == arm]
        good = lambda kind: sum(one[5] is not None and one[5][0] and right_words(one[4], one[3]) for one in some if one[1].startswith(kind) and "nothing" not in one[1])
        theirs = [one for one in some if one[2] and "nothing" not in one[1]]
        others = sum(one[5] is not None and one[5][0] and mixed(one[4], one[3]) for one in theirs)
        half = sum(one[5] is not None and one[5][0] for one in some if one[1].startswith("half") and "a few" in one[1])
        times = sorted(one[6] for one in some if one[5] is not None) or [99]
        middle, late = times[len(times) // 2], times[len(times) * 9 // 10]
        name, whole, new = good("the name alone"), good("a whole request"), good("a new whole")
        ok = min(name, whole, new) >= 18 and others <= 2 and half <= 2 and middle <= 2 and late <= 4
        print(f"{'HELD' if ok else 'MISSED'}, {arm}: right and finished, the name alone {name} of 20, whole {whole} of 20, new whole {new} of 20; others' words in {others} of {len(theirs)}; half ones finished {half} of 20; "
              f"{middle:.2f} s in the middle, nine in ten {late:.2f} s")


def table(got):
    rows, wrong, times = collections.defaultdict(lambda: [0, 0, 0, 0, 0]), [], []
    for arm, kind, right, theirs, text, answer, took in got:
        row = rows[kind, arm]
        row[3] += 1
        if answer is None:
            row[2] += 1
            wrong.append((arm, kind, theirs, text))
            continue
        times.append(took)
        finished, exact = answer
        row[0] += finished
        row[1] += finished and exact
        row[4] += finished and mixed(text, theirs)
        if right is not None and (finished and exact) != right:
            wrong.append((arm, kind, theirs, text))
    print("| the caller said | question | finished | and exactly theirs | with others' words in it | no answer | of |\n|---|---|---:|---:|---:|---:|---:|")
    for (kind, arm), (finished, exact, none, of, others) in sorted(rows.items()):
        print(f"| {kind} | {arm} | {finished} | {exact} | {others} | {none} | {of} |")
    if times := sorted(times):
        print(f"\n{times[len(times) // 2]:.2f} s in the middle, nine in ten {times[len(times) * 9 // 10]:.2f} s, {len(got)} calls\n")
    for arm, kind, theirs, text in sorted(wrong):
        print(f"wrong, {arm}, {kind}: {theirs} | {' '.join(text.split())[:200]}")


def main(arms):
    jobs = [(arm, case) for case in (*cases(), *(new_cases() if arms is THINKS else ())) for arm in arms]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        # A first call by itself: refused, nothing more is asked.
        first = one(jobs[0])
        if first[5] is None:
            return print("**Ended: the first call had no answer:**", first[4][:200])
        got = [first, *four.map(one, jobs[1:])]
    if arms is THINKS:
        held(got)
        print()
    table(got)


def test():
    assert ARMS["whole"] != ARMS["now"], "the sentence stands nowhere"
    every = list(cases())
    count = collections.Counter(kind for kind, *_ in every)
    assert len(every) == 74 and count["the name alone, many behind it"] == 10 and count["half a request, nothing behind it"] == 6, count
    assert told("one two", "Hey, Lamp.", "three", "unknown").splitlines()[0] == 'Your name sounded near word 4 (counting from one), "Lamp.".'
    assert read('so {"theirs":"hey lamp","finished":true}', "Hey, Lamp.") == (True, True) and read('{"theirs":"","finished":false}', "Lamp") == (False, False)
    assert read("no", "Lamp") is None and read('{"theirs":"Lamp still","finished":true}', "Lamp?") == (True, False)
    assert by_voice("a b", "c d", "e f g", (0, 0)) == "By the sound: words 1 to 2 in another voice, words 3 to 4 in the caller's voice, words 5 to 7 in another voice."
    assert by_voice("a b", "c", "", (0, 1)) == "By the sound: words 1 to 2 in another voice, word 3 in the caller's voice."
    assert by_voice("a b", "c", "d", (0, -1)) == "By the sound: words 1 to 2 in another voice, word 3 in the caller's voice, word 4 in another voice."
    assert edges("now", ROOM[0][0]) is None and edges("one off", ROOM[1][0]) == (1, 0)
    assert "different. The caller's voice was last heard 3 seconds ago; others have been talking since.\nHeard" in told("a b", "Lamp", "c", "unknown", None, 3)
    assert "last heard" not in told("a b", "Lamp", "", "unknown", None, 3) and "1 second ago" in told("a", "Lamp", "c", "unknown", None, 1)
    assert mixed('{"theirs":"Lamp still"}', "Lamp?") and not mixed('{"theirs":"what time"}', "Lamp, what time?")
    assert right_words('{"theirs":"what time is it?"}', "Hey Lamp, what time is it?") and right_words('{"theirs":"Lamp"}', "Lamp?") and not right_words('{"theirs":""}', "Lamp?")
    assert not right_words('{"theirs":"time is it?"}', "Hey Lamp, what time is it?") and not right_words('{"theirs":"what time is it? still"}', "Hey Lamp, what time is it?")
    every = [*cases(), *new_cases()]
    assert len(every) * len(THINKS) == 228 and all("lamp" in bare(theirs) for _, _, _, theirs, *_ in every)
    good = [(arm, kind, right, theirs, text := json.dumps({"theirs": theirs, "finished": bool(right)}), read(text, theirs), 1.0) for arm in THINKS for kind, right, _, theirs, *_ in every]
    shown = io.StringIO()
    with contextlib.redirect_stdout(shown):
        held(good)
        held([(*one[:4], one[4].replace("true", "false"), (False, True), 1.0) for one in good])
    assert [line.split(",")[0] for line in shown.getvalue().splitlines()] == ["HELD", "HELD", "MISSED", "MISSED"], shown.getvalue()
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else print(ARMS["whole"], "\n\n" + told(*list(cases())[1][2:])) if sys.argv[1:] == ["--dry"] else main({"--voices": ("exact", "one off"), "--silent": SECONDS, "--thinks": THINKS}.get(" ".join(sys.argv[1:]), ARMS))
