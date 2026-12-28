#!/usr/bin/env python3
"""The quiet night in Bench M2's shorter texts of the talk's functions, beside today's: does it still come, and with times the lamp takes?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B shorter.py [--out FILE]
    python3 -B shorter.py --check        sends nothing

`short8.json` is the texts of `bench-m2/functions-told-once` as core-loop-m2's `limits.py` has them; `light` stays as today. `quiet_at_night` came after
them, so its line there is Reviewer 6's (#13038, 8144171995), and nobody has counted it. The forty lines of `count.py`, each with both texts in turn,
the look back too. The talk isn't told its night in either: that isn't in the build of 28 December, 20:00.
The bars, written before any run: `short` asks for it at most one less often than `today`; the lines that only look so 20 of 20; and no value in a form
that the lamp refuses. Else the setting's old words go in, with the form of the times.

Run (28 Dec, 15:47): asks for it 17 of 20, today's 16. Only looks so 20 of 20, both. No value that the lamp refuses. All three hold.
"""

import argparse
import collections
import json
import os
import re
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402

LINE = ('quiet_at_night: every night from one time to another, as "22:00-07:00", light and voice stay low and you say nothing by yourself; off for no such '
        "night at all. For tonight alone change the light or the volume. No times said: ask, or offer 22:00 to 07:00.")


def bodies():
    today = count.request()
    short = json.loads(json.dumps(today))
    texts = {tool["function"]["name"]: tool for tool in json.loads((HERE / "short8.json").read_text())}
    setting = texts["set_setting"]["function"]
    before, work, after = setting["description"].partition("work_goes_to, ")
    assert work and count.NAME not in before + after
    setting["description"] = f"{before}{LINE} {work}{after}"
    names = setting["parameters"]["properties"]["name"]["enum"]
    names.insert(names.index("work_goes_to"), count.NAME)
    short["tools"] = [tool if (name := tool["function"]["name"]) == "light" else texts.get(name, tool) for tool in short["tools"]]
    return {"today": today, "short": short}


def refused(calls):
    """A value for the quiet night that `Setting::takes` refuses."""
    values = [str(args.get("value")) for name, args in calls if name == "set_setting" and args.get("name") == count.NAME]
    hour = r"([01]\d|2[0-3]):[0-5]\d"
    return any(value != "off" and not re.fullmatch(f"{hour}-{hour}", value) for value in values)


def calls_of(message):
    return [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    count.check()
    both, rows = bodies(), [row for row in count.rows() if not row.get("times")]
    if args.check:
        night = lambda value: [("set_setting", {"name": count.NAME, "value": value})]  # noqa: E731
        assert refused(night("22:00 to 07:00")) and not refused(night("22:00-07:00")) and not refused(night("off")) and refused(night("24:00-07:00"))
        print(len(rows) * 2, "lines;", {way: len(json.dumps(body["tools"])) for way, body in both.items()}, "letters of functions")
        return
    keep, sums, in_a_row = args.out.open("w") if args.out else None, collections.Counter(), 0
    for at, row in enumerate(rows):
        for way in ("today", "short") if at % 2 else ("short", "today"):
            sent = json.loads(json.dumps(both[way])) | {"model": os.environ["TALK"], "stream": False, "max_tokens": count.MOST} | json.loads(os.environ.get("EXTRA", "{}"))
            sent["messages"][-1:] = [*count.BEFORE, {"role": "user", "content": row["said"]}]
            out = {**row, "way": way}
            try:
                message = count.ask(sent, 20 if count.USED["calls"] else 60)
                out["answer"], out["calls"] = (message.get("content") or "").strip(), calls_of(message)
                if out["answer"] and not out["calls"]:
                    out["first"] = []
                    out["calls"] = calls_of({"tool_calls": count.look_back(sent, row["said"], out["answer"], out)})
                out["right"], out["refused"] = count.right(row, out["answer"], out["calls"]), refused(out["calls"])
                kind, in_a_row = "asks for it" if row["asks"] else "only looks so", 0
                sums[way, kind, "right"] += out["right"]
                sums[way, kind, "of"] += 1
                sums[way, "a value the lamp refuses", "right"] += out["refused"]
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
    print("\n| | today | short |\n|---|---:|---:|")
    for kind in ("asks for it", "only looks so"):
        print(f"| {kind} | " + " | ".join(f"{sums[way, kind, 'right']} of {sums[way, kind, 'of']}" for way in ("today", "short")) + " |")
    print("| a value the lamp refuses | " + " | ".join(str(sums[way, "a value the lamp refuses", "right"]) for way in ("today", "short")) + " |")
    print("Used: " + ", ".join(f"{name} {number}" for name, number in count.USED.items()))


if __name__ == "__main__":
    main()
