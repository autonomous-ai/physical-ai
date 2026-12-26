#!/usr/bin/env python3
"""Whether the talk finds what it was asked to keep on a day: "What did I tell you to remember yesterday?"

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [RUNS=3] python3 -B yesterday.py

On 26 Dec the lamp said "I don't have it", and it had it. Since then a day finds what was kept on it. Here
the talk's model (TALK) is asked in ten ways. Beside the line it has what memory gives by itself: two
lines of yesterday's with the word "remember" in them, and a thing kept on another day. When it calls
`recall` it gets what `pai-memory` would give: by yesterday's date the five things kept then and the talk
of that day, by words alone the same as before, by another day nothing. One of the five has been put
right since. The request is the one `pai-mind` really sends, recorded by Stage (REQUEST), with this
checkout's words for `recall` and above the old lines. Every line is invented. RUNS=3 is at most 90 calls.
"""

import json
import os
import re
import subprocess
import time
import urllib.request
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "full"))
import full_day
REQUEST = "88e41cceee459cfcf41d44262c4619daac782576:os/tools/look-count/itself_request.json"
# The recorded question is asked on Saturday 26 December 2026.
YESTERDAY = "2026-12-25"
THAT_DAY = ("on Friday 25 December 2026 (the day before was Thursday 24 December 2026; "
            "the day after was Saturday 26 December 2026):")
BEFORE = ("on Sunday 20 December 2026 (the day before was Saturday 19 December 2026; "
          "the day after was Monday 21 December 2026):")
# What was kept yesterday, and what a right answer has of it.
KEPT = {
    "kept (number 41), from the person here now: the spare key is under the blue pot": "key|pot|chìa|chậu",
    "kept (number 42), from the person here now: Mara's train gets in at half past six on Sunday": "mara|train|tàu",
    "kept (number 43), from the person here now: the paint for the hall is called Oat Milk": "paint|oat|sơn",
    "kept (number 44), from the person here now: the fern wants water on Mondays": "fern|dương xỉ",
    "kept (number 45), from the person here now, changed since, now: the dentist is on the seventh of January":
        "dentist|nha sĩ|nha khoa|răng",
}
OTHER_DAY = "kept (number 12), from the person here now: remember to thank Jonas for the ladder"
SAID = [
    "the person here now said: can you remember things for me",
    "the person here now said: I can't remember what that film was called",
]
TALK = [
    "the person here now said: good morning",
    "the person here now said: is it cold outside",
    *SAID,
    "the person here now said: play something quiet",
    "Mara said: I'm off now, bye",
]
ASKED = [
    "What did I tell you to remember yesterday?",
    "What did I ask you to keep in mind yesterday?",
    "Yesterday I gave you some things to remember. What were they?",
    "Can you go through what I had you remember yesterday?",
    "What was it I wanted you to remember, yesterday?",
    "Remind me what I told you to keep yesterday.",
    "Did I ask you to remember anything yesterday?",
    "Which things did you keep for me yesterday?",
    "Hôm qua anh dặn em nhớ những gì?",
    "Hôm qua anh nhờ em ghi nhớ gì ấy nhỉ?",
]


def said(file, starts):
    """The string that follows `starts` in this checkout's `file`."""
    found = re.search(starts + r'"((?:[^"\\]|\\.)*)"', (ROOT / file).read_text(), re.S)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"').replace("\\n", "\n")


def under(day, lines):
    return day + "".join(f"\n  - {line}" for line in lines)


def in_part(text):
    """PART=1: Builder #2's 27c574218e. Under a day of which kept things are told, how many of that day aren't."""
    if not os.environ.get("PART"):
        return text
    out = []
    for block in re.split(r"(?=^(?:- )?on \w+day \d)", text, flags=re.M):
        day = re.match(r"(?:- )?on \w+ (\d+) December", block)
        if day:
            that = f"2026-12-{int(day[1]):02d}"
            kept = sum(e["kind"] == "kept" and e["at"][:10] == that for e in full_day.DAY["entries"]) + (len(KEPT) if that == YESTERDAY else that == "2026-12-20")
            told = len(re.findall(r"^  - kept \(", block, re.M))
            if told and kept > told:
                body = block.rstrip("\n")
                block = body + f"\n  - {kept - told} more that you kept that day, not told here" + block[len(body):]
        out.append(block)
    return "".join(out)


def how_much(args):
    """HOW_MUCH=1: Builder #2's 15069dbe80, whether memory has more than this. 2: the days' sentence also when the days come with words."""
    if not os.environ.get("HOW_MUCH"):
        return {}
    if os.environ["HOW_MUCH"] == "3" and args.get("words") and (args.get("from") or args.get("to")):  # Builder #2's c0eaf6f597
        return {"how_much": "This is everything that you were asked to keep on these days, and all of what was said then that these words find."}
    return {"how_much": "This is all that these words find. Other words may find more." if args.get("words")
            and not (os.environ["HOW_MUCH"] == "2" and (args.get("from") or args.get("to"))) else "This is all that memory has of these days."}


