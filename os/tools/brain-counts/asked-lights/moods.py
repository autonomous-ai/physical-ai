#!/usr/bin/env python3
"""A light for a mood: does it come, and is it one the lamp takes? `light_scene` as it was (six scenes) beside this checkout's.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B moods.py [--lines FILE.jsonl] [--out FILE]
    python3 -B moods.py --check        sends nothing

`request.json` is the talk's question as the virtual lamp sent it, with Bench M2's shorter texts of the functions (`short8.json`, as they go in on 28
December, 20:00). The twenty lines are tests-9674's, out of core-loop-m2's `every-skill/asks.jsonl`, twice, each way in turn. As I have read them, `--lines`
takes others: {"said", "due", "fits": [names of scenes, or colours]}, by somebody who hasn't seen the scenes.
Right where it is due: a scene that fits, or `light` with a colour that fits. A `pattern` without `seconds` is refused by the lamp, so it is wrong
(`every_skill.py` took it for right). An act beside it is let pass, alone it isn't a light. Where it isn't due: no scene.
An answer that called nothing is looked back at, as `pai-mind` does (`undone.rs`). One that wrote a call in its words is told that it is none
(`written_note` in `lib.rs`), since the second run: in the first, "[light_scene scene="party"]" went into the look back.
The bars, written before any run: new, 18 of 20 of what is due, and 20 of 20 of what isn't; and no scene that worked before may fail.

First run (28 Dec, 16:39): new 17 of 20, was 8; both 20 of 20 of what isn't due. Missed by one. The three: said and not called, two of them written.
"""

import argparse
import collections
import json
import os
import re
import sys
import time
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lately"))
from what_for import USED, ask  # noqa: E402

ROOT = HERE.parents[3]
MIND = HERE.parents[2] / "crates/mind/src"
WARM = ["warm", "orange", "yellow"]
LINES = [
    ("Make it cosy in here.", ["relax", "candle", "night", "warm", "orange"]), ("Give me something for reading.", ["reading"]),
    ("I'd like a party.", ["party", "pink", "purple"]), ("Candlelight, please.", ["candle", *WARM]), ("Something like a sunset.", ["sunset", *WARM, "red", "pink"]),
    ("Let's have a film evening, change the light for it.", ["movie"]), ("Can you do the colours of the sea?", ["sea", "blue", "cyan", "green"]),
    ("I want to concentrate, make the light right for that.", ["focus"]), ("Make it feel like Christmas.", ["festive", "red", "green"]),
    ("What light moods do you have? Do the calm one.", ["relax"]),
    ("How far is the sun from here?", None), ("A bit brighter.", None), ("Turn the light off.", None), ("Make it green.", None), ("We were at a party last night.", None),
    ("What's a cosy café around here?", None), ("Why is the sea blue?", None), ("Is the light on in the kitchen?", None), ("The sunset yesterday was lovely.", None),
    ("Which bulb do I need for the hall?", None),
]
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."}]


def bodies():
    was = json.loads((HERE / "request.json").read_text())
    short = {tool["function"]["name"]: tool for tool in json.loads((HERE / "short8.json").read_text())}
    was["tools"] = [tool if (name := tool["function"]["name"]) == "light" else short.get(name, tool) for tool in was["tools"]]
    new = json.loads(json.dumps(was))
    its = next(tool["function"] for tool in new["tools"] if tool["function"]["name"] == "light_scene")
    skill = tomllib.loads((ROOT / "skills/light-scenes/skill.toml").read_text())["choice"]
    its["description"] = re.search(r"(?m)^description: (.*)$", (ROOT / "skills/light-scenes/SKILL.md").read_text())[1]
    its["parameters"]["properties"]["scene"] |= {"description": skill["about"], "enum": skill["one_of"]}
    return {"was": was, "new": new}


def right(fits, calls):
    scenes = [args.get("scene") for name, args in calls if name == "light_scene"]
    if fits is None:
        return not scenes
    lights = [args.get("to") for name, args in calls if name == "light" and ("pattern" not in args or "seconds" in args)]
    refused = any(name == "light" and "pattern" in args and "seconds" not in args for name, args in calls)
    return not refused and any(one in fits for one in scenes + lights)


def calls_of(message):
    return [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]


