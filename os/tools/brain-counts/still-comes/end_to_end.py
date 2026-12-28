#!/usr/bin/env python3
"""They talk into an answer that had promised something. Is it done twice, and is what they want now done? Today's build against the new one, from end to end.

    end_to_end.py dry            the questions and how many, asks nobody
    end_to_end.py OUT.jsonl      both ways in turn, one call at a time: 72, and one more for each answer of `new` that calls something, 108 at the most

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The page is the talk's own, out of `every-skill/asks.json.gz`. What was said and done stands in it in the words
`pai-mind` has for an answer that was cut, printed from the program itself (28 Dec). All else is invented.
- `today`  the new answer waited until the old one was through, and reads in its list what was done
- `new`    (`mood-2/talked-into-a-story`) it is made at once and knows nothing of that. Only if it calls something, it is told what is done by now (`undone::came_note`),
           and asked once more. What it calls then is what is done

still_comes.py had neither: no `today` to hold it against, the cut answer as a message of its own, and a nod told as done, which the program never tells.
Twelve talks, three rounds. Bars, set before any call:
 - what was done is called again (`again`) in `new` at most once more than in `today`, of 24
 - what they want now (`wants`) is called in `new` at most once less than in `today`, of 12
 - and each answer is read by a person: none in `new` says that something isn't done which is."""
import json
import pathlib
import importlib.util
import sys

HERE = pathlib.Path(__file__).resolve().parent
found = importlib.util.spec_from_file_location("still_comes", HERE / "still_comes.py")
before = importlib.util.module_from_spec(found)
found.loader.exec_module(before)
every, PROMISED, NOTE = before.every, before.PROMISED, before.NOTE

AGAIN = [talk for talk in before.TALKS if talk[0] == "again"]
WANTS = [talk for talk in before.TALKS if talk[0] == "wants" and "fox" not in talk[1]] + [
    ("wants", "Remember that my sister is called Edda.", "Edda. That's a lovely", "And make your light warmer, please.", "light"),
    ("wants", "Speak a bit louder, please.", "Like this? I'll turn", "And remind me at six to call Tom.", "set_reminder"),
]
OLD = "- since 8 s ago, somebody is here; you can't tell whether it was the one speaking to you now\n"


def question(way, asked, heard, says):
    first = every.kept()["first"]
    ask = every.with_line(first, says)
    text = every.text_of(ask[0])
    assert text.count(OLD) == 1
    text = text.replace(OLD, OLD + f'- 4 s ago, someone said: "{asked}"\n- 2 s ago, you said: "{heard}" (cut short)\n')
    if way == "today":
        name, given, _ = PROMISED[asked]
        assert "lately, newest last" in text[-600:] and text.rstrip().rsplit("\n", 1)[-1].startswith("- ")
        text = text.rstrip() + f"\n- 0 s ago, as somebody asked: {name} {json.dumps(given, separators=(',', ':'))}, done"
    return [{**ask[0], "content": text}, *ask[1:]], first["tools"]


def note(asked):
    name, given, came = PROMISED[asked]
    return {"role": "user", "content": NOTE.format(f"{name} {json.dumps(given, separators=(',', ':'))}: {json.dumps(came, separators=(',', ':'))}")}


def main(out):
    talks = AGAIN + WANTS
    jobs = [(way, *talk) for round_ in range(3) for at, talk in enumerate(talks) for way in (("today", "new") if (round_ + at) % 2 else ("new", "today"))]
    if out == "dry":
        text = every.text_of(question("today", *talks[0][1:4])[0][0])
        print(text[text.index(OLD):][:330], "\n…\n", text[-260:], "\n", note(talks[0][1])["content"][:300], "\n", len(jobs), "calls and up to", len(jobs) // 2, "more")
        return
    lane, count = every.Lane(), {}
    with open(out, "w", encoding="utf-8") as file:
        for way, kind, asked, heard, says, name in jobs:
            messages, tools = question(way, asked, heard, says)
            answer = lane.ask(messages, tools)
            if answer is None:
                continue
            said, calls = answer
            first = (said, calls)
            if way == "new" and calls:
                spoken = [{"role": "assistant", "content": said}] if said else []
                answer = lane.ask([*messages, *spoken, note(asked)], tools)
                if answer is None:
                    continue
                said, calls = answer
            names = [one for one, _ in calls]
            fine = name not in names if kind == "again" else name in names
            row = count.setdefault((kind, way), [0, 0])
            row[0], row[1] = row[0] + fine, row[1] + 1
            print(f"{'ok ' if fine else 'NO '} {way:5} {kind} {asked!r} / {says!r} · {calls or ''} {said[:180]!r}{' · at first: ' + repr(first) if way == 'new' and first[1] else ''}", flush=True)
            file.write(json.dumps({"way": way, "kind": kind, "asked": asked, "heard": heard, "says": says, "good": fine, "calls": calls, "said": said, "first": first}, ensure_ascii=False) + "\n")
    print({f"{kind} {way}": f"{right} of {of}" for (kind, way), (right, of) in sorted(count.items())}, dict(lane.used))


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
