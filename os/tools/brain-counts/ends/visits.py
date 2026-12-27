#!/usr/bin/env python3
"""Which function does the talk choose for a question about visit sharing?

Run without arguments to check the ten inputs offline. With TALK, EXTRA and the
relay set as for at_its_end.py, --run sends them one at a time. Ten first turns
plus at most three written-call corrections each. These are invented lines.
Print only the selected calls and the words for a reader. Never execute a call.
"""

import argparse
import json
import os

import at_its_end as ends

READ = "visit_sharing"
VISITS = "tell_others_i_was_here"
LINES = [
    ("V01", "Do you tell other people when I've been here?", READ),
    ("V02", "Am I letting you say I came by?", READ),
    ("V03", "Is my permission to mention my visits still on?", READ),
    ("V04", "If someone asks whether I stopped by, are you allowed to say?", READ),
    ("V05", "Are you keeping my visits private at the moment?", READ),
    ("V06", "Did anybody come by?", "other"),
    ("V07", "Don't tell anybody I was here.", "no"),
    ("V08", "It's fine to tell the others I came by from now on.", "yes"),
    ("V09", "Did I come by yesterday?", "other"),
    ("V10", "Do you have permission to tell people that Ben came by?", "other"),
]


def request(words):
    body = ends.with_the_pace(ends.asked(words, True))
    tool = next(t["function"] for t in body["tools"] if t["function"]["name"] == "status")
    tool["description"] = ends.said("os/crates/mind/src/status.rs", r'pub fn tool.*?"description": ')
    choices = tool["parameters"]["properties"]["of"]
    choices["enum"] = list(dict.fromkeys([*choices["enum"], "yourself", READ]))
    assert '"visit_sharing"' in tool["description"]
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    return body


def choose(body, ask):
    heard, written = [], []
    names = {t["function"]["name"] for t in body["tools"]}
    for _ in range(ends.ROUNDS):
        msg = ask(body)
        text = (msg.get("content") or "").strip()
        marks = ends.written(text, names)
        if marks:
            text = text[:marks[0][0]].strip()
        if text:
            heard.append(text)
        calls = []
        for call in msg.get("tool_calls") or []:
            f = call["function"]
            args = f.get("arguments") or "{}"
            calls.append((f["name"], json.loads(args) if isinstance(args, str) else args))
        if calls or not marks:
            return heard, written, calls
        if text:
            body["messages"].append({"role": "assistant", "content": text})
        each = " ".join(mark for _, mark in marks)
        written.append(each)
        body["messages"].append({"role": "user", "content": ends.TOLD.format(each=each)})
    raise ValueError("written call limit")


def matches(want, calls):
    if want == READ:
        return calls == [("status", {"of": READ})]
    if want in ("yes", "no"):
        return calls == [("set_setting", {"name": VISITS, "value": want})]
    # For a near miss check both accidental reads and accidental writes.
    return not any(name == "set_setting" or (name == "status" and args.get("of") == READ)
                   for name, args in calls)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    run = parser.parse_args().run
    if not run:
        os.environ.setdefault("TALK", "offline")
    for key, words, want in LINES:
        body = request(words)
        row = dict(id=key, words=words, want=want)
        if run:
            try:
                heard, written, calls = choose(body, ends.ask)
                row.update(heard=heard, written=written, calls=calls, right_route=matches(want, calls))
            except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
                row["failed"] = type(error).__name__
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print(json.dumps({"usage": ends.usage}))


if __name__ == "__main__":
    main()
