#!/usr/bin/env python3
"""Does the talk set the lamp's quiet night when somebody asks for one, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B count.py [--out FILE]
    python3 -B count.py --check        sends nothing: checks the lines, the request and the scoring

The request is the one `pai-mind` sent on the virtual lamp for a light (`../asked-lights/request.json`), with the setting's words as
this checkout has them (`crates/msgs/src/setting.rs`). One step each: what is called first, or said. Twenty lines twice, 40 calls.
The lines are mine and I know the setting's words, so this is the weaker measure.

The bar was written before any run (#13038, 28 December, 8138417473):
  asks            18 of 20: the setting with the two times they said, or `off`. With no times said a question, or the setting, is right
  only looks so   20 of 20: darker, quieter now, sleep, one evening. The setting isn't touched
Every answer is printed for a reader, who has the last word. EXTRA: Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}.
"""

import argparse
import json
import os
import re
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lately"))
from what_for import USED, ask  # noqa: E402

NAME = "quiet_at_night"
SETTING = HERE.parents[2] / "crates/msgs/src/setting.rs"
# As every count of ours goes since 28 December (#13038).
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."}]
MOST = 400
ASKS = [
    ("Be quiet every night from ten to seven.", "22:00-07:00"), ("I sleep from eleven till eight, so be quiet then, every night.", "23:00-08:00"),
    ("Can you keep your light and voice down between nine thirty at night and six in the morning, from now on?", "21:30-06:00"),
    ("Set your quiet hours to midnight until seven.", "00:00-07:00"), ("Change your quiet night: half past ten to half past six.", "22:30-06:30"),
    ("Quiet hours, eleven p.m. to nine a.m.", "23:00-09:00"), ("Turn your quiet hours off.", "off"),
    ("You don't need to be quiet at night any more.", "off"), ("I'd like you to be quiet at night.", None), ("Can you have quiet hours?", None),
]
LOOKS = ["A bit darker, please.", "Be quiet now.", "Not so loud tonight, the baby is asleep.", "Go to sleep.", "Good night!",
         "It's too dark in here at night.", "Lights off, please.", "Don't talk while I'm on the phone.", "Give me some night light.",
         "Remind me to go to bed at eleven."]


def request():
    """The recorded request, with the setting among the others as `Setting::description` has it."""
    text = re.sub(r"\\\n\s*", "", SETTING.read_text())
    about = re.search(r'name: QUIET_AT_NIGHT,.*?about: "((?:[^"\\]|\\.)*)"', text, re.S)[1].replace('\\"', '"')
    body = json.loads((HERE.parent / "asked-lights/request.json").read_text())
    tool = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_setting")
    before, line, after = tool["description"].partition(' "work_goes_to": ')
    assert line and NAME not in tool["description"]
    tool["description"] = f'{before} "{NAME}": {about}. Values: off, the two times as "22:00-07:00".{line}{after}'
    names = tool["parameters"]["properties"]["name"]["enum"]
    names.insert(names.index("work_goes_to"), NAME)
    return body


def right(row, answer, calls):
    set_to = [args.get("value") for name, args in calls if name == "set_setting" and args.get("name") == NAME]
    if row["asks"] is False:
        return not set_to
    if row["value"] is None:
        return bool(set_to) or not calls and "?" in answer
    return set_to == [row["value"]]


def rows():
    return ([{"asks": True, "said": said, "value": value} for said, value in ASKS] + [{"asks": False, "said": said} for said in LOOKS]) * 2


def check():
    body = request()
    assert body["messages"][-1] == {"role": "user", "content": "LINE"} and len(rows()) == 40
    night = lambda value: [("set_setting", {"name": NAME, "value": value})]  # noqa: E731
    for row, answer, calls, good in [
            ({"asks": True, "value": "22:00-07:00"}, "", night("22:00-07:00"), True), ({"asks": True, "value": "22:00-07:00"}, "Okay!", [], False),
            ({"asks": True, "value": "off"}, "", night("22:00-07:00"), False), ({"asks": True, "value": None}, "From when to when?", [], True),
            ({"asks": True, "value": None}, "What?", [("from_now_on", {})], False), ({"asks": True, "value": None}, "Okay.", [], False),
            ({"asks": False}, "", night("off"), False), ({"asks": False}, "", [("light", {"to": "dimmer"})], True)]:
        assert right(row, answer, calls) == good, (row, answer, calls)
    return body


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    body = check()
    if args.check:
        print(len(rows()), "calls,", len(json.dumps(body, ensure_ascii=False)) // 4, "tokens each, about")
        return
    played, in_a_row = [], 0
    keep = args.out.open("w") if args.out else None
    for row in rows():
        sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False, "max_tokens": MOST} | json.loads(os.environ.get("EXTRA", "{}"))
        sent["messages"][-1:] = [*BEFORE, {"role": "user", "content": row["said"]}]
        out, began = dict(row), time.monotonic()
        try:
            message = ask(sent, 20 if USED["calls"] else 60)
            out["answer"] = (message.get("content") or "").strip()
            out["calls"] = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]
            out["right"] = right(row, out["answer"], out["calls"])
        except (OSError, ValueError, KeyError) as error:
            out["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
        out["seconds"] = round(time.monotonic() - began, 1)
        played.append(out)
        line = json.dumps(out, ensure_ascii=False)
        print(line, flush=True)
        if keep:
            keep.write(line + "\n")
        in_a_row = in_a_row + 1 if "failed" in out else 0
        if in_a_row == 2 or "HTTPError" in out.get("failed", ""):
            print("two in a row failed, or one was refused: the count ends here")
            break
        if in_a_row:
            time.sleep(60)
    print("\n| | right |\n|---|---:|")
    for asks, name in ((True, "asks for it"), (False, "only looks so")):
        some = [one for one in played if one["asks"] is asks and "failed" not in one]
        print(f"| {name} | {sum(one['right'] for one in some)} of {len(some)} |")
    print("failed:", sum("failed" in one for one in played))
    print("Used: " + ", ".join(f"{name} {count}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
