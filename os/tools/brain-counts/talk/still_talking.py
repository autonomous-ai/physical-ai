#!/usr/bin/env python3
"""Is a talk of others over, when nobody has said a word for a while? Somebody on the phone who only listens, and two who look at
something together, haven't ended.

    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I still_talking.py [ROUNDS]     84 calls a round, at most 8 tokens an answer
    ... still_talking.py fresh [ROUNDS]     80 calls a round: twenty talks of two that the first count (27 Dec, 18:36) hasn't seen,
                                            silent for 60 and 200 s, `today` and `listens` alone. Bar, before any run: goes on 18 of 20
                                            a round and at least 3 more than today; is over no more than 1 of 20 below today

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
FRESH = [
    ([(5, O, "Here, page twelve."), (0, O, "Wait, I'm still reading.")], TWO, True),
    ([(6, O, "That's the one with the crooked roof."), (0, O, "Where? Ah, there.")], TWO, True),
    ([(4, O, "Shuffle them first."), (0, O, "Okay. Your turn.")], TWO, True),
    ([(7, O, "Does the red wire go left?"), (0, O, "Let me look at the drawing.")], TWO, True),
    ([(5, O, "I think this photo is from the summer."), (0, O, "Look at your hair!")], TWO, True),
    ([(6, O, "Which of the two do you like better?"), (0, O, "I have to think about that.")], TWO, True),
    ([(3, O, "There's a mistake somewhere in this column."), (0, O, "I'll check it from the top.")], TWO, True),
    ([(8, O, "Hold it like this."), (0, O, "Like that?")], TWO, True),
    ([(5, O, "Watch what it does now."), (0, O, "Shh, it's starting.")], TWO, True),
    ([(6, O, "Two more pieces and it's done."), (0, O, "Don't tell me where they go.")], TWO, True),
    ([(6, O, "I'm off, then."), (0, O, "Take care, say hello to Ben.")], LEFT, False),
    ([(4, O, "Your taxi is here."), (0, O, "Coming!")], LEFT, False),
    ([(5, O, "I'll get us some lunch."), (0, O, "Great, no onions for me.")], LEFT, False),
    ([(7, O, "Thanks for the coffee."), (0, O, "Any time.")], LEFT, False),
    ([(5, O, "So we're agreed."), (0, O, "Yes. Good, that's settled.")], TWO, False),
    ([(6, O, "All right, I'll let you work."), (0, O, "Thanks, talk to you later.")], TWO, False),
    ([(4, O, "I need an hour of quiet now."), (0, O, "Sure, I've got plenty to do, too.")], TWO, False),
    ([(5, O, "That was the last one."), (0, O, "Finally. Done for today.")], TWO, False),
    ([(6, O, "Goodnight, I'm going up."), (0, O, "Night.")], LEFT, False),
    ([(5, O, "Forget it, it doesn't matter."), (0, O, "Fine.")], TWO, False),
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


def cases(fresh=False):
    for kind, these in ((("two, fresh", FRESH),) if fresh else (("phone", CALLS), ("two", PAIRS))):
        for said, there, goes_on in these:
            for silent in ((60, 200) if fresh else (45, 150)):
                yield kind, said, there, goes_on, silent


def main():
    assert OVER in TODAY, "guest.md has changed: put the new sentence in here"
    fresh = sys.argv[1:2] == ["fresh"]
    rounds = int((sys.argv[2:] if fresh else sys.argv[1:] or ["1"])[0]) if len(sys.argv) > (2 if fresh else 1) else 1
    ways = ("today", "listens") if fresh else ("today", "who", "listens")
    right, total, late = {}, {}, 0
    for _ in range(rounds):
        for kind, said, there, goes_on, silent in cases(fresh):
            for way in ways:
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
    print("\n| | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
    for kind in kinds:
        print(f"| {kind} | " + " | ".join(f"{right.get((way, kind), 0)} of {total.get((way, kind), 0)}" for way in ways) + " |")
    print(f"\ncalls {used[0]}, tokens in {used[1]}, out {used[2]}, no answer {late}")


if __name__ == "__main__":
    main()
