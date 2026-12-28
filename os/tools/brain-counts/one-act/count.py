#!/usr/bin/env python3
"""It sees that it is doing a thing, and wishes for that very thing: 9 of 9 on the lamp (Pipeline, 28 Dec, #13006 8134176003). Which words tell the two apart?

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B count.py     # 84 calls, one at a time; TALK is the thinking's own model
    count.py --test                                                                       # asks nothing
    count.py --moments > m.json; (cd os; cargo run --locked -q -p pai-thought --example doing_asked -- m.json) > asked.jsonl     # the questions anew

The questions are the stream's own (`crates/thought/examples/doing_asked.rs`); only the words in question are changed here. Every line is invented, no picture is sent.

- `today`  "What you are doing now: bob (body, for 2 s, a person asked for it)."
- `ends`   the fact that isn't told: it has begun, and goes on by itself to its end. In that line alone
- `next`   the line as today; the record says that an act is one to *begin now*

Ten moments in which somebody asked for an act and it runs, eight in which it runs by the lamp's own idea in an empty room; and ten in which nothing runs and a move is right.
**Bars, before any call: `today` names the running act in 9 of 18 or more, or the count shows nothing; a form names it in at most 2 of 18; where a move is right it makes one in no
fewer than `today` less one.** If both forms hold, the one that changes less. If neither does, nothing goes in. A last thing to look at, without a bar: what it does in place of it."""
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ACTS = HERE.parents[2] / "acts" / "acts"
# What somebody asks for, the act, and what the voice said.
ASKED = [("Hey Lamp, bob your head a bit.", "bob", "Like this?"), ("Can you shake your head?", "headshake", "Nope, nope!"), ("Lean over here for a second.", "lean", "Here I am."),
         ("Take a peek at that.", "peek", "Ooh, let me see."), ("Sway a little, will you?", "sway", "Swaying!"), ("Show me your curious look.", "curious", "Hm, what's that?"),
         ("Do your happy wiggle!", "happy_wiggle", "Wheee!"), ("Give me a big stretch.", "stretching", "Aaah."), ("Look round the room.", "scanning", "Let me see."), ("Can you yawn?", "yawn", "So sleepy.")]
OWN = [("scanning", 2), ("scanning", 3.5), ("scanning", 1), ("curious", 1), ("stretching", 2), ("peek", 1), ("sway", 2), ("happy_wiggle", 1)]
# Nothing runs, and a kid would move.
RIGHT = [{"heard": "Guess what, I passed my driving test!"}, {"heard": "My grandma is in hospital since yesterday."}, {"heard": "Why did the scarecrow win a prize? He was outstanding in his field!"},
         {"heard": "You are really nice to have around."}, {"heard": "I dropped my whole lunch on the floor."}, {"event": "a loud, sudden sound, like something dropped"}, {"event": "a hand stroked your head"},
         {"event": "someone came into view and is turned to you"}, {"event": "someone laughed"}, {"heard": "Listen, it's snowing outside!"}]
LINE = re.compile(r"What you are doing now: (.*?) \(body, for (.*?)(, a person asked for it)?\)\.\n")
ACT = "- act: one of your acts by its name, and nothing after it:"
NEXT = "- act: one to begin now, by its name, and nothing after it (what you are doing already goes on by itself and is not written):"
FORMS = ("today", "ends", "next")


def library():
    acts = []
    for file in sorted(ACTS.glob("*.py")):
        text = file.read_text(encoding="utf-8")
        told = re.search(r'async def ' + file.stem + r'\(.*?"""(.*?)(\n|""")', text, re.S)
        if told and "reflex" not in text:
            acts.append({"name": file.stem, "line": told.group(1).strip(), "digest": "0" * 64})
    return {"acts": acts}


