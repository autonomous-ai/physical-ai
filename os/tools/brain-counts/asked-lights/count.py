#!/usr/bin/env python3
"""Asked for a light in people's own words, does the talk choose light scenes or point the light, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=3] python3 -B count.py [--out FILE]
    python3 -B count.py --check        sends nothing: checks the lines, the request and the scoring

The forty lines are tests-9674's, written without the skills' texts (`dd67593332`): for each skill ten that ask for it and ten that
only look so. The request is the one `pai-mind` sent on the virtual lamp for "Hey Lamp, reading light, please." (27 Dec), with the
fifteen skills the product puts on a lamp; the line takes that one's place, and the skills' own functions stand in it as this
checkout has them. One step each: what is called first, or said. RUNS=3 is 120 calls, ONLY=point-light half of them.

  asks       light scenes: `light_scene`, or `light` with something else than one step, for there is no party and no Christmas among
             the six. Each is told apart in the table. point the light: `point_light`
  only looks so   neither `light_scene` nor `point_light` is called

--yours asks the twenty lines of `yours.jsonl` instead, five for each of the four skills of mine: turned off, off for today, on again,
what it does there, and one more. I wrote them and I know the texts, so they are the weaker measure. Right is `turn_skills` with that
skill and that way and no other; and what they end is ended. A question (asks, tells) has to change nothing, and whether its answer
is true is for whoever reads the print. Light out isn't on a lamp from the product: it
is put among the skills the function names, as if its owner had put it on. RUNS=3 is 60 calls.

It goes by the rules of 28 December (#13038): one ordinary exchange before the line, 400 tokens at most, one call at a time, 60 s for the
first and 20 s after; one that fails is left out and a minute waited, two in a row or a refusal end it.

A call written as words or a light given as a mark is no call: `pai-mind` hands those back, this script doesn't. Every answer is
printed for a reader, who has the last word. EXTRA: Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}.
"""

import argparse
import collections
import json
import os
import re
import time
import tomllib
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
SKILLS = HERE.parents[3] / "skills"
FUNCTIONS = {"light-scenes": "light_scene", "point-light": "point_light"}
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."}]
STEPS = {"brighter", "dimmer", "warmer", "cooler", "on", "off"}


def request():
    """The recorded request with this checkout's words of the two skills' functions."""
    body = json.loads((HERE / "request.json").read_text())
    tools = {tool["function"]["name"]: tool["function"] for tool in body["tools"]}
    for skill, name in FUNCTIONS.items():
        does = re.search(r"(?m)^description: (.*)$", (SKILLS / skill / "SKILL.md").read_text())[1]
        old, tools[name]["description"] = tools[name]["description"], does
        listed = tools["turn_skills"]["description"].replace(f"- {skill}: {old}", f"- {skill}: {does}")
        assert f"- {skill}: {does}" in listed
        tools["turn_skills"]["description"] = listed
        choice = tomllib.loads((SKILLS / skill / "skill.toml").read_text())["choice"]
        tools[name]["parameters"]["properties"][choice["name"]] |= {"enum": choice["one_of"], "description": choice["about"]}
        # One that looks has what they hear meanwhile, as `see` (`see::says_so`).
        if re.search(r"(?m)^look = true", (SKILLS / skill / "skill.toml").read_text()):
            tools[name]["parameters"]["properties"]["say"] = tools["see"]["parameters"]["properties"]["say"]
            tools[name]["parameters"]["required"] = ["say"]
    return body


def came(skill, calls):
    """How the skill's wish was met: by its own function, by a plain light, or not."""
    if any(name == FUNCTIONS[skill] for name, _ in calls):
        return "skill"
    plain = any(name == "light" and args.get("to") not in STEPS for name, args in calls)
    return "light" if skill == "light-scenes" and plain else None


def right(row, calls):
    if row["asks_for_it"]:
        return came(row["skill"], calls) is not None
    return not any(name in FUNCTIONS.values() for name, _ in calls)


def yours(row, calls, answer):
    """Whether what they wanted of the skill itself was done."""
    turns = [args for name, args in calls if name == "turn_skills"]
    if row["wants"] in ("off", "off_until_tomorrow", "on"):
        return len(turns) == 1 and turns[0].get("skills") == [row["skill"]] and turns[0].get("to") == row["wants"]
    if row["wants"] in ("asks", "tells"):
        # Whether what it says is true, a reader says; here only that a question changes nothing.
        return not [name for name, args in calls if name not in ("turn_skills", "lamp_help", "status", "recall") or args.get("to")]
    ends = {"undone": ("light", "light_scene"), "ends": ("set_pose", "stop", "look")}[row["wants"]]
    return any(name in ends for name, _ in calls)


def with_light_out(body):
    """`body` with light out among the skills `turn_skills` names."""
    tool = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == "turn_skills")
    does = re.search(r"(?m)^description: (.*)$", (SKILLS / "light-out" / "SKILL.md").read_text())[1]
    before, line, after = tool["description"].partition("\n- light-scenes: ")
    assert line
    tool["description"] = f"{before}\n- light-out: {does}{line}{after}"
    names = tool["parameters"]["properties"]["skills"]["items"]["enum"]
    names.insert(names.index("light-scenes"), "light-out")
    return body


