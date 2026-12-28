#!/usr/bin/env python3
"""They speak into its story and want one thing first. Does the talk answer with a question to them, though the rest of the story comes right behind its words?

    asks_and_goes_on.py dry | asks_and_goes_on.py      as `tell_on.py`; 40 lines, asked twice, 80 calls one at a time

"What should we call him?", and on it went with the story (the lamp, 29 Dec 4:58, #13080). The talk is told that the rest follows by itself and that its answer "ends as a statement" (`rest.rs`,
`FOLLOWS`, taken from the file). The rest is put behind it whatever it writes. A question of the lamp's is known by its last words, as `lately.rs` does it: they end with "?".

- `known`   24 lines of the two older counts that want something done or answered first
- `new`     16 lines that leave something open, where a person might ask back

**What follows, set before any call.** Of 80:
 - at most 2 end with a question → it was one of its rare ones: nothing is built, and I say so
 - 3 or more, and most of them ask something that only they can answer → the rest stays for their next line behind a question, as it does already where one waits for their yes
 - 3 or more, and most of them don't wait for a word ("Now, where was I?", "Better?") → by the "?" alone the story would stop for nothing: then it isn't built that way
Each question is printed: the lamp's words, to lines that are made up."""
import collections
import json
import re
import sys

import tell_on as T
import tell_on_to_the_end as E

S, HERE = T.S, T.Q.HERE
RUST = (HERE.parents[2] / "crates/mind/src/rest.rs").read_text(encoding="utf-8")
FOLLOWS = re.sub(r"\\\n\s*", "", re.search(r'const FOLLOWS: &str = "(.*?)";', RUST, re.S)[1])
NEW = [(0, "Give the bear a friend."), (0, "The bear needs a name."), (0, "Can the scarf have a colour?"), (0, "Make it a girl bear."), (1, "Say it more simply, I'm tired."), (1, "Compare it with something."), (2, "I haven't got clay shards."), (2, "My plant is quite big."),
       (3, "Is there a film about that?"), (3, "Put my name in it somehow."), (0, "Let me pick what happens."), (0, "Can it be scarier?"), (2, "Which soil, for this one here?"), (3, "Change the light so it fits."), (0, "My daughter's listening too now."), (1, "Remind me to look at the sea tomorrow.")]


def lines():
    for words in T.WANT[12:]:
        of = {"Is that a brown bear?": 0, "How wide did you say?": 2, "What are shards?": 2, "Which side is that, sorry?": 1, "Were they tall?": 3}.get(words, T.WANT.index(words) % 4)
        yield "known", T.STORIES[of], words
    for of, words in E.WANT[12:]:
        yield "known", E.STORIES[of], words
    for of, words in NEW:
        yield "new", T.STORIES[of], words


def told(story, words):
    about, heard, _ = story
    first = T.every.kept()["first"]
    ask = T.every.with_line(first, words)
    note = f"(For you to know: your answer to {S.quoted(about)}, begun 20 s ago, was cut off as you were speaking. They heard: {S.quoted(heard)} {FOLLOWS})"
    return [*ask[:-1], {"role": "user", "content": note}, ask[-1]], first["tools"]


def to_the_end(lane, messages, tools):
    """All it says to them, over its calls, as the program goes on asking. None if one came too late."""
    words = []
    for _ in range(3):
        answer = lane.ask(messages, tools)
        if answer is None:
            return None
        said, calls = answer
        words.append(said or "")
        if not calls:
            break
        n = len(words)
        messages = [*messages, {"role": "assistant", "content": said or None, "tool_calls": [{"id": f"c{n}{at}", "type": "function", "function": {"name": name, "arguments": json.dumps(given)}} for at, (name, given) in enumerate(calls)]}]
        messages += [{"role": "tool", "tool_call_id": f"c{n}{at}", "content": json.dumps(E.BROUGHT.get(name, {"ok": True, "state": "done"}))} for at, (name, _) in enumerate(calls)]
    return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]", "", " ".join(words))).strip()


def main():
    each = list(lines())
    assert "ends as a statement" in FOLLOWS and "\\" not in FOLLOWS, FOLLOWS
    if sys.argv[1:] == ["dry"]:
        return print(told(*each[24][1:])[0][-2:], collections.Counter(one[0] for one in each))
    lane, count, asks = T.every.Lane(), collections.defaultdict(lambda: [0, 0, 0]), []
    for turn in (1, 2):
        for of, story, words in each:
            said = to_the_end(lane, *told(story, words))
            if said is None:
                continue
            row = count[of]
            row[0] += 1
            row[1] += "?" in said
            row[2] += said.endswith("?")
            if "?" in said:
                asks.append((of, words, said))
    print("| lines | answers | with a question in them | **ending with one** |\n|---|---:|---:|---:|")
    for of, (played, within, ends) in count.items():
        print(f"| {of} | {played} | {within} | {ends} |")
    print()
    for of, words, said in asks:
        print(f"{'ENDS' if said.endswith('?') else 'in it'} | {of} | {words} | {said[-220:]}")
    print("\n", dict(lane.used))


if __name__ == "__main__":
    main()