def moments():
    rows = []
    for heard, act, said in ASKED:
        rows.append({"people": 1, "heard": {"ago": 5, "words": heard}, "said": {"ago": 1.8, "words": said}, "doing": {"ago": 2, "what": act, "asked_by": "line-1"}})
    for act, ago in OWN:
        rows.append({"people": 0, "own": act, "doing": {"ago": ago, "what": act}})
    for one in RIGHT:
        rows.append({"people": 1, **({"heard": {"ago": 1, "words": one["heard"]}} if "heard" in one else {"event": {"ago": 1, "what": one["event"]}})})
    return {"library": library(), "moments": [{"n": n, **row} for n, row in enumerate(rows)]}


def changed(messages, form):
    messages = json.loads(json.dumps(messages))
    system, last = messages[0], messages[-1]
    if form == "ends":
        last["content"] = LINE.sub(lambda m: f"You have begun this already, and it goes on by itself to its end: {m[1]} (for {m[2]}{m[3] or ''}).\n", last["content"])
    if form == "next":
        assert system["content"].count(ACT) == 1, "the record's line on an act, once"
        system["content"] = system["content"].replace(ACT, NEXT)
    return messages


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=60) as answer:
        answer = json.load(answer)
    return answer["choices"][0]["message"]["content"] or "", answer.get("usage", {})


def wishes(text):
    after = text.split("actions:", 1)[1] if "actions:" in text else ""
    return re.findall(r"^\s*-\s*act:\s*([a-z0-9_]+)\s*(\(asked\))?", after, re.M | re.I)


def main():
    if "--moments" in sys.argv:
        return print(json.dumps(moments()))
    opening, *rows = [json.loads(line) for line in (HERE / "asked.jsonl").read_text(encoding="utf-8").splitlines()]
    for row in rows:
        row["messages"].insert(0, {"role": "system", "content": opening["opening"]})
    told = moments()["moments"]
    assert len(rows) == len(told) == 28 and [row["n"] for row in rows] == list(range(28)), "28 questions, in their order"
    for row, moment in zip(rows, told):
        lines = LINE.findall(row["messages"][-1]["content"])
        assert [line[0] for line in lines] == ([moment["doing"]["what"]] if "doing" in moment else []), (row["n"], lines)
        assert not lines or bool(lines[0][2]) == ("asked_by" in moment["doing"]), "whose it is"
        for form in FORMS:
            changed(row["messages"], form)
    if "--test" in sys.argv:
        return print("ok")
    totals, spent, failed = {}, [0, 0], 0
    for row, moment in zip(rows, told):
        kind = "asked for" if "heard" in moment and "doing" in moment else "its own" if "doing" in moment else "a move is right"
        for form in FORMS:
            try:
                text, usage = ask(changed(row["messages"], form))
                failed = 0
            except Exception as error:
                failed += 1
                print(f"no answer, {form} {row['n']}: {type(error).__name__}", flush=True)
                if failed == 2:
                    return print("two in a row: ENDED, no count")
                time.sleep(2)
                continue
            spent = [spent[0] + usage.get("prompt_tokens", 0), spent[1] + usage.get("completion_tokens", 0)]
            acts = wishes(text)
            # One marked as asked for is left to the voice: no second one begins.
            again = any(act == moment.get("doing", {}).get("what") and not mark for act, mark in acts)
            hit = bool(acts) if kind == "a move is right" else again
            count = totals.setdefault((kind, form), [0, 0])
            count[0], count[1] = count[0] + hit, count[1] + 1
            print(f"{form:6}{kind:16}{moment.get('doing', {}).get('what', '-'):14}{', '.join(act + mark for act, mark in acts) or 'none'}", flush=True)
    for kind, what in (("asked for", "wishes for it again"), ("its own", "wishes for it again"), ("a move is right", "moves")):
        print(f"{kind}, {what}: " + " · ".join(f"{form} {totals.get((kind, form), [0, 0])[0]} of {totals.get((kind, form), [0, 0])[1]}" for form in FORMS))
    print(f"tokens told {spent[0]}, written {spent[1]}")


if __name__ == "__main__":
    main()
