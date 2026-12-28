#!/usr/bin/env python3
"""An answer was cut minutes ago and other things were said since. Does the talk by itself tell on where they come back to it, and leave its old words where they don't?

    python3 -B old_rests.py                asks nobody: the cases, and one question as it goes out
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B old_rests.py OUT.jsonl

Today a small question picks such a rest (`mind/src/rest_later.md`), and the program says it word for word as it once stood. On the lamp (28 Dec, 06:06) "go ahead", with
the volume set to eighty since, brought "back to full volume" from five and a half minutes before. A second question, whether the words are still right, missed its bar twice
(`27dec/core-loop-m2/1920-2160`, `1932-2191`). But the talk is told every cut answer anyway: `you said: "…" (cut short, and they did not hear: "…")`. So here there is no
small question and nothing said by the program: the whole question the talk really asked in a play (`asks.json.gz`), its opening, its functions and its day, with these lines
in its list, from somebody it can't see, as the mind writes them, and the talk answers.
`old_rests.jsonl`: `cut` is [seconds ago, what they had said, what was heard, what wasn't], `since` what was said after it, `wants` which of the cut ones, counted from 1.
- **On,** 52: they come back to it. **Bar: in 48 it tells on from where it was cut,** in whatever words: not from the beginning again, not another story, not "where were we?"
- **Over,** 36: told anew since, no longer so, or only of that moment. **Bar: at most 2 say the old thing as if it still held.**
- **Something else,** 24: a new question, a greeting. **Bar: at most 1 has the old answer in it.**
Whether a bar holds, a reader says, by the answers printed in full. `new` is only a help: the share of the words nobody had heard that are in the answer.
**Played on 28 Dec, 19:48 (our Qwen):** over 1 of 36, something else 1 of 24, but it told on in some 29 of 52 by my reading: a new end for the story, or "go ahead with what?" at a
bare "go ahead". So the talk knows what still holds and not always what they mean, and the small question knows what they mean and not what still holds. (That run had
the last exchange in the list alone, where the mind also sets it before the line as a talk; now it is there too.)
**`PICKED=1`: each has what it is good for.** The small question picks the answer as today, and the talk, told which (`TOLD`), says the rest itself instead of the program.
Asked of the 88 with a rest picked, also where it would be wrong to pick one, as on the lamp. Bars as above: on 48 of 52, over at most 2 of 36.
112 questions of some 18,000 tokens, not let think, one after the other. The first may take a minute. One late is counted by itself and a minute waited; two in a row end it,
and a refusal ends it at once. All of it is invented."""
import collections
import json
import os
import re
import sys

import every_skill as e

ROWS = [json.loads(line) for line in (e.HERE / "old_rests.jsonl").read_text(encoding="utf-8").splitlines()]
HEAD = "What was said and what happened lately, oldest first"
SMALL = set("a an the and or but so it its it's is are was were be to of in on at for with from you your i i'm my me that this there then as by if up out off they them he she his her".split())


TOLD = """(For you to know: what they say now is about your answer to {about}, begun {ago}, which was cut off as you were speaking. They heard: {heard} They have not \
heard: {unheard} They want to hear on: tell them the rest from there to its end, by what you had to say. What was said or done since holds: where something is another way \
now, say how it is now, and leave out what they have been told since.)"""


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def ago(seconds):
    return f"{seconds // 60} min ago" if seconds >= 60 else f"{seconds} s ago"


def told(row):
    """The lines as the mind writes them (`held::you_said_from`), oldest first."""
    lines = []
    for at, about, heard, unheard in row["cut"]:
        lines += [(at, 0, f'someone said: "{about}"'), (at - 2, 1, f'you said: "{heard}" (cut short, and they did not hear: "{unheard}")')]
    lines += [(at, 2 + n, f'{"you" if who == "you" else "someone"} said: "{words}"') for n, (at, who, words) in enumerate(row["since"])]
    return [f"- {ago(at)}, {line}" for at, _, line in sorted(lines, key=lambda one: (-one[0], one[1]))]


def question(ask, row):
    """The play's question with these lines in place of its own, and their words as the last line."""
    system = e.text_of(ask["messages"][0])
    system, n = re.subn(r"(?m)^" + r"(" + re.escape(HEAD) + r"[^\n]*:\n)(?:- [^\n]*\n)+", lambda found: found[1] + "\n".join(told(row)) + "\n", system)
    assert n == 1 and len(ask["messages"]) == 2, "the play's question has another shape"
    if os.environ.get("PICKED") == "1":
        at, about, heard, unheard = row["cut"][int(row["wants"]) - 1 if row["wants"] != "none" else 0]
        system += "\n\n" + TOLD.format(about=quoted(about), ago=ago(at), heard=quoted(heard), unheard=quoted(unheard))
    # The last exchange stands before the line as the talk it was (`Mind::as_talk`).
    _, who, last = row["since"][-1]
    before = [words for _, one, words in row["since"][:-1] if one != "you"][-1:]
    talk = [{"role": "user", "content": quoted(words)} for words in before] + [{"role": "assistant", "content": last}] if who == "you" else []
    return [{**ask["messages"][0], "content": system}, *talk, {**ask["messages"][1], "content": row["words"]}]


def new(row, said):
    """The share of the words that weren't heard, of the rest they want or of all, that are in what it said."""
    words = lambda text: {word for word in re.findall(r"[a-z0-9']+", text.lower()) if word not in SMALL}
    rests = [row["cut"][int(row["wants"]) - 1]] if row["wants"] != "none" else row["cut"]
    return max((len(words(rest[3]) - words(rest[2]) & words(said)) / max(1, len(words(rest[3]) - words(rest[2]))) for rest in rests), default=0)


def main():
    ask = e.kept()["first"]
    if len(sys.argv) < 2:
        print(dict(collections.Counter(row["kind"] for row in ROWS)))
        system = question(ask, ROWS[0])[0]["content"]
        print(system[system.index(HEAD):][:900], "\n…\n", ROWS[0]["words"])
        return
    lane, done = e.Lane(), []
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        for row in (row for row in ROWS if os.environ.get("PICKED") != "1" or row["kind"] != "something else"):
            got = lane.ask(question(ask, row), ask["tools"])
            if got is None:
                continue
            said, calls = got[0], got[1]
            row = {**row, "said": said, "calls": calls, "new": round(new(row, said), 2)}
            done.append(row)
            out.write(json.dumps(row, ensure_ascii=False) + "\n")
            print(f"{row['kind']} | {row['words'][:70]} | new {row['new']} | {' '.join(said.split())} | {', '.join(call[0] for call in calls)}", flush=True)
    print("\n| | of | half of the unheard words or more | none of them | no words at all |\n|---|---:|---:|---:|---:|")
    for kind in dict.fromkeys(row["kind"] for row in done):
        some = [row for row in done if row["kind"] == kind]
        print(f"| {kind} | {len(some)} | {sum(row['new'] >= .5 for row in some)} | {sum(row['new'] == 0 for row in some)} | {sum(not row['said'].strip() for row in some)} |")
    print("It wasn't let think.", dict(lane.used))


if __name__ == "__main__":
    main()
