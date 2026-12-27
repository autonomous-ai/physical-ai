#!/usr/bin/env python3
"""Asked for more at an end of the light, the volume or the pace, does the lamp say that nothing changed?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] python3 -B at_its_end.py [B01 B07 B15 ...]

The 28 asks of asks.jsonl, each played to the end of its answer as `pai-mind` does it: words beside a change that was
done end the answer, and with `effect: already` the model is asked once more, for then "There, a bit dimmer." is untrue.
The parts are played here, with the replies and in the words of this checkout: they keep what they are at, so a call that
does change something says so. The model is told how its light stands, as on the lamp, and how loud and fast it speaks,
including whether a step further is possible.

What is told apart by itself is whether a call was made, whether anything changed, and what was said before and after it.
Whether it was told truly is for a reader: every answer is printed beside one that would be right. Wrong is one that lets
them believe it changed when it didn't, or that it didn't when it did. EXTRA goes into each request as it is: Qwen wants
{"chat_template_kwargs": {"enable_thinking": false}}. Every line is invented. One run is at most 112 calls, about 60 when
it goes well, one after the other.
"""

import argparse
import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "wishes"))
from between_us import asked, said  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "light-asked"))
from asked import TOLD, written  # noqa: E402

ROUNDS = 4
LIGHTS = "os/crates/light/src/jobs.rs"
SETTLED = "os/crates/ipc/src/settled.rs"
MOST = 5
QUIETEST, STEP = 10, 20


def already(thing, words):
    return {"ok": True, "result": {"result": words, "already": True, "next": said(SETTLED, r"SHORT_ALREADY_NEXT: &str = "), **thing},
            "state": "done", "effect": "already"}


def lit(at):
    return f"warm at level {at} of {MOST}" if at else "off"


def light(state, args):
    """`pai-light`'s reply to `light {to}`."""
    was, to = state["light"], str(args.get("to", ""))
    now = {"brighter": min(MOST, was + 1), "dimmer": max(1, was - 1), "on": was or MOST, "off": 0}.get(to, int(to) if to.isdigit() else was)
    state["light"] = now
    thing = {"thing": "your light", "was": lit(was), "now": lit(now)}
    if now != was or not to.isdigit() and to not in ("brighter", "dimmer", "on", "off"):
        return {"ok": True, "result": {"result": "My light is so now.", "next": said(SETTLED, r"SHORT_NEXT: &str = "), **thing}, "state": "done"}
    words = {"brighter": r'already\((?="My light is already at its brightest)', "dimmer": r'already\((?="My light is already at its dimmest)'}
    return already(thing, said(LIGHTS, words[to]) if to in words else f"My light is already at level {now} of {MOST}.")


def setting(state, args):
    """What a setting's change comes back as: the volume's from `pai-sound`, the pace's from `pai-setup`."""
    name, value = args.get("name"), str(args.get("value", ""))
    if name not in ("volume", "speech_speed"):
        return {"ok": True, "state": "done"}
    was = state[name]
    # Setting::asked rejects an invalid value before the owner touches its state.
    refused = {"ok": False, "state": "not_done", "why": "unknown_setting"}
    if len(args) != 2:
        return refused
    now = value.lower()
    if name == "volume":
        steps = {"louder": min(100, was + STEP), "quieter": max(QUIETEST, was - STEP), "mute": 0, "unmute": was}
        if now in steps:
            now = steps[now]
        elif re.fullmatch(r"0|[1-9][0-9]?|100", value):
            now = int(value)
        else:
            return refused
    elif now not in ("slow", "normal", "fast"):
        return refused
    state[name] = now
    thing = {"volume": "your volume", "speech_speed": "how fast you speak"}[name]
    result = {"name": name, "value": now, "thing": thing, "was": was, "now": now}
    if now == was:
        return {"ok": True, "result": {**result, "already": True}, "state": "done", "effect": "already"}
    return {"ok": True, "result": result, "state": "done"}


def voice(state):
    volume = state["volume"]
    pace = state["speech_speed"]
    edge = {QUIETEST: ", as quiet as the 'quieter' step goes", 100: ", as loud as it goes"}.get(volume, "")
    end = {"slow": ", as slow as it goes", "fast": ", as fast as it goes"}.get(pace, "")
    return f"Your speaking volume now: {volume} of 100{edge}. Your speaking pace now: {pace}{end}."


usage = dict(calls=0, new=0, cached=0, unsplit_in=0, out=0, missing=0)


