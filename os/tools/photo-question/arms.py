#!/usr/bin/env python3
"""For counting alone, never to be merged: the thinking's real requests with "Shall I remember you?" worded another way.

    python3 arms.py thought.asked.jsonl OUT_FOLDER

writes `now.jsonl` (as they were asked), `line.jsonl` (the moment shows the line as it is to be written) and `list.jsonl`
(that, and the list of actions says that a moment may give a question by its name). Each keeps the numbers of the first."""
import json
import os
import sys

MOMENT = ('The action "talk: photo_face" asks them, with the name it was added under filled in as you say it.')
LINE = ('To ask them, write this line as it stands, and your voice fills in the name: "- talk: photo_face".')
LIST = "- talk: a remark or a question of your own: the gist of it, and your voice finds the words. "
LIST_TOO = LIST + "A question I give you by its name is that name alone, with nothing after it. "


def reworded(text, arm):
    if arm != "now":
        text = text.replace(MOMENT, LINE)
    if arm == "list":
        text = text.replace(LIST, LIST_TOO)
    return text


def every_text(node, arm):
    if isinstance(node, str):
        return reworded(node, arm)
    if isinstance(node, list):
        return [every_text(one, arm) for one in node]
    if isinstance(node, dict):
        return {key: every_text(one, arm) for key, one in node.items()}
    return node


def main():
    source, out = sys.argv[1:]
    rows = [json.loads(line) for line in open(source, encoding="utf-8")]
    os.makedirs(out, exist_ok=True)
    for arm in ("now", "line", "list"):
        with open(os.path.join(out, arm + ".jsonl"), "w", encoding="utf-8") as file:
            for row in rows:
                file.write(json.dumps({**row, "body": every_text(row["body"], arm)}, ensure_ascii=False) + "\n")


main()
