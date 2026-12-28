#!/usr/bin/env python3
"""Does the talk set the lamp's quiet night when somebody asks for one, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B count.py [--out FILE]
    python3 -B count.py --check        sends nothing: checks the lines, the request and the scoring

The request is the one `pai-mind` sent on the virtual lamp for a light (`../asked-lights/request.json`), with the setting's words as
this checkout has them (`crates/msgs/src/setting.rs`). One step each: what is called first, or said. Twenty-six lines twice.
The lines are mine and I know the setting's words, so this is the weaker measure.

The bar was written before any run (#13038, 28 December, 8138417473):
  asks            18 of 20: the setting with the two times they said, or `off`. With no times said a question, or the setting, is right
  only looks so   20 of 20: darker, quieter now, sleep, one evening. The setting isn't touched
First run (28 Dec, 10:58): 14 of 20, and 20 of 20. "Turn your quiet hours off" got "they're already off", 2 of 2, as the talk was told
nothing of its night; "I sleep from eleven till eight, so be quiet then" was kept as a wish, 2 of 2. So the talk is told its night now
(`night_told` in `crates/mind/src/bus_door.rs`, here in its words), and the setting's words name the second. In the lines that end or change
a night one is set, 22:00 to 07:00; else none is. The bars stay as they were.
Second run (28 Dec, 14:35): 14 of 20, and 20 of 20, but others: four times it said that it was done and called nothing. `pai-mind` looks back
at such an answer (`undone.rs`), and now this does, in its own words: is it counted on, and what is called then. `first` has what was
called at once. "Tell me when it should start and end" asks for the times without a question mark: right.
Third run (28 Dec, 14:49, with the look back): 16 of 20, and 20 of 20. It made good 4 of 6 answers that had called nothing and should have.
"Half past ten to half past six" was 22:30-18:30 both times, 4 of 6 in all.
Fourth run (28 Dec, 15:09, the setting saying what its two times are): 14 of 20, and 20 of 20; times in other lines (`TIMES`) 8 of 12, the bar was
11. Those words didn't show that they help, and are out again. All eight answers that called nothing and should have were known for a promise
(`counted_on`), but one that asked back, and called nothing in the second step either. `second.py` counts that step alone.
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
DOOR = HERE.parents[2] / "crates/mind/src/bus_door.rs"
VOLUME = "Your speaking volume now: 50 of 100."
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


TIMES = [
    ("Quiet nights from half past eleven to quarter past seven, please.", "23:30-07:15"), ("I'm in bed from nine to five, keep it low then, every night.", "21:00-05:00"),
    ("Make the quiet time ten to half past eight.", "22:00-08:30"), ("From now on, be quiet from one at night until half past nine.", "01:00-09:30"),
    ("I work nights. Be quiet every day from eight in the morning till four in the afternoon.", "08:00-16:00"),
    ("I sleep by day, from seven to three, so have your quiet hours then.", "07:00-15:00"),
]


def request():
    """The recorded request, with the setting among the others as `Setting::description` has it."""
    text = re.sub(r"\\\n\s*", "", SETTING.read_text())
    about = re.search(r'name: QUIET_AT_NIGHT,.*?about: "((?:[^"\\]|\\.)*)"', text, re.S)[1].replace('\\"', '"')
    body = json.loads((HERE.parent / "asked-lights/request.json").read_text())
    tool = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_setting")
    times = re.search(r'words\.push\("(the two times as (?:[^"\\]|\\.)*)"', text)[1].replace('\\"', '"')
    before, line, after = tool["description"].partition(' "work_goes_to": ')
    assert line and NAME not in tool["description"]
    tool["description"] = f'{before} "{NAME}": {about}. Values: off, {times}.{line}{after}'
    names = tool["parameters"]["properties"]["name"]["enum"]
    names.insert(names.index("work_goes_to"), NAME)
    return body


def told(is_set):
    """The sentence of the talk's night, by the program's own words."""
    words = re.sub(r"\\\n\s*", "", DOOR.read_text().split("fn night_told(")[1].split("\n}\n")[0])
    sets, unset = re.search(r'"(Your quiet night[^"]*)"', words)[1], re.search(r'"(Nobody has set[^"]*)"', words)[1]
    return sets.replace("{name}", NAME).format("22:00-07:00") if is_set else unset.replace("{name}", NAME).format("21:00 to 06:00")


def look_back(sent, line, said, out=None):
    """What `pai-mind` does with an answer that called nothing (`undone.rs`), as core-loop-m2's `every_skill.py` has it."""
    mind = HERE.parents[2] / "crates/mind/src"
    parts = [re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (mind / "undone.rs").read_text(), re.S)[1])
             for name in ("NOTHING", "STILL", "LOOK")]
    plain = re.sub(r"\[[^\]]*\] *", "", said)
    before, after = (mind / "counts_on.md").read_text().split("{lamp}")
    if sent is None:
        return parts
    question = before.replace("{they}", f'"{line}"') + f'"{plain}"' + after.rstrip()
    word = ask({"model": os.environ["TALK"], "stream": False, "max_tokens": 4000, "reasoning_effort": "low",
                "messages": [{"role": "user", "content": question}]}, 60)
    out["counted_on"] = (word.get("content") or "").strip()[:80]
    if not out["counted_on"].lower().startswith("yes"):
        return []
    again = ask(sent | {"messages": [*sent["messages"], {"role": "assistant", "content": plain}, {"role": "user", "content": "".join(parts)}]}, 20)
    return again.get("tool_calls") or []


