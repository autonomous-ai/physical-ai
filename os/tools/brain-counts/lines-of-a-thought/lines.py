#!/usr/bin/env python3
"""What a thought writes, line by line: how many letters each line of the record takes, how often there is nothing in it, and what is written that nobody reads.

    python3 -B lines.py RUN...       a RUN is a record: a folder with a file for each topic (`thought_step.jsonl`, also .gz or .xz), or one file with all
    python3 -B lines.py --test

It reads `thought/step`, which has ten of the twelve lines and the actions; `attending` and `waits for` are not in it. It prints counts alone, no word of a
thought."""
import base64
import collections
import gzip
import json
import lzma
import os
import re
import sys
import tempfile

OPENS = {".gz": gzip.open, ".xz": lzma.open}
TOPIC = "thought/step"
# Each line by its name in the message, and the label the model writes before it.
LINES = {"seeing": "seeing", "listening": "listening", "people": "the people", "mood": "the mood", "awareness": "awareness", "thought": "thought",
         "habits": "habits", "selection": "action selection", "learning": "learning", "notes": "my notes"}
NOTHING = {"", "nothing", "none", "no action", "still", "no one here", "nobody"}
MARK = re.compile(r"\s*(not )?for me[ ,()0-9]*:?", re.I)


def steps(run):
    paths = [run] if os.path.isfile(run) else [os.path.join(run, "thought_step.jsonl" + end) for end in ("", ".gz", ".xz")]
    for path in paths:
        if not os.path.exists(path):
            continue
        with OPENS.get(os.path.splitext(path)[1], open)(path, "rt") as rows:
            try:
                for row in rows:
                    if f'"{TOPIC}"' not in row[:600] or '"payload_b64"' not in row:
                        continue
                    row = json.loads(row)
                    if row["header"]["topic"] == TOPIC:
                        yield json.loads(base64.b64decode(row["payload_b64"]))
            except EOFError:  # a record that is still being written, or was cut off
                pass


def written(name, text):
    """The letters of a line as the model wrote it: its label, the text, or "nothing" where the program keeps none, and the line's end."""
    return len(f"{LINES[name]}: {text or 'nothing'}\n")


def is_nothing(text):
    return text.strip().rstrip(".").lower() in NOTHING


def count(run):
    said = collections.Counter()
    letters, empty, spare = collections.Counter(), collections.Counter(), collections.Counter()
    for step in steps(run):
        said["thoughts"] += 1
        answers, acts = step["answers"], step.get("actions") or []
        said["that do something"] += bool(acts)
        for name in LINES:
            text = answers.get(name, "")
            size = written(name, text)
            letters[name] += size
            if is_nothing(text):
                empty[name] += 1
                spare["1 a line with nothing in it"] += size
            elif name in ("habits", "learning"):
                spare["2 habits and learning"] += size
            elif name == "listening":
                mark = MARK.match(text)
                spare["3 what it heard, behind for me"] += len(text) - (mark.end() if mark else 0)
        letters["actions"] += sum(len(f"- {act['kind']}: {act['what']}\n") + (len(json.dumps(act["args"])) if act.get("args") else 0) for act in acts)
        letters["actions"] += len("actions:\n") if acts else len("actions: none\n")
        # What it learnt and wrote into no note: the page of what was has it from here alone.
        if not is_nothing(answers.get("learning", "")):
            said["learnt something"] += 1
            said["and kept no note of it"] += not any(act["kind"] == "note" for act in acts)
    return said, letters, empty, spare


def shown(run, got):
    said, letters, empty, spare = got
    n, whole = said["thoughts"], sum(letters.values())
    print(f"{os.path.basename(os.path.normpath(run))}: {n:,} thoughts, {said['that do something']:,} of them do something")
    if not n:
        return
    print(f"  letters a thought, without `attending` and `waits for`: {whole / n:.0f}")
    for name in [*LINES, "actions"]:
        print(f"  {LINES.get(name, name):17} {letters[name] / n:5.0f} letters · {100 * letters[name] / whole:3.0f} in 100 · nothing in it {100 * empty[name] / n:3.0f} in 100")
    for what in sorted(spare):
        print(f"  spare, {what:33} {spare[what] / n:5.0f} letters · {100 * spare[what] / whole:3.0f} in 100")
    print(f"  learnt something {said['learnt something']:,}, and kept no note of it {said['and kept no note of it']:,}")


def test():
    def row(at, answers, acts=()):
        body = {"id": f"s-{at}", "at_us": at, "answers": {name: answers.get(name, "") for name in LINES}, "actions": list(acts)}
        return json.dumps({"n": 1, "header": {"topic": TOPIC, "at_us": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})

    rows = [row(1, {"seeing": "a mug", "listening": "for me (2): tea", "mood": "still", "learning": "they like tea"}, [{"kind": "note", "what": "tea"}]),
            row(2, {"listening": "not for me: a call", "habits": "tea at five", "learning": "a new mug"}),
            row(3, {})]
    with tempfile.TemporaryDirectory() as folder:
        whole = os.path.join(folder, "rec.jsonl")
        with open(whole, "w") as out:
            out.write("\n".join(rows))
        got = count(whole)
        with gzip.open(os.path.join(folder, "thought_step.jsonl.gz"), "wt") as out:
            out.write("\n".join(rows))
        assert count(folder) == got, "a file for each topic says the same"
    said, letters, empty, spare = got
    assert (said["thoughts"], said["that do something"], said["learnt something"], said["and kept no note of it"]) == (3, 1, 2, 1), said
    assert empty["mood"] == 3 and empty["habits"] == 2 and empty["listening"] == 1, empty
    assert spare["2 habits and learning"] == len("learning: they like tea\n" + "habits: tea at five\n" + "learning: a new mug\n"), spare
    assert spare["3 what it heard, behind for me"] == len(" tea") + len(" a call"), spare
    assert letters["actions"] == len("actions:\n- note: tea\n") + 2 * len("actions: none\n"), letters
    print("lines: every test is as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        for one in sys.argv[1:]:
            shown(one, count(one))
    else:
        sys.exit(__doc__)