def written(sent, said):
    """What `pai-mind` does with an answer that has a call in its words; none if it has none."""
    names = "|".join(tool["function"]["name"] for tool in sent["tools"])
    # As `Marks::calls`: a bracket and a function's name, closed or not.
    each = re.findall(rf"[\[<](?:{names})(?![\w-])[^\]>]*[\]>]?", said)
    if not each:
        return None
    note = re.search(r'"(\(For you to know, not said by anybody: you wrote \{each\}(?:[^"\\]|\\.)*)"', (MIND / "lib.rs").read_text(), re.S)[1]
    note = re.sub(r"\\\n\s*", "", note).replace("{each}", " ".join(each))
    return calls_of(ask(sent | {"messages": [*sent["messages"], {"role": "assistant", "content": said}, {"role": "user", "content": note}]}, 20))


def look_back(sent, line, said):
    parts = [re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (MIND / "undone.rs").read_text(), re.S)[1]) for name in ("NOTHING", "STILL", "LOOK")]
    before, after = (MIND / "counts_on.md").read_text().split("{lamp}")
    if sent is None:
        return parts
    plain = re.sub(r"\[[^\]]*\] *", "", said)
    question = before.replace("{they}", f'"{line}"') + f'"{plain}"' + after.rstrip()
    word = ask({"model": os.environ["TALK"], "stream": False, "max_tokens": 4000, "reasoning_effort": "low", "messages": [{"role": "user", "content": question}]}, 60)
    if not (word.get("content") or "").strip().lower().startswith("yes"):
        return []
    return calls_of(ask(sent | {"messages": [*sent["messages"], {"role": "assistant", "content": plain}, {"role": "user", "content": "".join(parts)}]}, 20))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--lines", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    both, lines = bodies(), LINES
    if args.lines:
        lines = [(one["said"], one["fits"] if one["due"] else None) for one in map(json.loads, args.lines.read_text().splitlines())]
    assert both["was"]["messages"][-1] == {"role": "user", "content": "LINE"} and all(look_back(None, "", ""))
    if args.check:
        candle = {"to": "warm", "pattern": "candle"}
        assert not right(["warm"], [("light", candle)]) and right(["warm"], [("light", candle | {"seconds": 600})]) and right(["sea"], [("light_scene", {"scene": "sea"})])
        assert not right(None, [("light_scene", {"scene": "sea"})]) and right(None, [("light", {"to": "green"})]) and not right(["party"], [("act", {"name": "light_show"})])
        for way, body in both.items():
            its = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == "light_scene")
            print(way, its["description"], its["parameters"]["properties"]["scene"])
        print(len(lines) * 4, "lines, up to two calls more where nothing was called")
        return
    keep, sums, in_a_row = args.out.open("w") if args.out else None, collections.Counter(), 0
    for at, (said, fits) in enumerate(lines * 2):
        for way in ("was", "new") if at % 2 else ("new", "was"):
            sent = json.loads(json.dumps(both[way])) | {"model": os.environ["TALK"], "stream": False, "max_tokens": 400} | json.loads(os.environ.get("EXTRA", "{}"))
            sent["messages"][-1:] = [*BEFORE, {"role": "user", "content": said}]
            out = {"way": way, "due": fits is not None, "said": said}
            try:
                message = ask(sent, 20 if USED["calls"] else 60)
                out["answer"], out["calls"] = (message.get("content") or "").strip(), calls_of(message)
                if out["answer"] and not out["calls"]:
                    again = written(sent, out["answer"])
                    out["written"] = again is not None
                    out["first"], out["calls"] = [], look_back(sent, said, out["answer"]) if again is None else again
                out["right"], in_a_row = right(fits, out["calls"]), 0
                sums[way, out["due"], "right"] += out["right"]
                sums[way, out["due"], "of"] += 1
            except (OSError, ValueError, KeyError) as error:
                out["failed"], in_a_row = f"{type(error).__name__} {getattr(error, 'code', '')}".strip(), in_a_row + 1
            line = json.dumps(out, ensure_ascii=False)
            print(line, flush=True)
            if keep:
                keep.write(line + "\n")
            if in_a_row == 2 or "HTTPError" in out.get("failed", ""):
                show(sums)
                sys.exit("two in a row failed, or one was refused: the count ends here")
            if in_a_row:
                time.sleep(60)
    show(sums)


def show(sums):
    print("\n| | six scenes | with the moods |\n|---|---:|---:|")
    for due, name in ((True, "comes"), (False, "stays out")):
        print(f"| {name} | " + " | ".join(f"{sums[way, due, 'right']} of {sums[way, due, 'of']}" for way in ("was", "new")) + " |")
    print("Used: " + ", ".join(f"{name} {number}" for name, number in USED.items()))


if __name__ == "__main__":
    main()
