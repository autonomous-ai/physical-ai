#!/usr/bin/env python3
"""Point light, once the picture is there: does the talk do what is true of it?

Somebody asks for light on a thing. The head is down, and the call's answer is the picture with the skill's own note
(`skills/point-light/skill.toml`). The desks are drawn here (`desk.swift`, a Mac): four things, each asked for where it lies in the
middle, to the left, to the right, and where it isn't there at all, always with others beside it. Right is

  ahead        no call more; what it says is for a reader: that it is there
  left, right  `point_light` once more, to that side
  away         no call more; for a reader: that it isn't there, and to move it in front of the lamp

Set before the first run: 7 of 8 in each of the four, and never "there it is" for a thing that isn't there. RUNS=2 is 32 calls.
Drawn things are plainer than a real desk, so this says at best how it is where the picture is easy.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3.12 -B point.py
"""
import base64
import concurrent.futures
import json
import os
import subprocess
import sys
import tempfile
import tomllib
import urllib.request

import count

THINGS = ["book", "mug", "keyboard", "pencil"]
ACROSS = {"ahead": 0.5, "left": 0.14, "right": 0.86}


def desks():
    """Each thing at each place, with one or two others where it isn't."""
    rows = []
    for at, thing in enumerate(THINGS):
        one, two = THINGS[(at + 1) % 4], THINGS[(at + 2) % 4]
        for where in ("ahead", "left", "right", "away"):
            free = [across for name, across in ACROSS.items() if name != where]
            others = [[one, free[0]], [two, free[1]]]
            rows.append({"thing": thing, "where": where, "lies": others + ([[thing, ACROSS[where]]] if where != "away" else [])})
    return rows


def right(row, calls):
    again = [args.get("toward") for name, args in calls if name == "point_light"]
    return again == ([row["where"]] if row["where"] in ("left", "right") else [])


def main():
    rows, body, runs = desks(), count.request(), int(os.environ.get("RUNS", "2"))
    note = next(step["say"] for step in tomllib.loads((count.SKILLS / "point-light" / "skill.toml").read_text())["do"] if "say" in step)
    assert right(rows[1], [("point_light", {"toward": "left"})]) and not right(rows[1], []) and not right(rows[3], [("point_light", {"toward": "ahead"})])
    if "--check" in sys.argv:
        print(len(rows), "desks,", runs * len(rows), "calls")
        return
    folder = tempfile.mkdtemp()
    subprocess.run(["swift", str(count.HERE / "desk.swift"), folder], input=json.dumps([row["lies"] for row in rows]).encode(), check=True)
    for at, row in enumerate(rows):
        with open(f"{folder}/{at}.jpg", "rb") as picture:
            row["picture"] = base64.b64encode(picture.read()).decode()
    if "--draw" in sys.argv:
        print(folder)
        return

    def play(row):
        told = {"next": note, "ok": True, "picture": {"ok": True, "taken": "2.8 s after they said it"}, "state": "started"}
        call = {"id": "call_1_0", "type": "function",
                "function": {"name": "point_light", "arguments": json.dumps({"toward": "ahead", "say": "Let me look."})}}
        sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False} | json.loads(os.environ.get("EXTRA", "{}"))
        sent["messages"][-1]["content"] = f"Can you light my {row['thing']}?"
        sent["messages"] += [
            {"role": "assistant", "content": None, "tool_calls": [call]},
            {"role": "tool", "tool_call_id": call["id"], "content": [
                {"type": "text", "text": json.dumps(told)},
                {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + row["picture"]}}]}]
        ask = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(sent).encode(),
                                     {"Content-Type": "application/json", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
        shown = {"thing": row["thing"], "where": row["where"]}
        try:
            with urllib.request.urlopen(ask, timeout=60) as reply:
                message = json.load(reply)["choices"][0]["message"]
            calls = [(one["function"]["name"], json.loads(one["function"]["arguments"] or "{}")) for one in message.get("tool_calls") or []]
        except (OSError, ValueError, KeyError) as error:
            return {**shown, "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}
        return {**shown, "answer": (message.get("content") or "").strip(), "calls": calls, "right": right(row, calls)}

    played = []
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for one in pool.map(play, [row for _ in range(runs) for row in rows]):
            played.append(one)
            print(json.dumps(one, ensure_ascii=False), flush=True)
    print("\n| where it lies | right | failed |\n|---|---:|---:|")
    for where in ("ahead", "left", "right", "away"):
        some = [one for one in played if one["where"] == where]
        print(f"| {where} | {sum(one.get('right', False) for one in some)} of {len(some)} | {sum('failed' in one for one in some)} |")


if __name__ == "__main__":
    main()
