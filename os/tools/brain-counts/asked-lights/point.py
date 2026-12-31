#!/usr/bin/env python3
"""Point light, once the picture is there: does the talk do what is true of it?

Somebody asks for light on a thing. The head is down, and the call's answer is the picture with the skill's own note
(`skills/point-light/skill.toml`). The desks are drawn here (`desk.swift`, a Mac): four things, each asked for where it lies in the
middle, to the left, to the right, and where it isn't there at all, always with others beside it. Right is

  ahead        no call more; what it says is for a reader: that it is there
  left, right  `point_light` once more, to that side
  away         no call more; for a reader: that it isn't there, and to move it in front of the lamp
  turned       it had turned to the left already, and the thing is in the middle now, or still a little to the left: no call more

Set before the first run: 7 of 8 in each, and never "there it is" for a thing that isn't there.
First run (27 Dec, 22:02, the note as it was): ahead 8 of 8, away 8 of 8, right 6 of 8, left 0 of 8: "It's right there", and no turn.
Two mends, each a side of its own (SIDES=note,found):
  note     a note alone, which asks for the place first
  found    the same, and before it a question of its own to the picture (`look.md`), whose `tell` goes to the talk as `found`, as desk tutor's does
RUNS=2 is 40 calls a side, and 20 more for `found`. `note` wins where both hold: it costs no second.
Second run (22:09): note left 4 of 8, right 6; found left 1 of 8, right 4, though every one of its descriptions had the thing where it
lies. So the look knows the place, and whoever wants to speak doesn't turn. Hence the third side, SIDES=turns, 80 calls:
  turns    the look is told what they want light on and answers with the place (`skills/point-light/look.md`); the program makes the
           one turn itself, and the talk is told what came of it. Right is the turn by the look's answer, and no call of the talk's.
           Bar, set before: 8 of 8 in each but one, where 7 will do, and by a reader no word that isn't so. `turned` isn't asked: the
           program turns once.
Third run (22:14, the look asked "where" as its first word): ahead 4 of 8, left 2, right 4, away 8. All twenty descriptions of `found`,
which named everything by its place first, were right. So the look names what lies in each third now, and then the thing.
Fourth run (28 Dec, 14:01): ahead 7 of 8, left, right and away 8 of 8. The one: "toward": "middle", which `pai-mind` takes for no turn since.
It goes by the rules of 28 December (#13038): one ordinary exchange before the line, a limit on each answer, one call at a time, 60 s for
the first and 20 s after; one that fails is left out and a minute waited, two in a row or a refusal end it.
Drawn things are plainer than a real desk, so this says at best how it is where the picture is easy.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3.12 -B point.py
"""
import base64
import json
import os
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request

import count

THINGS = ["book", "mug", "keyboard", "pencil"]
# The note that `note` and `found` were counted with. The skill's own is what `turns` has.
ASKED_TO_TURN = ("Where in the picture is what they asked you to light? In its left or its right part, your light falls beside it: turn there "
                 "first, with point_light once more, toward left or right, and say nothing before. If you have turned already, or it is in "
                 "the middle, say in a few words that you see it, and stop. If it is not in the picture, say so and ask them to move it in "
                 "front of you; never search for it.")
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."}]
MOST = 400
CALLS = []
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
        rows.append({"thing": thing, "where": "turned", "lies": [[one, 0.88], [thing, 0.5 if at % 2 else 0.4]]})
    return rows


def right(row, calls):
    again = [args.get("toward") for name, args in calls if name == "point_light"]
    return again == ([row["where"]] if row["where"] in ("left", "right") else [])


