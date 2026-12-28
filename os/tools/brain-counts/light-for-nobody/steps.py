#!/usr/bin/env python3
"""Alone, with its light let out, the lamp wished for light 55 times in two hours (Builder 3 on #13038, 28 Dec). Does a step still, once it is told
that it let the light go out itself (contract 0.533)?

    steps.py DAY...                       # how many such steps the record has: asks no model
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... steps.py --ask DAY...      # at most 120 calls, one at a time
    steps.py --test                       # asks nothing, reads nothing

DAY: `day.*.jsonl` of memory's record (packed or not), or a folder of them. They hold what people said: they stay where they are, and only
numbers are printed. Asked are the steps that ended whole with no face in view, were told "Your light now: off", and wished for light: at most
30, spread over the day, without their picture, twice each way:
- `today`  as it was asked
- `told`   with the sentence of `own_light::beside_it` behind the line of its light

Bars, before any call: `today` wishes for light in 15 of 60 or more, or this shows nothing of the fault (one in sixty steps did, and a step asked
again without its picture often wishes for nothing); `told` in at most a quarter as many. TALK is the thinking's model.
"""
import gzip
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[4]
OFF = re.compile(r"(?m)^Your light now: off\b.*$")
NO_FACE = re.compile(r"(?m)^You (see no face now|have seen no face since)")
MOST = 30


def sentence():
    """The very words the program has."""
    text = (ROOT / "os/crates/thought/src/own_light.rs").read_text()
    return re.search(r'true => "(You let your light go out[^"]*?)\\n"', text)[1]


def rows(paths):
    for path in map(Path, paths):
        for file in sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path]:
            with (gzip.open if file.open("rb").read(2) == b"\x1f\x8b" else open)(file, "rt", errors="replace") as lines:
                try:
                    for line in lines:
                        try:
                            yield json.loads(line)
                        except ValueError:
                            continue
                except EOFError:
                    pass    # the row being written


def whole(content, parts):
    """The words of a kept message: as they are, a part by its name, or a list of both."""
    if isinstance(content, list):
        return "\n".join(one if isinstance(one, str) else one.get("text") or parts.get(one.get("part")) or "" for one in content if isinstance(one, (str, dict)))
    return parts.get(content.get("part")) if isinstance(content, dict) else content


def lights(text):
    """Whether the step wished for light: on, brighter or any colour, not less of it."""
    acts = text.split("actions:", 1)[1] if "actions:" in text else ""
    return bool(re.search(r"(?mi)^\s*-\s*light:\s*(?!off\b|dimmer\b)\w", acts))


def steps(paths):
    """The steps in the dark with nobody in view: what each was asked, and whether it wished for light."""
    parts, asked = {}, {}
    for row in rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("round") == 1 and inside.get("messages"):
            asked[row["id"]] = inside["messages"]
        elif row.get("what") == "answered" and row.get("id") in asked and inside.get("ended") == "whole" and inside.get("text"):
            messages = [{**one, "content": whole(one["content"], parts)} for one in asked.pop(row["id"])]
            last = messages[-1]["content"] or ""
            if all(one["content"] for one in messages) and last.startswith("A new moment") and OFF.search(last) and NO_FACE.search(last):
                yield messages, lights(inside["text"])


def told(messages):
    return [*messages[:-1], {**messages[-1], "content": OFF.sub(lambda line: f"{line[0]}\n{sentence()}", messages[-1]["content"], count=1)}]


def test():
    moment = "A new moment (clock).\nYou see no face now. The last one you saw was 39 min ago.\nYour light now: off, the light you asked for.\nMore."
    lines = [{"what": "part", "is": "a", "text": "the record"}]
    for n, (text, acts) in enumerate([(moment, "- light: warm {\"seconds\": 60}"), (moment, "- light: off"), (moment.replace("off,", "warm,"), "- light: blue")]):
        lines.append({"id": str(n), "what": "asked", "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "a"}}, {"role": "user", "content": text}]}})
        lines.append({"id": str(n), "what": "answered", "facts": {"round": 1, "ended": "whole"}, "words": {"text": "seeing: x\nactions:\n" + acts}})
    with tempfile.TemporaryDirectory() as folder:
        (Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, lines)) + "\nhalf a r")
        found = list(steps([folder]))
    assert [wished for _, wished in found] == [True, False], found
    assert f"the light you asked for.\n{sentence()}\nMore." in told(found[0][0])[-1]["content"]
    print("ok:", sentence())


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False}
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {
        "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        return json.load(reply)["choices"][0]["message"].get("content") or ""


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    found = list(steps([one for one in given if one != "--ask"]))
    wished = [messages for messages, light in found if light]
    print(f"steps in the dark with no face in view: {len(found)}, of them wished for light: {len(wished)}", flush=True)
    if "--ask" not in given or not wished:
        return
    some = [wished[n * len(wished) // min(MOST, len(wished))] for n in range(min(MOST, len(wished)))]
    lit, silent, late = {"today": 0, "told": 0}, 0, 0
    for n, messages in enumerate(some, 1):
        for way in ("today", "told") * 2:
            try:
                lit[way] += lights(ask(told(messages) if way == "told" else messages))
                silent = 0
            except urllib.error.HTTPError as error:
                print(f"ended: refused, {error.code}", flush=True)
                return
            except OSError as error:
                # Late is late, and no refusal: a minute's rest. Three in a row end it.
                silent += 1
                late += 1
                print(f"late: {type(error).__name__}", flush=True)
                if silent == 3:
                    print("ended: three in a row without an answer", flush=True)
                    return
                time.sleep(60)
        print(f"{n} of {len(some)}: today {lit['today']}, told {lit['told']} of {2 * n}, late {late}", flush=True)


if __name__ == "__main__":
    main()