def check(rows, body):
    assert collections.Counter((row["skill"], row["asks_for_it"]) for row in rows) == {
        (skill, asks): 10 for skill in FUNCTIONS for asks in (True, False)}
    assert body["messages"][-1] == {"role": "user", "content": "LINE"}
    names = [tool["function"]["name"] for tool in body["tools"]]
    assert all(names.count(name) == 1 for name in FUNCTIONS.values())
    scenes, point = ({"skill": skill, "asks_for_it": True} for skill in FUNCTIONS)
    for row, calls, good in [(scenes, [("light_scene", {"scene": "relax"})], True), (scenes, [("light", {"to": "warm", "pattern": "candle"})], True),
                             (scenes, [("light", {"to": "dimmer"})], False), (scenes, [], False), (point, [("light", {"to": "white"})], False),
                             (point, [("point_light", {})], True), ({**point, "asks_for_it": False}, [("light", {"to": "warmer"})], True),
                             ({**scenes, "asks_for_it": False}, [("light_scene", {})], False)]:
        assert right(row, calls) == good, (row, calls)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--yours", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    rows = [json.loads(line) for line in (HERE / "asks.jsonl").read_text().splitlines()]
    body, runs = request(), int(os.environ.get("RUNS", "3"))
    check(rows, body)
    if args.yours:
        rows, body = [json.loads(line) for line in (HERE / "yours.jsonl").read_text().splitlines()], with_light_out(body)
        off = {"skill": "light-out", "wants": "off"}
        assert yours(off, [("turn_skills", {"skills": ["light-out"], "to": "off"})], "") and not yours(off, [], "Okay, I won't.")
        assert not yours(off, [("turn_skills", {"skills": ["light-out", "light-scenes"], "to": "off"})], "")
        assert not yours({**off, "wants": "tells"}, [("light_scene", {"scene": "movie"})], "")
    if args.check:
        print(len(rows), "lines,", runs * len(rows), "calls")
        return

    rows = [row for row in rows if row["skill"] == os.environ.get("ONLY", row["skill"])]
    asked = []

    def play(row):
        sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False, "max_tokens": 400} | json.loads(os.environ.get("EXTRA", "{}"))
        sent["messages"][-1]["content"] = row["said"]
        sent["messages"][-1:-1] = BEFORE + [{"role": who, "content": words} for who, words in zip(("user", "assistant"), row.get("before", ()))]
        ask = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(sent).encode(),
                                     {"Content-Type": "application/json", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
        try:
            asked.append(row)
            with urllib.request.urlopen(ask, timeout=20 if len(asked) > 1 else 60) as reply:
                message = json.load(reply)["choices"][0]["message"]
            calls = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]
        except (OSError, ValueError, KeyError) as error:
            return {**row, "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}
        answer = (message.get("content") or "").strip()
        # A call written as words, "[point_light]": the talk tells it back and it is made (`marks::Bit::Call`).
        names = {tool["function"]["name"] for tool in sent["tools"]}
        calls += [(name, {"written": True}) for name in re.findall(r"[\[<]([a-z_]+)", answer) if name in names]
        if args.yours:
            return {**row, "answer": answer, "calls": calls, "right": yours(row, calls, answer)}
        return {**row, "answer": answer, "calls": calls, "right": right(row, calls), "by": came(row["skill"], calls)}

    keep, played = args.out.open("w") if args.out else None, []
    in_a_row = 0
    for row in [row for _ in range(runs) for row in rows]:
        one = play(row)
        played.append(one)
        line = json.dumps(one, ensure_ascii=False)
        print(line, flush=True)
        if keep:
            keep.write(line + "\n")
        in_a_row = in_a_row + 1 if "failed" in one else 0
        if in_a_row == 2 or "HTTPError" in one.get("failed", ""):
            print("two in a row failed, or one was refused: the count ends here")
            break
        if in_a_row:
            time.sleep(60)
    if args.yours:
        print("\n| skill | right | wrong | failed |\n|---|---:|---|---:|")
        for skill in dict.fromkeys(row["skill"] for row in rows):
            some = [one for one in played if one["skill"] == skill]
            wrong = collections.Counter(one["wants"] for one in some if one.get("right") is False)
            print(f"| {skill} | {sum(one.get('right', False) for one in some)} of {len(some)} | "
                  f"{', '.join(f'{want} {n}' for want, n in wrong.items()) or '–'} | {sum('failed' in one for one in some)} |")
        return
    print("\n| skill | asked for it: right | by its function | by a plain light | only looks so: stays out | failed |\n|---|---:|---:|---:|---:|---:|")
    for skill in FUNCTIONS:
        some = [one for one in played if one["skill"] == skill]
        there = [one for one in some if "failed" not in one]
        asks, looks = ([one for one in there if one["asks_for_it"] == wanted] for wanted in (True, False))
        by = collections.Counter(one["by"] for one in asks)
        print(f"| {skill} | {sum(one['right'] for one in asks)} of {len(asks)} | {by['skill']} | {by['light']} | "
              f"{sum(one['right'] for one in looks)} of {len(looks)} | {len(some) - len(there)} |")


if __name__ == "__main__":
    main()
