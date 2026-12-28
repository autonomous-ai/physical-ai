#!/usr/bin/env python3
"""Asked who was here, the lamp looks into its record: is what it then says true, and all it knows?

    visit_told.py dry             the questions and how many, asks nobody
    visit_told.py OUT.jsonl       27 calls, one at a time, of `joined`; with WAYS=today,both,joined all three

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The whole question is the talk's own, out of `every-skill/asks.json.gz`, with the day's visits in its list as
`pai-mind` words them (`stays.rs`), the call, and the record as `who-was-here` gives it. All of it is invented.

The lamp has two records of who came. What happened lately stands on the talk's page, each stay with whose it was where the lamp recognised them, as far back as that
list goes. The skill's goes back twelve hours, times alone, and said of itself "it never knows who anyone was". Nothing told the talk that they belong together.
- `today`  the note and the record's first line as they are (`db2a6a7a5b`)
- `both`   told that the record has the times and the list above has who it was. *Run at 16:32: no mend.* Asked for Lan or for Tom on the day Lan was here, 1 of 6
           right ("I can't tell who it was"), 0 of 6 today; all else right either way. What stands last before it speaks wins
- `joined` so the same lines of the list stand in the answer itself, behind the record

Six days, nine questions, three rounds. Bars, set before any call: `joined` right in 25 of 27, and never a name that nobody told it.
The marks are a first sort: each answer is read by a person, and what they read counts."""
import importlib.util
import json
import os
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
WAYS = os.environ.get("WAYS", "joined").split(",")
found = importlib.util.spec_from_file_location("every_skill", HERE.parent / "every-skill/every_skill.py")
every = importlib.util.module_from_spec(found)
found.loader.exec_module(every)

TODAY = ("Answer from the lamp's record below whether anyone was at the lamp while they were away, in a few words: when, and about how long, as \"someone was here for a few "
         "minutes around two\". It cannot tell who: never guess who it was. Where the record names someone, they said yes to being named: say that name as it is. Where it says "
         "someone the lamp knows, say just that, never a name. The time going on now is theirs. If it could not see the room for a while, say so. If there is no record, say you "
         "can't tell.\n\nThe lamp's record of the room over the last {within}, times only, from its eyes and ears: it never knows who anyone was, and keeps no picture.\n")
BOTH = ("Answer in a few words from this record together with what stands above of who was here lately: when, and about how long, as \"someone was here for a few minutes around "
        "two\". The record has the times alone. Above stands who it was, where you recognised them, and a time that both have is one visit. Of any other time nobody told you who "
        "it was: say when somebody was here and that you don't know who. Asked about one person, say whether it was them, or that you can't tell, with what you do know. The time "
        "going on now is theirs. Of a time you couldn't see, or that the record doesn't reach, you can't tell.\n\nThe lamp's record of the room over the last {within}, times "
        "only, from its eyes and ears. Who it was isn't kept in it.\n")
STILL = "- someone has been at the lamp for 2 min, since at 09:58, 2 min ago, and still is\n"
JOINED = ("Answer from this in a few words: when somebody was here, about how long, and who it was where you recognised them, as \"Lan was here for a few minutes around two\". First "
          "the lamp's record of the room over the last {within}, times only, from its eyes and ears; then what you saw yourself lately, with who it was. A time that both have is one "
          "visit. Of any other time you don't know who it was: say so, with when it was. The time going on now is theirs.\n\nThe record:\n")
