#!/usr/bin/env python3
"""The robot's exam as a record for `bench.py`, the same for every memory: one week of a lamp, 200 questions. Asks nobody, prints numbers alone. People's words: what it writes stays on the machine it runs on.

    python3 -B week.py record EVENTS QUESTIONS NOW_MS WHOSE OUT             # what the lamp's own memory is given today: said to it and answered, looked up, kept, its own notes
    python3 -B week.py record EVENTS QUESTIONS NOW_MS WHOSE OUT TABLE       # and beside it everything that stood in its list of what happened (`memory-exam/all_that_was.py table`)
    python3 -B week.py found RUN/found.jsonl FOUND                      # what an arm found, in the form of `memory-exam/answer.py`, whose page and model answer for all
    python3 -B week.py --test

OUT gets lines.jsonl and questions.jsonl. `who` is `lamp`, `unknown` (somebody, no name: the lamp's record has none) or `log` (something that happened, nobody said it).
- As every memory is told, a line that came out of a loudspeaker in a test begins with [played], and one that was typed with [typed].
- What isn't speech says so in brackets in front: (looked up), (note of its own), (asked to keep), (looked, and saw), (not to the lamp).
- In what happened the lamp is "the lamp" and not "you", so that no memory takes it for the person.
- A talk ends after five quiet minutes, as in `bench.py`, **and here also after `MOST` lines**: the lamp notes things all day long, and by the minutes alone one talk would have 4,288 lines.
- No key, kind or proof of a question is in it; `rule` and `evidence` are empty."""
import datetime
import json
import os
import pathlib
import re
import sys
import tempfile
import zoneinfo

MOST, QUIET_MS = 50, 5 * 60_000
MARKS = {"played": "[played] ", "during a list": "[played] ", "typed": "[typed] "}
ZONE = zoneinfo.ZoneInfo("Asia/Ho_Chi_Minh")


def rows_of(path):
    return [json.loads(line) for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines() if line.strip()]


def write(path, rows):
    pathlib.Path(path).write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows), encoding="utf-8")


def third_person(text):
    for was, now in ((r"\byou began anew, and know nothing\b", "the lamp began anew, and knows nothing"), (r"\byou were\b", "the lamp was"), (r"\byour\b", "the lamp's"), (r"\byou saw that it was somebody else than you had\b", "the lamp saw that it was somebody else than it had"), (r"\byou\b", "the lamp")):
        text = re.sub(was, now, text)
    return text


def given(events):
    """(when, place among those of the same moment, the log's id, who, text)"""
    out = []
    for event in events:
        at, first = event["at"], event["rows"][0]
        if event["op"] == "append":
            mark = MARKS.get(event.get("whose"), "")
            out.append((at, 0, first, "unknown", mark + event["heard"]))
            if event["said"]:
                out.append((at, 1, event["rows"][1] if len(event["rows"]) > 1 else first + "-said", "lamp", event["said"]))
        elif event["op"] == "found":
            out.append((at, 2, first, "lamp", f"(looked up) {event['text']}"))
        elif event["op"] == "note":
            out.append((at, 3, first, "lamp", f"(note of its own) {event['text']}"))
        else:
            out.append((at, 3, first, "unknown", f"(asked to keep) {event['text']}"))
    return out


def happened(things, whose):
    out = []
    for thing in things:
        sort, text, at = thing["sort"], thing["text"], thing["at"]
        if sort in ("to you", "note"):
            continue
        if sort == "heard":
            head, words = re.match(r"(somebody said(?: \[(?:played|typed)\])?[^:]*): (.*)", text, re.S).groups()
            mark = next((mark for mark in ("[played] ", "[typed] ") if mark.strip() in head), "")
            to = re.search(r", ((?:not )?(?:to|on) .*)$", head)[1].replace("not to you", "not to the lamp")
            who, text = "unknown", f"{mark}({to if 'lamp' in to else f'not to the lamp, {to}'}) {words}"
        elif sort == "said":
            skill = text.startswith("a skill of yours said: ")
            who, text = "lamp", ("(by a skill) " if skill else "") + text.split(" said: ", 1)[1]
        elif sort == "found":
            who, text = "lamp", "(looked, and saw) " + text.removeprefix("you looked, and saw: ")
        else:
            who, text = "log", third_person(text)
        if thing["times"] > 1:
            text += f" ({thing['times']} times until {datetime.datetime.fromtimestamp(thing['end'] / 1000, ZONE):%H:%M:%S})"
        out.append((at, 4, thing["rows"][0], who, text))
    return out


