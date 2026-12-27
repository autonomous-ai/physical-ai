#!/usr/bin/env python3
"""Asked for a light in people's own words, does the talk choose light scenes or point the light, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=3] python3 -B count.py [--out FILE]
    python3 -B count.py --check        sends nothing: checks the lines, the request and the scoring

The forty lines are tests-9674's, written without the skills' texts (`dd67593332`): for each skill ten that ask for it and ten that
only look so. The request is the one `pai-mind` sent on the virtual lamp for "Hey Lamp, reading light, please." (27 Dec), with the
fifteen skills the product puts on a lamp; the line takes that one's place, and the skills' own functions stand in it as this
checkout has them. One step each: what is called first, or said. RUNS=3 is 120 calls.

  asks       light scenes: `light_scene`, or `light` with something else than one step, for there is no party and no Christmas among
             the six. Each is told apart in the table. point the light: `point_light`
  only looks so   neither `light_scene` nor `point_light` is called

A call written as words or a light given as a mark is no call: `pai-mind` hands those back, this script doesn't. Every answer is
printed for a reader, who has the last word. EXTRA: Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}.
"""

import argparse
import collections
import concurrent.futures
import json
import os
import re
import tomllib
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
SKILLS = HERE.parents[3] / "skills"
FUNCTIONS = {"light-scenes": "light_scene", "point-light": "point_light"}
STEPS = {"brighter", "dimmer", "warmer", "cooler", "on", "off"}


def request():
    """The recorded request with this checkout's words of the two skills' functions."""
    body = json.loads((HERE / "request.json").read_text())
    for skill, name in FUNCTIONS.items():
        words = re.search(r"(?m)^description: (.*)$", (SKILLS / skill / "SKILL.md").read_text())[1]
        choice = tomllib.loads((SKILLS / skill / "skill.toml").read_text())["choice"]
        tool = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == name)
        tool["description"] = words
        tool["parameters"]["properties"][choice["name"]] |= {"enum": choice["one_of"], "description": choice["about"]}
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
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    rows = [json.loads(line) for line in (HERE / "asks.jsonl").read_text().splitlines()]
    body, runs = request(), int(os.environ.get("RUNS", "3"))
    check(rows, body)
    if args.check:
        print(len(rows), "lines,", runs * len(rows), "calls")
        return

    def play(row):
        sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False} | json.loads(os.environ.get("EXTRA", "{}"))
        sent["messages"][-1]["content"] = row["said"]
        ask = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(sent).encode(),
                                     {"Content-Type": "application/json", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
        try:
            with urllib.request.urlopen(ask, timeout=60) as reply:
                message = json.load(reply)["choices"][0]["message"]
            calls = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]
        except (OSError, ValueError, KeyError) as error:
            return {**row, "failed": f"{type(error).__name__} {getattr(error, 'code', '')}".strip()}
        return {**row, "answer": (message.get("content") or "").strip(), "calls": calls, "right": right(row, calls), "by": came(row["skill"], calls)}

    keep, played = args.out.open("w") if args.out else None, []
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for one in pool.map(play, [row for _ in range(runs) for row in rows]):
            played.append(one)
            line = json.dumps(one, ensure_ascii=False)
            print(line, flush=True)
            if keep:
                keep.write(line + "\n")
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