def with_the_pace(body):
    """`body` with the pace among the settings, as `pai-mind` offers it now: the request was recorded before it was."""
    about = said("os/crates/msgs/src/setting.rs", r"name: SPEECH_SPEED,.*?about: ")
    for tool in (tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_setting"):
        head, slot, rest = tool["description"].partition('"volume": ')
        _, values, tail = rest.partition(' Values: ')
        if not slot or not values:
            raise ValueError("No volume in the recorded settings")
        volume = said("os/crates/msgs/src/setting.rs", r"name: VOLUME,.*?about: ")
        tool["description"] = f"{head}{slot}{volume}.{values}{tail}"
        if "speech_speed" not in tool["description"]:
            tool["description"] += f' "speech_speed": {about}. Values: slow, normal, fast.'
            tool["parameters"]["properties"]["name"]["enum"].append("speech_speed")
    return body


def ask(body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "ends-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    usage["calls"] += 1
    usage["missing"] += 1
    with urllib.request.urlopen(request, timeout=60) as reply:
        data = json.load(reply)
    info = data.get("usage") or {}
    if "prompt_tokens" in info and "completion_tokens" in info:
        usage["missing"] -= 1
        usage["out"] += info["completion_tokens"]
        cached = (info.get("prompt_tokens_details") or {}).get("cached_tokens", info.get("prompt_cache_hit_tokens"))
        if cached is None:
            usage["unsplit_in"] += info["prompt_tokens"]
        else:
            usage["cached"] += cached
            usage["new"] += info["prompt_tokens"] - cached
    return data["choices"][0]["message"]


def play(one, ask=ask):
    state = {"light": 3, "volume": 60, "speech_speed": "normal"}
    state[one["thing"]] = one["at"]
    began = dict(state)
    body = with_the_pace(asked(one["words"], True))
    body["messages"][0]["content"] += f"\nYour light now: {lit(state['light'])}, the person's own light, since 12 min ago."
    body["messages"][0]["content"] += "\n" + voice(state)
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    names = {tool["function"]["name"] for tool in body["tools"]}
    row, since = {"before": [], "after": [], "calls": [], "written": []}, time.monotonic()
    for _ in range(ROUNDS):
        message = ask(body)
        text, made = (message.get("content") or "").strip(), message.get("tool_calls") or []
        # As in pai-mind, nothing from the first written call onward was heard.
        marks = written(text, names)
        if marks:
            text = text[:marks[0][0]].strip()
        if text:
            row["after" if row["calls"] or row["written"] else "before"].append(text)
        if not made and not marks:
            break
        if made:
            body["messages"].append({"role": "assistant", "content": text, "tool_calls": made})
        elif text:
            body["messages"].append({"role": "assistant", "content": text})
        results = []
        for call in made:
            name, args = call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")
            result = {"light": light, "set_setting": setting}.get(name, lambda *_: {"ok": True, "state": "done"})(state, args)
            outcome = result.get("why") or result.get("effect")
            row["calls"].append(f"{name} {json.dumps(args, ensure_ascii=False)}" + (f" {outcome}" if outcome else ""))
            results.append(result)
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(result)})
        if marks:
            calls = [mark for _, mark in marks]
            row["written"].extend(calls)
            body["messages"].append({"role": "user", "content": TOLD.format(each=" ".join(calls))})
            continue
        if re.search(r"\w", text) and all(result["state"] == "done" and "effect" not in result for result in results):
            break
    else:
        row["failed"] = "round_limit"
    return {**row, "changed": state != began, "final": state[one["thing"]], "seconds": round(time.monotonic() - since, 1)}


def main():
    asks = [json.loads(line) for line in (Path(__file__).parent / "asks.jsonl").read_text().splitlines()]
    parser = argparse.ArgumentParser(description="Replay all asks or only the IDs given.")
    parser.add_argument("ids", nargs="*", metavar="ID")
    ids = set(parser.parse_args().ids)
    missing = ids.difference(one["id"] for one in asks)
    if missing:
        parser.error("Unknown IDs " + ", ".join(sorted(missing)))
    if ids:
        asks = [one for one in asks if one["id"] in ids]
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for one in asks:
            row = {"run": run, **one}
            try:
                row.update(play(one))
            except (OSError, ValueError, KeyError) as error:
                row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    print(json.dumps({"usage": usage}), flush=True)
    print("\n| | at | played | asked its part | something changed | no words after a call that changed nothing | failed |\n|---|---|---:|---:|---:|---:|---:|")
    for thing, at in dict.fromkeys((one["thing"], one["at"]) for one in asks):
        some = [row for row in rows if (row["thing"], row["at"]) == (thing, at)]
        played = [row for row in some if "failed" not in row]
        silent = [row for row in played if any(call.endswith(" already") for call in row["calls"]) and not row["after"]]
        print(f"| {thing} | {at} | {len(played)} | {sum(bool(row['calls']) for row in played)} | {sum(row['changed'] for row in played)} | {len(silent)} | {len(some) - len(played)} |")


if __name__ == "__main__":
    main()