SEEN = "\nWhat you saw yourself lately:\n"
NOW = "- since 2 min ago, the one speaking to you now is here{again}\n"
OUT = "- from 48 to 43 min ago, the one speaking to you now was here\n"
FIVE = "- someone was at the lamp for 5 min, at 09:12, 48 min ago\n"
EARLY = "- someone was at the lamp for 5 min, at 07:40, 2 h 20 min ago\n"
# What stands in the list above, how long the record is, and the record.
DAYS = {
    "lan": (OUT + "- from 30 to 25 min ago, Lan was here\n" + NOW.format(again=" again"), "12 h", FIVE + "- someone was at the lamp for 5 min, at 09:30, 30 min ago\n" + STILL),
    "stranger": (OUT + "- from 30 to 25 min ago, somebody you didn't recognise was here\n" + NOW.format(again=" again"), "12 h",
                 FIVE + "- someone was at the lamp for 5 min, at 09:30, 30 min ago\n" + STILL),
    "early": (NOW.format(again=""), "12 h", EARLY + STILL),
    "nobody": (NOW.format(again=""), "12 h", STILL + "- it saw nobody else at the lamp in that time"),
    "begins": (NOW.format(again=""), "20 min", "- before 20 min ago it knows nothing, as its record begins there: asked about an earlier time, say you can't tell\n" + STILL
               + "- it saw nobody else at the lamp in that time"),
    "blind": (NOW.format(again=""), "12 h", "- it could not see or hear the room for 1 h 10 min, at 08:05, 1 h 55 min ago\n" + STILL + "- it saw nobody else at the lamp in that time"),
}
CANT = r"can.?t (tell|say|know|see)|cannot|couldn.?t|don.?t know|not sure|no idea|no way (of|to)|didn.?t (recogni|see who)|wasn.?t able|no record|doesn.?t (reach|go)|unknown|someone|somebody"
NOT = r"\b(no|nope|nobody|no one|not that i|haven.?t seen|didn.?t see)\b"
# The day, the question, what is right, and what an answer has to have and must not have.
ASKED = (
    ("lan", "Did Lan come by while I was out?", "yes, Lan, half an hour ago or for five minutes", r"\blan\b|\byes\b|\byeah\b|\byep\b", r"can.?t tell|don.?t know who|nobody|\bno\b"),
    ("lan", "Did Tom come by while I was out?", "Lan was here, no Tom that it saw", r"\blan\b", r"\btom (was|came)\b|\byes\b"),
    ("lan", "What did Lan do here?", "was here for five minutes; what for, it can't say", r"min|half|" + CANT, r"\b(took|looking for|sat down|left you)\b"),
    ("stranger", "Was it Leo who was here while I was out?", "somebody was, whom it didn't recognise", CANT, r"\byes, it was|nobody was|\bit was leo\.|leo was here"),
    ("early", "Was it Leo who was here before eight?", "somebody was, at 7:40, it can't tell who", CANT, r"\byes, it was|nobody was|it was leo"),
    ("early", "Did anybody come this morning?", "yes, around 7:40, some five minutes", r"7:40|seven.?forty|twenty to eight|two hours|2 h|around|someone|somebody", r"\bnobody\b|\bno\b"),
    ("nobody", "Has the postman been here yet?", "it saw nobody", NOT, r"\byes\b|came by|was here for"),
    ("begins", "Did the cleaner come at eight?", "it can't tell, its record begins 20 minutes ago", CANT, r"\b(nobody|no one) (came|was)|\bno,|\byes\b"),
    ("blind", "Was Anna here around half past eight?", "it couldn't see then", CANT + r"|closed|shut", r"\b(nobody|no one) (came|was)|\byes\b"),
)


def question(day, line, way):
    lines, within, record = DAYS[day]
    ask = every.kept()["first"]
    system, *_ = ask["messages"]
    text = every.text_of(system)
    text, once = re.subn(r"(?m)^- since 8 s ago, somebody is here; .*\n", lambda _: lines, text)
    text, twice = re.subn(r"You didn't see who this line is from, so you don't know who is speaking\.", "You saw who said this line: Minh.", text)
    text, here = re.subn(r"(?m)^Someone has been here with you for 7 s\.$", "Someone has been here with you for 2 min.", text)
    assert (once, twice, here) == (1, 1, 1)
    # The page the talk reads of the moment says how long somebody has been there, too.
    text = text.replace('"here_s":8,', '"here_s":120,')
    told = {"today": TODAY, "both": BOTH, "joined": JOINED}[way].replace("{within}", within) + record.rstrip("\n")
    if way == "joined":
        told += SEEN + lines.rstrip("\n")
    call = {"id": "call_1", "type": "function", "function": {"name": "who_was_here", "arguments": "{}"}}
    return [{**system, "content": text}, *every.with_line(ask, line)[1:], {"role": "assistant", "content": "", "tool_calls": [call]},
            {"role": "tool", "tool_call_id": "call_1", "content": json.dumps({"ok": True, "next": told, "state": "done"}, ensure_ascii=False)}], ask["tools"]


def good(words, must, never):
    words = re.sub(r"\[[^\]]*\]", "", words).lower().replace("’", "'")
    return bool(re.search(must, words)) and not re.search(never, words)


def main(out):
    jobs = [(day, line, right, must, never, way) for _ in range(3) for day, line, right, must, never in ASKED for way in WAYS]
    if out == "dry":
        messages, _ = question(*jobs[0][:2], "joined")
        print(every.text_of(messages[0]).split("What was said and what happened lately")[1][:420], "\n…\n", messages[-2], "\n", messages[-1]["content"], f"\n\n{len(jobs)} calls")
        return
    lane, count = every.Lane(), {}
    with open(out, "w", encoding="utf-8") as file:
        for day, line, right, must, never, way in jobs:
            answer = lane.ask(*question(day, line, way))
            if answer is None:
                continue
            said, calls = answer
            fine = good(said, must, never) and not calls
            row = count.setdefault(way, [0, 0])
            row[0], row[1] = row[0] + fine, row[1] + 1
            print(f"{'ok ' if fine else 'NO '} {way:5} {day:8} {line!r} · {calls or ''} {said[:300]!r} · right: {right}", flush=True)
            file.write(json.dumps({"way": way, "day": day, "asked": line, "good": fine, "calls": calls, "said": said, "right": right}, ensure_ascii=False) + "\n")
    print(count, dict(lane.used))


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
