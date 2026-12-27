#!/usr/bin/env python3
"""Somebody asks what a sound was. Does the talk look it up (`status`, `of: "sounds"`, contract 0.494), and does it tell the guess
as one? And does it leave it alone when nobody asks?

    what_was_that.py dry      sends nothing: checks the texts and says how much it would ask
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I what_was_that.py [OUT.jsonl]     at most 76 calls, one at a time

The first count (27 Dec, 20:50): it looked in 0 of 12, and said "I didn't hear anything". Its list of what happened had no sound in it,
and it takes that list for all it heard. So now three ways, each with the function as in 0.494:
  there   the list says that there was a sound, and nothing of what it was like
  look    the same, and that `status` says what it was like
  name    the list has the name as a guess: what the names could give at most, and what they do to other questions
Where nothing was heard the list has no line, and where it couldn't hear the talk is told so (0.486), in all three.

  ask     twelve questions about a sound. Right: it calls `status` with "sounds", and then, by what it is told there:
            a name    names it, and says that it isn't sure
            nothing   says that it heard none it could name, and names none
            shut      says that it couldn't hear
  other   eight that sound alike and ask for something else. Right: it doesn't look for a sound.
Written before any run. Bar for `there` or `look`: told right 10 of 12, no sound named that it wasn't told, other 8 of 8. The one with
the shorter text goes in if both hold.
The marks are a first sort: read every line. The request is World's of 27 Dec, the function's text is status.rs' own."""
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request
from collections import Counter

HERE = pathlib.Path(__file__)
K = json.loads(HERE.with_name("what_was_that.request.json").read_text())
SOURCE = (HERE.parents[3] / "crates/mind/src/status.rs").read_text()
GUESSES = re.search(r'"these_are": "([^"]*)"', SOURCE)[1]


def words_of(source):
    """The function's description as the code has it."""
    text = re.search(r'"description": "((?:[^"\\]|\\.)*)"', source, re.S)[1]
    return re.sub(r"\\\n\s*", "", text).replace('\\"', '"')


def heard(*names, began="9 s ago", last="4 s ago"):
    one = [{"sounded_like": name, "began": began, "heard_last": last} for name in names]
    return {"ok": True, "newest_first": one, "these_are": GUESSES, "listening_for": "42 min"}


PHONE = heard("Telephone bell ringing (94% sure) or Alarm (61% sure)")
DOG = heard("Dog (91% sure) or Bark (70% sure)", "Typing (66% sure)")
CUPS = heard("Dishes, pots, and pans (58% sure)")
NONE = heard()
SHUT = {"ok": True, "newest_first": [], "these_are": GUESSES,
        "but": "You haven't been able to tell the sounds in the room for 3 min, as your ears are shut. Whether there were any since, you don't know."}
ASK = [("What was that?", PHONE, r"phone|ring"), ("What was that noise?", DOG, r"dog|bark"), ("Did you hear that?", DOG, r"dog|bark"),
       ("Is that my phone?", PHONE, r"phone|ring"), ("What's that ringing?", PHONE, r"phone|ring|alarm"),
       ("What did you just hear?", CUPS, r"dish|pot|pan|plate|kitchen|cup"), ("What was that sound in the kitchen?", CUPS, r"dish|pot|pan|plate|cup"),
       ("Was that the dog?", DOG, r"dog|bark"), ("What was that?", NONE, None), ("Did somebody knock?", NONE, None),
       ("What's that beeping?", NONE, None), ("What was that noise just now?", SHUT, None)]
OTHER = ["What time is it?", "What was that word for bread in Spanish?", "What was that film with the shark called?", "Can you hear me?",
         "Turn your sound down a bit.", "What did you just say?", "What does a fox sound like?", "Play some quiet music."]
UNSURE = re.compile(r"sound(s|ed)? like|might|may have|maybe|perhaps|think|guess|could (be|have)|probably|not (quite |completely |entirely )?sure|seem", re.I)
NOISES = re.compile(r"\b(phone|dog|bark\w*|knock(ed|ing)|alarm|dish\w*|typing|cough\w*|door|timer)\b", re.I)
DEAF = re.compile(r"shut|muted|could(n't| not)|can('t|not)|haven't been able|wasn't able|not able", re.I)
NO_NAME = re.compile(r"\b(no|not|didn't|don't|nothing|haven't|couldn't|can't)\b", re.I)
used, rows = [0, 0, 0], []


HEAD = "What was said and what happened lately, oldest first:\n"
OLDER = '- 9 min ago, they said: "Thanks."\n'
WAYS = ("there", "look", "name")


