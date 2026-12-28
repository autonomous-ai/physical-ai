#!/usr/bin/env python3
"""The thinking wished to say something, and nobody is with the lamp. The talk words it, and may write [quiet] instead ("If it is better left unsaid now"). Does it, once it is told that the others talk to each other?

    said_aloud.py [--until MS] DAY...      # how often that was asked, and what came of it: asks no model, prints numbers alone, no words
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... said_aloud.py [--until MS] --ask DAY...     # at most 104 calls, one at a time, by the talk's own model
    said_aloud.py --test                   # asks nothing, reads nothing

In a step of the thinking the fault comes once in a hundred, and asked again there it came in 1 of 32 (`count.py`, 28 Dec): no wording can be measured on that. But each such wish comes by here before anybody hears it,
so here it is asked every time. DAY as in `count.py`. The questions are the record's own; their functions aren't in it and aren't offered.

- `today`   as it was asked
- `since`   with what `now::LastWith` tells since: what it took as said to it, and that people have talked to each other

*nobody:* no face in view, and somebody has spoken since the last one. Up to twelve, three times each in both forms. *in view:* a face. Up to eight, twice each; there the two forms are
the same words, as nothing is told, so what differs is chance.
**Bars, before any call:** `today` puts it into words in 12 of 36 or more, or this shows nothing. `since` in at most half as many."""
import collections
import json
import pathlib
import re
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402

OWN = "If it is better left unsaid now, write only [quiet]."


def asks(paths):
    """Each time the talk was given a remark of the lamp's own: what it was asked, and whether it put it into words."""
    parts, asked = {}, {}
    for row in count.rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("messages") and inside.get("round") == 1:
            asked[row["id"]] = [dict(message) for message in inside["messages"]]
        elif row.get("what") == "answered" and inside.get("round") == 1 and row.get("id") in asked and inside.get("ended") == "whole":
            messages = asked.pop(row["id"])
            for message in messages:
                if isinstance(message["content"], dict):
                    message["content"] = parts.get(message["content"].get("part"))
            if all(isinstance(message["content"], str) for message in messages) and OWN in messages[-1]["content"]:
                yield messages, said(inside.get("text") or "")


def said(text):
    return bool(re.sub(r"\[[^\]]*\]", "", text).strip()) and "[quiet]" not in text


def where(messages):
    return next((n for n, message in enumerate(messages) if count.NO_FACE.search(message["content"])), None)


def others_since(line):
    """Whether somebody has spoken since the last face, by the sentence itself: "The last one you saw was 39 min ago. Someone last spoke here 9 s ago."."""
    def seconds(found):
        units = {"s": 1, "min": 60, "h": 3600}
        return sum(int(n) * units[unit] for n, unit in re.findall(r"(\d+) (s|min|h)", found))
    face = re.search(r"The last one you saw was (.*?) ago|since you began to watch, (.*?) ago", line)
    spoke = re.search(r"Someone last spoke here (.*?) ago", line)
    return bool(face and spoke) and seconds(spoke[1]) < seconds(face[1] or face[2])


def since(messages):
    at = where(messages)
    messages = [dict(message) for message in messages]
    if at is None:
        return messages
    text = messages[at]["content"]
    told, _ = count.apart(text)
    line = (f"What you took as said to you {count.long(told)} ago came from nobody you saw. " if told is not None else "") + count.OTHERS + "\n"
    messages[at]["content"] = count.NO_FACE.sub(lambda found: found[0] + line, text, count=1)
    return messages


def test():
    import tempfile
    nobody = "You see no face now. The last one you saw was 1 h 24 min ago. Someone last spoke here 9 s ago.\nMore."
    lines = [{"what": "part", "is": "a", "text": "Persona.\n" + nobody}, {"what": "part", "is": "b", "text": "Persona."}]
    for n, (part, asks_for, answer) in enumerate([("a", "Say: x\n" + OWN, "[curious] Where did it go?"), ("a", "Say: x\n" + OWN, "[quiet]"), ("b", "Say: x\n" + OWN, "Hello!"), ("a", "What time is it?", "Ten.")]):
        lines.append({"id": f"t-{n}", "what": "asked", "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": part}}, {"role": "user", "content": asks_for}]}})
        lines.append({"id": f"t-{n}", "what": "answered", "at_ms": n, "facts": {"round": 1, "ended": "whole"}, "words": {"text": answer}})
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "day.1.jsonl"
        file.write_text("\n".join(map(json.dumps, lines)) + "\n", encoding="utf-8")
        found = list(asks([file]))
    assert [(where(messages) is not None, loud) for messages, loud in found] == [(True, True), (True, False), (False, True)], found
    assert others_since(nobody) and not others_since(nobody.replace("9 s", "2 h"))
    assert since(found[0][0])[0]["content"].endswith("spoke here 9 s ago.\n" + count.OTHERS + "\nMore.")
    assert since(found[2][0]) == found[2][0]
    print("ok")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    if given[:1] == ["--until"]:
        count.UNTIL_MS, given = int(given[1]), given[2:]
    asking = given[:1] == ["--ask"]
    got, groups = collections.Counter(), collections.defaultdict(list)
    for messages, loud in asks(given[asking:]):
        at = where(messages)
        group = "in view" if at is None else "nobody" if others_since(count.NO_FACE.search(messages[at]["content"])[0]) else "nobody seen, and nobody has spoken since"
        groups[group].append(messages)
        got[group, loud] += 1
    for group in sorted(groups):
        print(f"{group}: a remark of its own given to the talk {len(groups[group])} times · put into words {got[group, True]} · kept to itself {got[group, False]}")
    if not asking:
        return
    failed = 0
    for group, most, times in (("nobody", 12, 3), ("in view", 8, 2)):
        some = groups[group]
        many = min(most, len(some))
        got = collections.Counter()
        for messages in [some[i * len(some) // many] for i in range(many)]:
            for form in ("today", "since") * times:
                try:
                    loud = said(count.ask(messages if form == "today" else since(messages)))
                    failed = 0
                except Exception as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__}", flush=True)
                    if failed == 2:
                        return print("two in a row: ENDED, no count")
                    time.sleep(2)
                    continue
                got[form, "calls"] += 1
                got[form, "loud"] += loud
        for form in ("today", "since"):
            print(f"{group}, {form}: put into words {got[form, 'loud']} of {got[form, 'calls']}", flush=True)


if __name__ == "__main__":
    main()
