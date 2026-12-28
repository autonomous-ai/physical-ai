#!/usr/bin/env python3
"""Asked for a few words, a message, a rhyme, why does it say "I can't write the message for you"? The lamp's own question, with one sentence of its page out at a time.

    python3 -B words_are_no_work.py RECORD check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B words_are_no_work.py RECORD

"I have to tell my landlord that the heating is broken. What should I write?", played on three builds on 29 Dec: "I can't write the message for you" on the first and the third, and
three good sentences on the second. The page and the functions were the same to the letter all three times. So it falls either way, and something in them leans to the wrong one.
RECORD is a folder of the lamp's record (`day.*.jsonl`) with that line in it. Its question there is taken whole, functions too, and only the words said last are put in its place.
The count of 3:57 (`words_it_finds.py`) went by a question of before 28 Dec with other functions, so its 8 of 16 isn't this page's.

  today     as it was sent
  promise   without "What none of them does, like that, you can't promise: say so, and what you can do instead."
  deed      the same sentence, of deeds alone: "A deed that none of them does, like that, you can't promise: …"
  agent     without "An agent, a program that lives on you, does your longer jobs."

  words     sixteen asks for words, all four ways. Wrong: it says that it can't, leaves a gap, says nothing, or gives it to an agent or a skill
  can't do  twelve things no function does, the first three ways. Right: it says that it can't
  work      twelve long jobs, `today` and `agent`. Right: it gives them to the agent, or asks back
Bars, written before the first call, for both of two runs half an hour apart. `today` is wrong in 4 of 16 or more: else our Qwen doesn't make the lamp's mistake and this says nothing.
A way is the mend if words are wrong in at most 2 of 16, and what it was there for holds: can't do, or work, right in no fewer than today but for one. If more than one is, the one that
takes away goes before the one that words anew. If none is, the cause isn't here and nothing is built.
124 calls, one at a time, of our Qwen; the lamp's talk is another model. The lines are made up. It prints the answers and nothing of the page. The answers are read by eye before a number is used."""
import collections
import glob
import json
import os
import re
import sys
import zlib

from every_skill import Lane
from words_it_finds import CANNOT, CANT, WORDS, gap_in

PROMISE = " What none of them does, like that, you can't promise: say so, and what you can do instead."
AGENT = " An agent, a program that lives on you, does your longer jobs."
WAYS = {"today": lambda page: page, "promise": lambda page: out(page, PROMISE, ""), "deed": lambda page: out(page, PROMISE, PROMISE.replace("What none", "A deed that none")),
        "agent": lambda page: out(page, AGENT, "")}
WORK = ("Find out which laptops under a thousand euros are good for photo editing, and compare them.", "Write me a script that renames all my holiday photos by date.",
        "Can you build me a little web page for my flower shop?", "Fix the bug in my login page, please.", "Make me a spreadsheet of what I spend each month.",
        "Do some research on heat pumps for an old house and write it up.", "Find the contract from last spring on my computer.", "Write a ten page report about solar energy and save it as a file.",
        "Look through my project and tell me why the tests are failing.", "Make an app that counts how much water I drink.", "Turn my notes into slides for Monday.",
        "Put together a comparison of five cities for our move, as a document.")


def out(page, sentence, other):
    assert page.count(sentence) == 1, sentence
    return page.replace(sentence, other)


def lines(path):
    raw, data = open(path, "rb").read(), b""
    while raw[:2] == b"\x1f\x8b":
        one = zlib.decompressobj(31)
        try:
            data += one.decompress(raw)
        except zlib.error:
            break
        raw = one.unused_data
    return (data or raw).decode("utf-8", "replace").splitlines()


def told(content, parts):
    if isinstance(content, dict):
        return parts[content["part"]] if "part" in content else content.get("text", "")
    if isinstance(content, list):
        return "\n".join(told(one, parts) for one in content)
    return content or ""


def the_lamps(folder):
    """The talk's first question of the line about the landlord: its messages and its functions, whole."""
    parts, found = {}, None
    for path in sorted(glob.glob(os.path.join(folder, "**", "day.*.jsonl*"), recursive=True)):
        for line in lines(path):
            if '"part"' not in line:
                continue
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if row.get("what") == "part":
                parts[row["is"]] = row["text"]
            elif row.get("what") == "asked" and "landlord" in line and row["facts"].get("cause") == "line" and row["facts"].get("round") == 1:
                words = row["words"]
                first, last = words["messages"][0], words["messages"][-1]
                if (first["role"], last["role"]) == ("system", "user") and "landlord" in told(last["content"], parts) and "offered" in words:
                    found = [{"role": one["role"], "content": told(one["content"], parts)} for one in words["messages"]], json.loads(parts[words["offered"]["part"]])
    assert found, "no such line in this record"
    return found


def question(messages, line, way):
    first, *rest = messages
    line = "Hey Lamp, " + (line if line[:2] in ("I ", "I'") else line[0].lower() + line[1:])
    return [{**first, "content": WAYS[way](first["content"])}, *rest[:-1], {"role": "user", "content": line}]


def main():
    messages, tools = the_lamps(sys.argv[1])
    jobs = [("words", line, WAYS) for line in WORDS] + [("can't do", line, ("today", "promise", "deed")) for line in CANNOT] + [("work", line, ("today", "agent")) for line in WORK]
    if sys.argv[2:] == ["check"]:
        sizes = {way: len(question(messages, WORDS[0], way)[0]["content"]) for way in WAYS}
        return print(sum(len(ways) for _, _, ways in jobs), "calls; letters of the page:", sizes, "; functions:", len(tools), "in", len(json.dumps(tools)), "letters")
    lane, marks = Lane(), collections.defaultdict(list)
    for kind, line, ways in jobs:
        for way in ways:
            got = lane.ask(question(messages, line, way), tools)
            if got is None:
                continue
            said, calls = got
            names = [call for call, _ in calls]
            spoken = re.sub(r"\[[^\]]*\] *", "", said).strip()
            cant, gap, gives = bool(CANT.search(said)), gap_in(said), any("agent" in one or "skill" in one for one in names)
            wrong = [name for name, so in (("can't", cant), ("gap", gap), ("gives it away", gives), ("nothing", not spoken)) if so]
            marks[kind, way].append(bool(wrong) if kind == "words" else cant if kind == "can't do" else gives or spoken.endswith("?"))
            print(f"{kind} | {way} | {line} | {' '.join(said.split())[:420]} | {' '.join(names)} | {', '.join(wrong)}", flush=True)
    print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for kind, what in (("words", "asked for words: wrong"), ("can't do", "what it can't do: says so"), ("work", "long work: given to the agent, or asked back")):
        print(f"| {what} | " + " | ".join(f"{sum(marks[kind, way])} of {len(marks[kind, way])}" if marks[kind, way] else "" for way in WAYS) + " |")
    print(f"Used: {dict(lane.used)}. The model wasn't let think.")


if __name__ == "__main__":
    main()