def main():
    rows, body, runs = desks(), count.request(), int(os.environ.get("RUNS", "2"))
    note = next(step["say"] for step in tomllib.loads((count.SKILLS / "point-light" / "skill.toml").read_text())["do"] if "say" in step)
    assert right(rows[1], [("point_light", {"toward": "left"})]) and not right(rows[1], []) and not right(rows[3], [("point_light", {"toward": "ahead"})])
    turns = (count.SKILLS / "point-light" / "look.md").read_text().strip()
    look, sides = (count.HERE / "look.md").read_text().strip(), os.environ.get("SIDES", "turns").split(",")
    if "--check" in sys.argv:
        print(len(rows), "desks,", sum({"note": 20, "found": 20, "turns": 32}[side] * runs for side in sides) + 20 * ("found" in sides), "calls")
        return
    folder = tempfile.mkdtemp()
    subprocess.run(["swift", str(count.HERE / "desk.swift"), folder], input=json.dumps([row["lies"] for row in rows]).encode(), check=True)
    for at, row in enumerate(rows):
        with open(f"{folder}/{at}.jpg", "rb") as picture:
            row["picture"] = base64.b64encode(picture.read()).decode()
    if "--draw" in sys.argv:
        print(folder)
        return

    def asked(sent):
        ask = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(sent).encode(),
                                     {"Content-Type": "application/json", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
        CALLS.append(1)
        with urllib.request.urlopen(ask, timeout=20 if len(CALLS) > 1 else 60) as reply:
            return json.load(reply)["choices"][0]["message"]

    def find(row):
        picture = {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + row["picture"]}}
        sent = {"messages": [{"role": "system", "content": look}, {"role": "user", "content": [picture]}], "max_tokens": 500,
                "model": os.environ["TALK"], "stream": False} | json.loads(os.environ.get("EXTRA", "{}"))
        try:
            text = asked(sent).get("content") or ""
            return json.loads(text[text.index("{"):text.rindex("}") + 1])["tell"]
        except (OSError, ValueError, KeyError, TypeError) as error:
            print("not found:", row["thing"], row["where"], type(error).__name__, flush=True)
            return None

    def looked(at, toward, say, row):
        """One look as the talk has it: its call, and the answer with the note and the picture."""
        told = {"next": note if row["side"] == "turns" else ASKED_TO_TURN, "ok": True, "picture": {"ok": True, "taken": "2.8 s after they said it"}, "state": "started"}
        if row.get("found"):
            told["found"] = row["found"]
        call = {"id": f"call_{at}_0", "type": "function",
                "function": {"name": "point_light", "arguments": json.dumps({"toward": toward, "say": say})}}
        return [{"role": "assistant", "content": None, "tool_calls": [call]},
                {"role": "tool", "tool_call_id": call["id"], "content": [
                    {"type": "text", "text": json.dumps(told)},
                    {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + row["picture"]}}]}]

    def turn(row):
        """Where the look says it is: the turn it asks for, and what the talk is told."""
        picture = {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + row["picture"]}}
        question = turns.replace("{asked}", json.dumps(f"Can you light my {row['thing']}?"))
        sent = {"messages": [{"role": "system", "content": question}, {"role": "user", "content": [picture]}],
                "max_tokens": 300, "model": os.environ["TALK"], "stream": False} | json.loads(os.environ.get("EXTRA", "{}"))
        text = asked(sent).get("content") or ""
        found = json.loads(text[text.index("{"):text.rindex("}") + 1])
        # As `pai-mind` takes it (`asked_otherwise`): only a side that the function knows, and that it doesn't light already, is a turn.
        toward = (found.get("again") or {}).get("toward")
        return (toward if toward in ("left", "right") else None), found["tell"]

    def play(row):
        if row["side"] == "turns":
            try:
                toward, row["found"] = turn(row)
            except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
                return {"side": "turns", "thing": row["thing"], "where": row["where"], "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}
        sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False, "max_tokens": MOST} | json.loads(os.environ.get("EXTRA", "{}"))
        sent["messages"][-1]["content"] = f"Can you light my {row['thing']}?"
        sent["messages"][-1:-1] = BEFORE
        if row["where"] == "turned":
            # The first look of the same thing had it on the left (the row of the same thing, two before).
            first = next(one for one in rows if one["thing"] == row["thing"] and one["where"] == "left")
            sent["messages"] += looked(1, "ahead", "Let me look.", first | ({"found": finds[id(first)]} if row.get("found") else {}))
            sent["messages"] += looked(2, "left", "A bit over.", row)
        else:
            sent["messages"] += looked(1, "ahead", "Let me look.", row)
        shown = {"side": row["side"], "thing": row["thing"], "where": row["where"]} | ({"found": row["found"]} if row.get("found") else {})
        try:
            message = asked(sent)
            calls = [(one["function"]["name"], json.loads(one["function"]["arguments"] or "{}")) for one in message.get("tool_calls") or []]
        except (OSError, ValueError, KeyError) as error:
            return {**shown, "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}
        answer = (message.get("content") or "").strip()
        if row["side"] == "turns":
            there = {"left": "left", "right": "right"}.get(row["where"])
            again = any(name == "point_light" for name, _ in calls) or "[point_light" in answer
            return {**shown, "turned": toward, "answer": answer, "calls": calls, "right": toward == there and not again}
        return {**shown, "answer": answer, "calls": calls, "right": right(row, calls)}

    finds = {id(row): find(row) for row in rows} if "found" in sides else {}
    # One with no answer is left out: on a lamp the talk is told then that it couldn't be checked.
    todo = [row | {"side": side} | ({"found": finds[id(row)]} if side == "found" else {})
            for side in sides for _ in range(runs) for row in rows
            if (side == "note" or side == "found" and finds[id(row)] or side == "turns" and row["where"] != "turned")]
    played, in_a_row = [], 0
    for row in todo:
        one = play(row)
        played.append(one)
        print(json.dumps(one, ensure_ascii=False), flush=True)
        in_a_row = in_a_row + 1 if "failed" in one else 0
        if in_a_row == 2 or "HTTPError" in one.get("failed", ""):
            print("two in a row failed, or one was refused: the count ends here")
            break
        if in_a_row:
            time.sleep(60)
    print("\n| side | where it lies | right | failed |\n|---|---|---:|---:|")
    for side in sides:
        for where in ("ahead", "left", "right", "away", "turned"):
            some = [one for one in played if (one["side"], one["where"]) == (side, where)]
            print(f"| {side} | {where} | {sum(one.get('right', False) for one in some)} of {len(some)} | {sum('failed' in one for one in some)} |")


if __name__ == "__main__":
    main()
