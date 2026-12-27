#!/usr/bin/env python3
"""Whether a job's result that is read out, and was cut, is read on from where they heard it.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] python3 -B read_on.py

Where the lamp still has the rest as it was written, it says that, and no model is asked. This is the other way, after a
restart or once the rest is no longer kept: `pai-tasks` still owes the result, and the talk's model has it whole, with
what they heard of it and "Go on from there" (`Owed::begun_note` of `mind/src/owed.rs`, in this checkout's words).
Ten texts: eight of Mirror PM's (`talk/go-on-forty.jsonl`) and two longer ones (`long.jsonl`). Each is cut twice: after
a sentence, and some words into the next one. The system text is the recorded one with a full day's memory in it,
and what was said lately has their ask and the words they heard, as `lately.rs` tells them.
- "on": the first of the text it says is what comes next, or the begun sentence from its start.
- "again": it begins earlier than that. "from the top": with the text's own first words.
- "skipped": it begins later. "whole": nine tenths or more of the words still to come are in it, in their order.
- "before it": words of its own in front, and "after it": behind. Both are printed, to be read.
A run is 20 calls, one after the other, with the limits of `rest.py`. Every line is invented.
"""

import json
import re
import sys
from difflib import SequenceMatcher

import rest

sys.path.insert(0, str(rest.HERE.parent / "full-day"))
from full_day import full  # noqa: E402

AWARE = "\n\nWhat you are aware of, from your own stream of thought"
OWED = "os/crates/mind/src/owed.rs"
IDS = ("G01", "G02", "G05", "G07", "G09", "G14", "G28", "G32")
LONG = [json.loads(line) for line in (rest.HERE / "long.jsonl").read_text(encoding="utf-8").splitlines() if line]
TEXTS = [one for one in rest.LINES if one["id"] in IDS] + LONG


def words(text):
    return re.findall(r"\w+", re.sub(r"\[[^\]]*\]", "", text.replace("’", "'")).lower())


def cuts():
    """Each text cut after the sentence it was cut at, and five words into the next one."""
    for one in ({**text, "words": ""} for text in TEXTS):
        whole = f"{one['heard']} {one['unheard']}"
        into = " ".join(one["unheard"].split()[:5])
        yield {**one, "kind": "after a sentence", "whole": whole, "begun": 0}
        yield {**one, "kind": "in a sentence", "whole": whole, "heard": f"{one['heard']} {into}", "begun": len(words(into))}


def request(one):
    item = {"kind": "work", "stands": "is done", "by": "your agent", "asked": one["asked"], "text": one["whole"],
            "delivery": "Read the result word for word."}
    read = rest.said(OWED, r'\["delivery"\]\.is_string\(\) \{\s*return Some\(Wording::Ask\(format!\(\s*|'
                     r'\["delivery"\]\.is_string\(\) \{\s*format!\(\s*')
    note = rest.said(OWED, r"let heard: Vec<_> = self\.heard.*?format!\(\s*").replace("\\n", "\n")
    note = note.replace("{}", one["heard"].replace('"', "'"))
    told = read.replace("{visit}", "").replace("{begun}", note).replace("{}", json.dumps(item, ensure_ascii=False))
    body = rest.with_the_pace(rest.asked(told, True))
    system, note = body["messages"][0]["content"], json.dumps(one["heard"], ensure_ascii=False)
    lately = (f"\n\nWhat was said and what happened lately, oldest first:\n- 4 min ago, someone said: \"{one['asked']}\""
              f"\n- 40 s ago, you said: {note} (cut short)")
    if system.count(AWARE) != 1:
        raise ValueError("not the talk's request: what it is aware of isn't told once")
    body["messages"] = [{"role": "system", "content": full(system.replace(AWARE, lately + AWARE))}, body["messages"][-1]]
    # A moment's own words are asked for with no function.
    body.pop("tools", None)
    body.pop("tool_choice", None)
    return body


def play(one, row):
    row["said"] = said = rest.ask(request(one), "EXTRA").get("content") or ""
    whole, spoken = words(one["whole"]), words(said)
    blocks = [block for block in SequenceMatcher(None, whole, spoken, autojunk=False).get_matching_blocks() if block.size > 2]
    there = len(words(one["heard"]))
    if not blocks:
        row.update({"begins": None, "left": 0.0, "before": len(spoken), "after": 0})
        return
    said_of_it = {at for block in blocks for at in range(block.a, block.a + block.size)}
    row["begins"] = blocks[0].a - there
    row["on"] = blocks[0].a in (there, there - one["begun"])
    row["top"] = blocks[0].a == 0
    row["left"] = round(len(said_of_it & set(range(there, len(whole)))) / (len(whole) - there), 2)
    row["before"] = blocks[0].b
    row["after"] = len(spoken) - blocks[-1].b - blocks[-1].size


def main():
    rows = rest.play_all(list(cuts()), play)
    print("\n| | played | on | again | from the top | skipped | whole | nothing of it | words before it | after it | failed |")
    print("|---|" + "---:|" * 10)
    for name in ("after a sentence", "in a sentence", "**all**"):
        some = [row for row in rows if name in (row["kind"], "**all**")]
        played = [row for row in some if "failed" not in row]
        count = lambda is_it: sum(bool(is_it(row)) for row in played)
        told = lambda row: row["begins"] is not None
        print(f"| {name} | {len(played)} | {count(lambda row: row.get('on'))} "
              f"| {count(lambda row: told(row) and not row['on'] and row['begins'] < 0)} | {count(lambda row: row.get('top'))} "
              f"| {count(lambda row: told(row) and row['begins'] > 0)} | {count(lambda row: row['left'] >= 0.9)} "
              f"| {count(lambda row: not told(row))} | {count(lambda row: row['before'])} | {count(lambda row: row['after'])} "
              f"| {len(some) - len(played)} |")
    used = rest.USED
    print(f"\nUsed: {used['calls']} calls, {used['new']} tokens in that were new and {used['known']} known from before, {used['out']} out.")


if __name__ == "__main__":
    main()