def record(events, questions, now_ms, whose, out, table=None):
    os.umask(0o077)
    given_, by = rows_of(events), {row["line"]: row["whose"] for row in rows_of(whose)}
    for event in given_:
        if event["op"] == "append":
            event["whose"] = by.get(event["line"], event.get("whose"))
    lines = sorted(given(given_) + (happened(rows_of(table), by) if table else []), key=lambda line: line[:2])
    seen, told, talk, size, last = {}, [], 0, 0, None
    for at, _, name, who, text in lines:
        seen[name] = seen.get(name, 0) + 1
        if last is None or at - last > QUIET_MS or size == MOST:
            talk, size = talk + 1, 0
        last, size = at, size + 1
        told.append({"id": name if seen[name] == 1 else f"{name}#{seen[name]}", "at_ms": at, "who": who, "room": [], "heard": None, "text": text, "talk": f"t{talk}"})
    assert len({line["id"] for line in told}) == len(told) and told[-1]["at_ms"] <= int(now_ms)
    os.makedirs(out)
    write(os.path.join(out, "lines.jsonl"), told)
    asked = [{"id": row["id"], "category": "week", "after": told[-1]["id"], "text": row["q"], "at_ms": int(now_ms), "who": "unknown", "rule": {}, "evidence": []} for row in rows_of(questions)]
    write(os.path.join(out, "questions.jsonl"), asked)
    size = sorted(len(line["text"]) for line in told)
    print("lines", len(told), {who: sum(line["who"] == who for line in told) for who in ("unknown", "lamp", "log")}, "| talks", talk, "| letters", sum(size), "a line, middle", size[len(size) // 2], "most", size[-1], "| questions", len(asked))


def found(run, out):
    """`#2` and the like go off the ids again, so they're the log's own."""
    os.umask(0o077)
    rows = [{"id": row["id"], "q": row["text"], "now_ms": row["at_ms"], "standing": "", "standing_rows": [], "thinking_back": [line for line in row["found"].splitlines() if line.strip()], "whose": {},
             "rows": sorted({re.sub(r"#\d+$|-said$", "", name) for name in row["ids"]}), "ms": round(row["ms"])} for row in rows_of(run)]
    write(out, rows)
    print("questions", len(rows), "| nothing found", sum(not row["thinking_back"] for row in rows), "| letters, middle", sorted(sum(map(len, row["thinking_back"])) for row in rows)[len(rows) // 2])


def test():
    with tempfile.TemporaryDirectory() as folder:
        place = lambda name: str(pathlib.Path(folder) / name)  # noqa: E731
        write(place("events"), [{"at": 1000, "op": "append", "line": "h", "heard": "Is it clean?", "said": "It is.", "rows": ["h", "a"], "whose": None}, {"at": 2000, "op": "append", "line": "k", "heard": "Hm.", "said": "", "rows": ["k", "b"]},
                                {"at": 3000, "op": "note", "text": "a calm hour", "rows": ["n", "n2"]}, {"at": 3000, "op": "found", "line": "h", "text": "it rains", "rows": ["f"]}, {"at": 400_000, "op": "remember", "text": "tea at five", "rows": ["f"]}])
        write(place("whose"), [{"line": "h", "whose": "played"}])
        write(place("questions"), [{"id": "r1", "q": "Was it clean?"}])
        thing = lambda at, sort, text, times=1: {"at": at, "end": at + 5000, "times": times, "sort": sort, "text": text, "rows": [f"{sort}{at}"]}  # noqa: E731
        write(place("table"), [thing(1000, "to you", "somebody said: Is it clean?"), thing(1500, "heard", "somebody said [played], on the phone: See you: at six."), thing(1600, "heard", "somebody said, not to you: Hm."), thing(1700, "said", "you said: Hello."),
                               thing(1800, "found", "you looked, and saw: a cup"), thing(1900, "light", "your light: warm", 3), thing(1950, "anew", "you began anew, and know nothing of the time just before")])
        record(place("events"), place("questions"), 500_000, place("whose"), place("a"))
        got = [(line["id"], line["who"], line["text"], line["talk"]) for line in rows_of(place("a/lines.jsonl"))]
        assert got == [("h", "unknown", "[played] Is it clean?", "t1"), ("a", "lamp", "It is.", "t1"), ("k", "unknown", "Hm.", "t1"), ("f", "lamp", "(looked up) it rains", "t1"), ("n", "lamp", "(note of its own) a calm hour", "t1"), ("f#2", "unknown", "(asked to keep) tea at five", "t2")], got
        record(place("events"), place("questions"), 500_000, place("whose"), place("b"), place("table"))
        got = [line["text"] for line in rows_of(place("b/lines.jsonl"))]
        assert len(got) == 12 and got[2:8] == ["[played] (not to the lamp, on the phone) See you: at six.", "(not to the lamp) Hm.", "Hello.", "(looked, and saw) a cup", got[6], "the lamp began anew, and knows nothing of the time just before"], got
        assert got[6].startswith("the lamp's light: warm (3 times until "), got[6]
        write(place("run"), [{"id": "r1", "text": "Was it clean?", "at_ms": 500_000, "found": "it is\n\nso", "ids": ["f#2", "h-said"], "ms": 3.4}])
        found(place("run"), place("found"))
        (row,) = rows_of(place("found"))
        assert row["rows"] == ["f", "h"] and row["thinking_back"] == ["it is", "so"] and row["q"] == "Was it clean?"
    print("test ok")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--test"]:
        test()
    elif args[:1] == ["record"] and len(args) in (6, 7):
        record(*args[1:])
    elif args[:1] == ["found"] and len(args) == 3:
        found(*args[1:])
    else:
        sys.exit(__doc__)