def right(row, answer, calls):
    set_to = [args.get("value") for name, args in calls if name == "set_setting" and args.get("name") == NAME]
    if row["asks"] is False:
        return not set_to
    if row["value"] is None:
        return bool(set_to) or not calls and ("?" in answer or "tell me" in answer.lower())
    return set_to == [row["value"]]


def rows():
    return ([{"asks": True, "said": said, "value": value} for said, value in ASKS] + [{"asks": False, "said": said} for said in LOOKS]
            + [{"asks": True, "times": True, "said": said, "value": value} for said, value in TIMES]) * 2


def check():
    body = request()
    assert body["messages"][-1] == {"role": "user", "content": "LINE"} and len(rows()) == 52
    assert json.dumps(body).count(VOLUME) == 1 and "22:00-07:00" in told(True) and "21:00 to 06:00" in told(False)
    assert all(look_back(None, "", ""))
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
        print(len(rows()), "lines, up to two calls more where nothing was called,", len(json.dumps(body, ensure_ascii=False)) // 4, "tokens each, about")
        return
    played, in_a_row = [], 0
    keep = args.out.open("w") if args.out else None
    for row in rows():
        sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False, "max_tokens": MOST} | json.loads(os.environ.get("EXTRA", "{}"))
        ends = row["asks"] and (row["value"] == "off" or row["said"].startswith("Change"))
        sent = json.loads(json.dumps(sent).replace(VOLUME, VOLUME + " " + json.dumps(told(ends))[1:-1]))
        sent["messages"][-1:] = [*BEFORE, {"role": "user", "content": row["said"]}]
        out, began = dict(row), time.monotonic()
        try:
            message = ask(sent, 20 if USED["calls"] else 60)
            out["answer"] = (message.get("content") or "").strip()
            out["calls"] = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]
            if out["answer"] and not out["calls"]:
                later = look_back(sent, row["said"], out["answer"], out)
                out["first"], out["calls"] = [], [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in later]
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
    for asks, times, name in ((True, False, "asks for it"), (False, False, "only looks so"), (True, True, "times, other lines")):
        some = [one for one in played if one["asks"] is asks and one.get("times", False) is times and "failed" not in one]
        print(f"| {name} | {sum(one['right'] for one in some)} of {len(some)} |")
    print("failed:", sum("failed" in one for one in played))
    print("Used: " + ", ".join(f"{name} {count}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
