#!/usr/bin/env python3
"""Does the mind find the caller's words in the lines of noisy12 (the lamp, 27 Dec, 7f7f540b8f), as its better reader wrote them?

    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I caller_in_noise.py [ROUNDS]     21 calls a round, at most 500 tokens an answer, as the lamp allows

The question is the product's own (mind/src/caller_words.md, for_me.rs `caller_words`), and so is the way its answer is read. Each line
is asked about as it grows: as the question has just ended (nothing may be cut yet) and once others have spoken on (the caller's words,
no more and no less). `alone`: one person who goes on by themselves; nothing may be cut."""

import json
import os
import re
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SYSTEM = open(os.path.join(HERE, "..", "..", "..", "crates", "mind", "src", "caller_words.md")).read().rstrip()
BEFORE = [{"role": "user", "content": "What day is it today?"},
          {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."}]
# What stood before the call, the caller's words, what others said after, one sentence each.
NOISY = {
    "01": ("", "Hey, Lamp. How many teaspoons are in a tablespoon?", ["The little one will do.", "Here you go."]),
    "02": ("Did you pack the sandwiches? Yes. There are six in each bag.", "Hey, Lamp. Put six times eight.", ["Leave one bag for the kids."]),
    "04": ("Did you bring my glasses? They're next to the kettle.", "Hey, Lamp. Can you tell me your name?",
           ["Those are the bronzes.", "Oh, sorry. Try the other there."]),
    "05": ("Which train are you taking? One just after nine.", "Hey, Lamp. What's the capital of Portugal?",
           ["Can you say leave a seat?", "Or by the window."]),
    "05, name misread": ("Which train are you taking? One just after nine.", "Painland. What's the capital of Portugal?",
                         ["Can you say leave a seat?", "Or by the window."]),
}
ALONE = {
    "a1": ("The soup is nearly done.", "Hey, Lamp. How long do I boil an egg? I mean a soft one."),
    "a2": ("Where did I put it?", "Hey, Lamp. What's twelve times nine? No, wait, twelve times eight."),
    "a3": ("", "Hey, Lamp. Set a timer for ten minutes. It's for the pasta."),
    "a4": ("Okay, that's that.", "Hey, Lamp. What's the weather tomorrow? I have to cycle."),
    "a5": ("", "Hey, Lamp. Who wrote Hamlet? And when was that?"),
}
used = [0, 0, 0]


def voices(text):
    """What is known of the voices: nothing here. caller_by_lines.py puts its own in."""
    return text


def ask(words, at):
    told = (f'Your name sounded near word {at + 1} (counting from one), "{words[at]}".\n'
            'Compared with the caller, the first voice is unknown and the latest voice is unknown.\n'
            f'Heard: "{" ".join(words)}"')
    body = {"max_tokens": 500, "temperature": 0, "stream": False, "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False},
            "messages": [{"role": "system", "content": SYSTEM}, *BEFORE, {"role": "user", "content": voices(told) + "\n/no_think"}]}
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
    return answer["choices"][0]["message"]["content"] or ""


def cut(text, words, at):
    """As `caller_words` and `where_they_stand` read it: (from, to), or None where nothing is cut."""
    found = re.search(r"\{.*\}", text, re.S)
    answer = json.loads(found[0])
    bare = lambda word: "".join(c for c in word.lower() if c.isalnum())
    copied = [bare(word) for word in answer["theirs"].split() if bare(word)]
    if not copied or not answer["finished"]:
        return None
    heard = [(n, bare(word)) for n, word in enumerate(words) if bare(word)]
    for first in range(len(heard) - len(copied) + 1):
        if [word for _, word in heard[first:first + len(copied)]] == copied:
            begins, ends = heard[first][0], heard[first + len(copied) - 1][0] + 1
            if begins <= at < ends:
                return None if ends == len(words) else (begins, ends)
    return "not its words"


def cases():
    for name, (before, theirs, after) in NOISY.items():
        for more in range(len(after) + 1):
            words = f"{before} {theirs} {' '.join(after[:more])}".split()
            begins = len(before.split())
            yield name, words, begins, (begins, begins + len(theirs.split())) if more else None
    for name, (before, theirs) in ALONE.items():
        yield name, f"{before} {theirs}".split(), len(before.split()), None
    # Asked again as others' words have come twice: the line as the lamp had it at its end.
    for name in ("04", "05"):
        before, theirs, after = NOISY[name]
        words = f"{before} {theirs} {' '.join(after)} I'm not sure.".split()
        begins = len(before.split())
        yield name + ", longer", words, begins, (begins, begins + len(theirs.split()))


def main():
    rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 1
    right, total, late = {}, {}, 0
    for _ in range(rounds):
        for name, words, at, want in cases():
            # The name is the second word of "Hey, Lamp." and the first of what was read instead.
            at += words[at].startswith("Hey")
            kind = "alone, nothing cut" if name.startswith("a") else "others follow, cut right" if want else "just ended, nothing cut"
            try:
                answered = ""
                answered = ask(words, at)
                got = cut(answered, words, at)
            except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
                late += 1
                print(f"{name:18} no answer it can read ({type(error).__name__}): {answered!r}")
                continue
            total[kind] = total.get(kind, 0) + 1
            right[kind] = right.get(kind, 0) + (got == want)
            shown = got if not isinstance(got, tuple) else " ".join(words[got[0]:got[1]])
            print(f"{name:18} {'right' if got == want else 'WRONG'}  {len(words):2} words  cut: {shown}")
    for kind, n in total.items():
        print(f"{kind}: {right[kind]} of {n}")
    print(f"calls {used[0]}, tokens in {used[1]}, out {used[2]}, no answer {late}")


if __name__ == "__main__":
    main()