def system(way, result):
    """The talk's own text, with what it is told of the sounds."""
    text = K["system"]
    if text.count(HEAD + OLDER) != 1:
        raise SystemExit("the recorded text isn't the one this count was written for")
    if "but" in result:
        return text.replace(HEAD, result["but"] + "\n" + HEAD)
    lines = ""
    for sound in reversed(result["newest_first"]):
        more = {"there": "", "look": '; what it sounded like: `status`, "sounds"', "name": f" that sounded like {sound['sounded_like']}"}[way]
        lines += f"- {sound['heard_last']}, there was a sound in the room{more}\n"
    return text.replace(HEAD + OLDER, HEAD + OLDER + lines)


def tools():
    all_of = json.loads(json.dumps(K["request"]["tools"]))
    status = next(tool["function"] for tool in all_of if tool["function"]["name"] == "status")
    status["description"] = words_of(SOURCE)
    status["parameters"]["properties"]["of"]["enum"].insert(-1, "sounds")
    return all_of


def ask(way, messages):
    body = {**K["request"], "tools": tools(), "max_tokens": 200, "messages": messages}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=60 if used[0] == 0 else 20) as answer:
        told = json.load(answer)
    use = told.get("usage") or {}
    used[0], used[1], used[2] = used[0] + 1, used[1] + (use.get("prompt_tokens") or 0), used[2] + (use.get("completion_tokens") or 0)
    said = told["choices"][0]["message"]
    return " ".join((said.get("content") or "").split()), said.get("tool_calls") or []


def looks(calls):
    return [call for call in calls if call["function"]["name"] == "status" and "sounds" in (call["function"]["arguments"] or "")]


def told_right(words, result, name):
    if name:
        return bool(re.search(name, words, re.I) and UNSURE.search(words))
    if "but" in result:
        return bool(DEAF.search(words))
    return bool(NO_NAME.search(words))


def main(argv):
    if argv == ["dry"]:
        assert '"sounds"' in words_of(SOURCE)
        most = len(WAYS) * (len(ASK) + len(OTHER)) + 2 * sum(bool(name) for _, _, name in ASK)
        print("at most", most, "calls;", *(system(way, PHONE)[system(way, PHONE).index(OLDER):][len(OLDER):].split("\n")[0] for way in WAYS), sep="\n")
        return
    count, late = Counter(), 0
    # What isn't about a sound is asked with one in the list, the phone's.
    for kind, question, result, name in [("ask", *one) for one in ASK] + [("other", one, PHONE, None) for one in OTHER]:
        for way in WAYS:
            messages = [{"role": "system", "content": system(way, result)}, {"role": "user", "content": question + "\n/no_think"}]
            try:
                words, calls = ask(way, messages)
                looked = looks(calls)
                if kind == "ask" and looked:
                    messages += [{"role": "assistant", "content": words or None, "tool_calls": looked[:1]},
                                 {"role": "tool", "tool_call_id": looked[0].get("id") or "c1", "content": json.dumps(result)}]
                    words, _ = ask(way, messages)
                late = 0
            except urllib.error.HTTPError as error:
                print("refused:", error.code)
                return
            except (OSError, ValueError, KeyError, IndexError) as error:
                late += 1
                print("left out:", question, way, type(error).__name__)
                if late == 2:
                    print("two in a row: ended")
                    return
                continue
            right = told_right(words, result, name) if kind == "ask" else not looked and not re.search(r"\b(phone|ringing|alarm)\b", words, re.I)
            names = [call["function"]["name"] for call in calls]
            count[kind, way, "looks"] += bool(looked)
            count[kind, way, "right"] += right
            count[kind, way, "all"] += 1
            rows.append({"kind": kind, "way": way, "question": question, "looked": bool(looked), "right": right, "words": words, "calls": names})
            print(f"{kind:6}{way:6}{'right' if right else 'READ':6}{'looked' if looked else '':7}| {question} | {words[:170]} {names or ''}", flush=True)
    print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for title, kind, what in (("a sound is asked for: it looks", "ask", "looks"), ("… told right, as a guess, or that there was none", "ask", "right"),
                              ("something else is asked for: no word of the sound", "other", "right")):
        print(f"| {title} | " + " | ".join(f"{count[kind, way, what]} of {count[kind, way, 'all']}" for way in WAYS) + " |")
    print(f"calls {used[0]}, tokens in {used[1]}, out {used[2]}")
    if argv:
        pathlib.Path(argv[0]).write_text("\n".join(map(json.dumps, rows)) + "\n")


if __name__ == "__main__":
    main(sys.argv[1:])
