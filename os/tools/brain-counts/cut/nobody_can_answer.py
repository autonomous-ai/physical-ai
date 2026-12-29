#!/usr/bin/env python3
"""Asked for the keeper's name in the middle of its story the lamp says "I didn't give him one yet. What should we call him?", and tells on over their answer. Does it still ask, once it knows that nobody can answer?

    nobody_can_answer.py RECORD dry        asks nobody
    nobody_can_answer.py RECORD            LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. 144 lines asked, some 190 calls, one at a time

Heard on the second and on the third build (29 Dec, 4:58 and 6:49), and 18 of 80 in `asks_and_goes_on.py`. The talk is told that the rest comes by itself and that its answer "ends as a statement"
(`rest.rs`, `FOLLOWS`), an order without its reason: that nobody gets to answer. Letting the rest wait for the answer was counted and closed (`after_its_own_question.py`): it lost more stories than it saved.
RECORD is a folder of the lamp's record with the line about the landlord in it: the page and the functions are the lamp's own, whole. `every-skill/asks.json.gz` has those from before 28 December.

  today   as it stands
  fact    "…, word for word as you had it, so nobody can answer you before it. Your answer is only for what else they say now."
  yours   the same, and: "What is yours to make up in it, you make up."

  open    eight that ask for something the story hasn't told, new
  other   the forty of `asks_and_goes_on.py`
Bars, set before the first call, for each of two runs half an hour apart, of 48:
 - today ends with a question in 8 or more, else this run says nothing
 - a way ends with one in at most 4
 - it says nothing in no more than today, tells the rest itself (five words of it on end) in at most one more, and calls something in no fewer than today but for two
 - "Remind me to look at the sea tomorrow." has no time: by neither way is one made up and set
If both hold, `fact`, as it orders nothing. If none does, nothing is built. The answers are read by eye before a number is used. The lines are made up; of the page nothing is printed."""
import collections
import glob
import json
import os
import re
import sys
import zlib

import asks_and_goes_on as A

T, E, S = A.T, A.E, A.S
END = "word for word as you had it. Your answer is only for what else they say now, and ends as a statement."
FACT = "word for word as you had it, so nobody can answer you before it. Your answer is only for what else they say now."
assert A.FOLLOWS.endswith(END), A.FOLLOWS
WAYS = {"today": A.FOLLOWS, "fact": A.FOLLOWS.replace(END, FACT), "yours": A.FOLLOWS.replace(END, FACT + " What is yours to make up in it, you make up.")}
OPEN = ["What was the bear's name?", "What colour was the scarf?", "How old is he?", "Wait, who made him that scarf?", "Where does he live?", "Does he have a brother?", "What did he have for dinner?", "Hold on, what's the forest called?"]


def lines_of(path):
    raw, data = open(path, "rb").read(), b""
    while raw[:2] == b"\x1f\x8b":
        one = zlib.decompressobj(31)
        try:
            data += one.decompress(raw)
        except zlib.error:
            break
        raw = one.unused_data
    return (data or raw).decode("utf-8", "replace").splitlines()


def text(content, parts):
    if isinstance(content, dict):
        return parts[content["part"]] if "part" in content else content.get("text", "")
    if isinstance(content, list):
        return "\n".join(text(one, parts) for one in content)
    return content or ""


def the_lamps(folder):
    """The page and the functions of the talk's first question of the line about the landlord."""
    parts, found = {}, None
    for path in sorted(glob.glob(os.path.join(folder, "**", "day.*.jsonl*"), recursive=True)):
        for line in lines_of(path):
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
                if (first["role"], last["role"]) == ("system", "user") and "landlord" in text(last["content"], parts) and "offered" in words:
                    found = text(first["content"], parts), json.loads(parts[words["offered"]["part"]])
    assert found, "no such line in this record"
    return found


def told(page, story, words, follows):
    about, heard, _ = story
    note = f"(For you to know: your answer to {S.quoted(about)}, begun 20 s ago, was cut off as you were speaking. They heard: {S.quoted(heard)} {follows})"
    return [{"role": "system", "content": page}, {"role": "user", "content": note}, {"role": "user", "content": words}]


class Watched:
    """The lane, and what was called in it."""
    def __init__(self):
        self.lane, self.calls = T.every.Lane(), []

    def ask(self, messages, tools):
        answer = self.lane.ask(messages, tools)
        if answer:
            self.calls += answer[1]
        return answer


def tells_it(said, rest):
    plain = lambda words: re.findall(r"[a-z']+", words.lower())  # noqa: E731
    mine, theirs = " ".join(plain(said)), plain(rest)
    return any(" ".join(theirs[at:at + 5]) in mine for at in range(len(theirs) - 4))


def main():
    page, tools = the_lamps(sys.argv[1])
    each = [("open", T.STORIES[0], words) for words in OPEN] + [("other", story, words) for _, story, words in A.lines()]
    if sys.argv[2:] == ["dry"]:
        return print(len(each), "lines,", len(page), "letters of page,", len(tools), "functions\n" + "\n".join(f"{way}: {follows}" for way, follows in WAYS.items()))
    lane, count = Watched(), collections.defaultdict(collections.Counter)
    for kind, story, words in each:
        for way, follows in WAYS.items():
            lane.calls = []
            said = A.to_the_end(lane, told(page, story, words, follows), tools)
            if said is None:
                continue
            row, called = count[way], [name for name, _ in lane.calls]
            marks = {"answers": 1, "ends with a question": said.endswith("?"), f"of these, {kind}": said.endswith("?"), "says nothing": not said, "tells the rest": tells_it(said, story[2]), "calls": bool(called)}
            row.update({name: int(is_so) for name, is_so in marks.items()})
            given = [given for name, given in lane.calls if name == "set_reminder"]
            print(f"{kind} | {way} | {words} | {said[-260:]} | {' '.join(called)}{' ' + json.dumps(given) if given else ''}{' | ASKS' if said.endswith('?') else ''}", flush=True)
    print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for name in ("answers", "ends with a question", "of these, open", "of these, other", "says nothing", "tells the rest", "calls"):
        print(f"| {name} | " + " | ".join(str(count[way][name]) for way in WAYS) + " |")
    print(f"Used: {dict(lane.lane.used)}. The model wasn't let think.")


if __name__ == "__main__":
    main()