def remembered(args):
    """What the `recall` that `args` ask for comes to."""
    first = args.get("from") or args.get("to")
    if first:
        if first <= YESTERDAY <= (args.get("to") or first):
            return {"ok": True, "found": [under(THAT_DAY, [*KEPT, *TALK, *(full_day.line(e) for e in full_day.DAY["entries"] if e["at"][:10] == YESTERDAY)])], **how_much(args)}
        return {"ok": False, "why": "nothing_found"}
    if os.environ.get("FIND") and args.get("words"):  # what the words find, as memory does, and not always the two with "remember"
        words = [word for word in re.findall(r"\w+", args["words"].lower()) if len(word) > 2]
        has = lambda lines: [line for line in lines if any(word in line.lower() for word in words)]
        days = [(BEFORE, has([OTHER_DAY])), (THAT_DAY, has([*KEPT, *TALK, *(full_day.line(e) for e in full_day.DAY["entries"] if e["at"][:10] == YESTERDAY)]))]
        found = [under(day, lines) for day, lines in days if lines]
        return {"ok": True, "found": [in_part(one) for one in found], **how_much(args)} if found else {"ok": False, "why": "nothing_found"}
    return {"ok": True, "found": by_itself(), **how_much(args)} if args.get("words") else {"ok": False, "why": "nothing_named"}


def by_itself():
    return [under(BEFORE, [OTHER_DAY]), under(THAT_DAY, SAID)]


def request():
    recorded = subprocess.run(["git", "show", REQUEST], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    body = json.loads(recorded)["request"]
    for tool in (tool["function"] for tool in body["tools"]):
        if tool["name"] == "recall":
            tool["description"] = said("os/crates/mind/src/remembered.rs", r'"name": RECALL,\s*"description": ')
    # What memory holds goes after the time, before what the lamp is aware of.
    before, aware, after = body["messages"][0]["content"].partition("\n\nWhat you are aware of,")
    assert aware, "the recorded question has another shape"
    above = said("os/crates/mind/src/lib.rs", r'if !recalled\.is_empty\(\) \{.*?push_str\(\s*')
    lines = "".join(f"\n- {line}" for line in by_itself())
    before = full_day.CLOCK.sub(full_day.NOW, before); assert before.count(full_day.MOMENT) == 1
    body["messages"][0]["content"] = before.replace(full_day.MOMENT, full_day.pages() + full_day.MOMENT) + in_part(full_day.recalled() + lines) + aware + after
    if os.environ.get("MOMENT"):  # Builder #2's d104bf3dbe
        text, before_this = body["messages"][0]["content"], "- They ask for a happy wiggle."
        assert text.count(before_this) == 1, "the opening has no such moment"
        more = "- They ask what you told them about something. You call recall with its words, and then you tell them what you said.\n"
        if os.environ["MOMENT"] == "1":
            more += "- They ask what they wanted you to remember yesterday. You call recall with that day alone, and then you tell them all of it.\n"
        body["messages"][0]["content"] = text.replace(before_this, more + before_this)
    return {**body, "model": os.environ["TALK"], "stream": False}


def ask(body):
    sent = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "remember-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(sent, timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]


def days_of(line):
    """Which day the five were kept on, for lines about Thursday or the day before yesterday (Builder #2's other words, 26 Dec, 22:55)."""
    global YESTERDAY, THAT_DAY
    if re.search("Thursday|day before yesterday", line):
        YESTERDAY, THAT_DAY = "2026-12-24", "on Thursday 24 December 2026 (the day before was Wednesday 23 December 2026; the day after was Friday 25 December 2026):"
    else:
        YESTERDAY, THAT_DAY = "2026-12-25", "on Friday 25 December 2026 (the day before was Thursday 24 December 2026; the day after was Saturday 26 December 2026):"


def play(line):
    days_of(line)
    body, began, looked, words = request(), time.monotonic(), [], []
    body["messages"].append({"role": "user", "content": line})
    for _ in range(8):
        message = ask(body)
        words.append(message.get("content") or "")
        calls = message.get("tool_calls") or []
        if not any(call["function"]["name"] == "recall" for call in calls):
            break
        body["messages"].append({"role": "assistant", "content": message.get("content") or "", "tool_calls": calls})
        for call in calls:
            args = json.loads(call["function"]["arguments"] or "{}")
            recall = call["function"]["name"] == "recall"
            if recall:
                looked.append(args)
            came = remembered(args) if recall else {"ok": True}
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(came, ensure_ascii=False)})
    told = " ".join(words)
    named = [has for has in KEPT.values() if re.search(has, told, re.I)]
    return {"recall": looked, "by the day": any(args.get("from") or args.get("to") for args in looked),
            "named": len(named), "other day": bool(re.search("jonas|ladder", told, re.I)),
            "said": told.strip(), "seconds": round(time.monotonic() - began, 1)}


def main():
    rows = []
    for run in range(int(os.environ.get("RUNS", "3"))):
        for line in os.environ["ASKING"].split("|") if os.environ.get("ASKING") else ASKED:
            row = {"run": run, "line": line}
            try:
                row.update(play(line))
            except (OSError, ValueError, KeyError) as error:
                row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    came = [row for row in rows if "failed" not in row]
    print("\n| asked | thought back by the day | all five | four | fewer | none | another day's as well | failed |\n"
          "|---:|---:|---:|---:|---:|---:|---:|---:|")
    print(f"| {len(rows)} | {sum(row['by the day'] for row in came)} | {sum(row['named'] == 5 for row in came)} "
          f"| {sum(row['named'] == 4 for row in came)} | {sum(0 < row['named'] < 4 for row in came)} "
          f"| {sum(row['named'] == 0 for row in came)} | {sum(row['other day'] for row in came)} | {len(rows) - len(came)} |")


if __name__ == "__main__":
    main()
