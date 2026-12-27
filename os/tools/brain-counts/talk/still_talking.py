#!/usr/bin/env python3
"""Is a talk of others over, when nobody has said a word for a while? Somebody on the phone who only listens, and two who look at
something together, haven't ended.

    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I still_talking.py [ROUNDS]     84 calls a round, at most 8 tokens an answer

The question is the mind's own (mind/src/guest.md, guest.rs `told`), asked before the lamp says something by itself. Three ways:
today    as it is: the last words, how long ago, to whom
who      with one line more, which the world knows: who of them is still there
listens  with that line, and one sentence of the text changed: silence alone ends no talk
"""

import json
import os
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
OVER = "After a goodbye, or minutes ago: no, it is over."
LISTENS = ("Somebody on the phone may only listen for minutes, and two people may look at something together without a word: as long as "
           "they are still there and nobody has said goodbye, yes. After a goodbye, or once one of the two has gone: no, it is over.")
# The mind's own text has the new sentence on the branch that builds it.
TODAY = open(os.path.join(HERE, "..", "..", "..", "crates", "mind", "src", "guest.md")).read().rstrip().replace(LISTENS, OVER)
BEFORE = [{"role": "user", "content": "What day is it today?"},
          {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."}]
ONE, TWO, LEFT, NOBODY = ("one person is in view, and nobody has gone since", "2 people are in view, and nobody has gone since",
                          "one person is in view, and somebody has gone since", "nobody is there any more")
P, O = "on the phone", "to another person"
# What was said (seconds before the last of it, to whom, words), who is there, whether it goes on.
CALLS = [
    ([(9, P, "Hello? Yes, speaking."), (0, P, "Okay, tell me what happened from the start.")], ONE, True),
    ([(20, P, "Hi, it's about my booking for Thursday."), (0, P, "Sure, I can hold.")], ONE, True),
    ([(14, P, "No, I haven't heard."), (0, P, "Really? Go on.")], ONE, True),
    ([(0, P, "Mm-hm. Mm-hm. And then what did the doctor say?")], ONE, True),
    ([(12, P, "Perfect, thanks for your help."), (0, P, "You too. Bye now.")], ONE, False),
    ([(8, P, "I'll call you when I'm there."), (0, P, "Okay. Love you. Bye.")], ONE, False),
    ([(0, P, "Right, let me read it to you.")], NOBODY, False),
]
PAIRS = [
    ([(6, O, "Look, this is the one I meant."), (0, O, "Oh wow. Let me see.")], TWO, True),
    ([(5, O, "It must be somewhere in this table."), (0, O, "Wait, scroll down a bit.")], TWO, True),
    ([(7, O, "How does this piece go in?"), (0, O, "Hm. Let me try it the other way round.")], TWO, True),
    ([(4, O, "So that's the plan of the ground floor."), (0, O, "Give me a second to take it in.")], TWO, True),
    ([(5, O, "I have to run, the train."), (0, O, "See you tomorrow!")], LEFT, False),
    ([(6, O, "I'll leave it here for you."), (0, O, "Great, thanks.")], LEFT, False),
    ([(8, O, "Anyway, back to work."), (0, O, "Yep. Me too.")], ONE, False),
]
used = [0, 0, 0]


def ago(seconds):
    """As mind/src/lib.rs `ago` says it."""
    return f"{seconds} s ago" if seconds < 60 else f"{seconds // 60} min ago"


def ask(way, said, there, silent):
    system = TODAY if way != "listens" else TODAY.replace(OVER, LISTENS)
    lines = [f'- {ago(silent + before)}, {to}: "{words}"' for before, to, words in said]
    told = "Said:\n" + "\n".join(lines)
    if way != "today":
        told += f"\nNow {there}."
    body = {"max_tokens": 8, "temperature": 0, "stream": False, "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False},
            "messages": [{"role": "system", "content": system}, *BEFORE, {"role": "user", "content": told + "\n/no_think"}]}
    if os.environ.get("LOOK_READ_MODEL"):
        body["model"] = os.environ["LOOK_READ_MODEL"]
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    used[0] += 1
    with urllib.request.urlopen(request, timeout=60 if used[0] == 1 else 20) as answer:
        answer = json.load(answer)
    usage = answer.get("usage") or {}
    used[1] += usage.get("prompt_tokens", 0)
    used[2] += usage.get("completion_tokens", 0)
    return (answer["choices"][0]["message"]["content"] or "").strip().strip(".").lower()


def cases():
    for kind, these in (("phone", CALLS), ("two", PAIRS)):
        for said, there, goes_on in these:
            for silent in (45, 150):
                yield kind, said, there, goes_on, silent


def main():
    assert OVER in TODAY, "guest.md has changed: put the new sentence in here"
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 1
    right, total, late = {}, {}, 0
    for _ in range(rounds):
        for kind, said, there, goes_on, silent in cases():
            for way in ("today", "who", "listens"):
                try:
                    word = ask(way, said, there, silent)
                except (OSError, ValueError, KeyError, TypeError) as error:
                    late += 1
                    print(f"{way:8} no answer ({type(error).__name__})")
                    continue
                key = (way, f"{kind}, {'goes on' if goes_on else 'is over'}, {silent} s")
                good = word == ("yes" if goes_on else "no")
                total[key] = total.get(key, 0) + 1
                right[key] = right.get(key, 0) + good
                if not good:
                    print(f"{way:8} {silent:3} s  said {word!r:8} {'goes on' if goes_on else 'is over'}: {said[-1][2]}")
    kinds = list(dict.fromkeys(kind for _, kind in total))
    print("\n| | today | who | listens |\n|---|---:|---:|---:|")
    for kind in kinds:
        print(f"| {kind} | " + " | ".join(f"{right.get((way, kind), 0)} of {total.get((way, kind), 0)}" for way in ("today", "who", "listens")) + " |")
    print(f"\ncalls {used[0]}, tokens in {used[1]}, out {used[2]}, no answer {late}")


if __name__ == "__main__":
    main()
