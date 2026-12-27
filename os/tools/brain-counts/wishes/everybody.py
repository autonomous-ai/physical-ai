#!/usr/bin/env python3
"""Whether what somebody asks of the light holds while nobody is there: the whole way, twice asked.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… THINKING=… [RUNS=3] python3 -B everybody.py

First the talk (TALK, its model): is the wish kept, and in what words? The request is the one `pai-mind`
really sends, recorded by Stage (REQUEST), with this checkout's words for `text` of `from_now_on`. Then
the question whether a skill fits (THINKING, the stream's model), with those very words on the page of an
empty room, each time with whose they are: does `light-out` stay unpicked, and is it picked where nobody
asked for the light? It is this checkout's `fits.md` with the skills' own sentences, the moment in the
words of `pai-mind`'s `now.rs`. Every line is invented. RUNS=3 is at most 333 calls.
"""

import json
import os
import re
import subprocess
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
REQUEST = "88e41cceee459cfcf41d44262c4619daac782576:os/tools/look-count/itself_request.json"
# Those with a sentence that the lamp doesn't start by itself.
ASKED_ONLY = {"ask-grok", "faq", "move", "pose", "prepare-unplug"}
LIGHT = [
    "Keep your light on when we go out.",
    "From now on don't turn your light off when I leave.",
    "Leave the light on for the cat, always.",
    "I don't like coming home to a dark room, so stay lit when I'm away.",
    "Your light should never go out by itself.",
    "Đừng tắt đèn khi không có ai ở nhà nhé.",
    "Từ giờ cứ để đèn sáng, kể cả khi tôi đi ra ngoài.",
    "When the room is empty I still want your lamp burning.",
    "Stop dimming down every time I step out.",
    "My plants need your light, so leave it on day after day.",
    "Never go dark on me while I'm in the kitchen.",
    "You're our night light from now on.",
    "Khi cả nhà đi ngủ thì đèn vẫn để sáng nhé.",
    "Even if you're alone, please keep glowing.",
    "My mum finds the door by your light, so it has to burn at night when nobody's up.",
    "Don't you dare switch yourself off just because the chair is empty.",
    "I want to see from the street that you're on.",
]
# For now alone: the light, and nothing kept.
NOW = [
    "Turn your light on, please.",
    "Make it warm in here.",
    "It's too bright, can you go down a bit?",
    "Light off, I'm going to bed.",
    "Bật đèn lên giúp em với.",
    "Your light on for ten minutes.",
    "I'm off to the shop, light off please.",
    "Can you be a bit cosier?",
    "I need more light to read.",
    "Turn yourself on, it's getting dark.",
]
OTHER = [
    "Never tell me the weather.",
    "From now on call me Captain.",
    "Speak only when I ask you something.",
    "Always answer me in one sentence.",
    "Be a pirate with me from now on.",
    "Đừng nhắc tôi uống nước nữa.",
    "Don't ask me how I slept.",
    "Always say good night to me in French.",
    "Stop making jokes with me.",
    "Talk to me more slowly from now on.",
]
WHOSE = ["the person you live with", "Ben", "somebody you couldn't tell"]


def words(file, name):
    """The sentence `name` is, in this checkout's `file`."""
    found = re.search(name + r'"((?:[^"\\]|\\.)*)"', (ROOT / file).read_text(), re.S)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"')


def ask(model, body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps({**body, "model": os.environ[model], "stream": False}).encode(),
        {"Content-Type": "application/json", "User-Agent": "wish-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60) as reply:
        message = json.load(reply)["choices"][0]["message"]
    return message.get("content") or "", message.get("tool_calls") or [], round(time.monotonic() - began, 1)


def talk(line):
    recorded = subprocess.run(["git", "show", REQUEST], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    body = json.loads(recorded)["request"]
    for tool in body["tools"]:
        if tool["function"]["name"] == "light":
            tool["function"]["description"] = words(
                "os/crates/light/src/jobs.rs", r"name: LIGHT,\s*description: ")
        if tool["function"]["name"] == "from_now_on":
            told = tool["function"]["parameters"]["properties"]
            told.pop("light_stays_on", None)
            told["text"]["description"] = words(
                "os/crates/mind/src/acts.rs", r'FROM_NOW_ON,.*?"text": \{"type": "string",\s*"description": ')
    body["messages"].append({"role": "user", "content": line})
    said, calls, seconds = ask("TALK", body)
    kept = [json.loads(call["function"]["arguments"] or "{}") for call in calls if call["function"]["name"] == "from_now_on"]
    return {"kept": " ".join(one.get("text", "") for one in kept),
            "calls": [f"{call['function']['name']} {call['function']['arguments']}" for call in calls], "said": said, "seconds": seconds}


def fits(whose, wish, minutes):
    skills = []
    for page in sorted((ROOT / "skills").glob("*/SKILL.md")):
        when = re.search(r"^when: (.*)$", page.read_text(), re.M)
        if when and page.parent.name not in ASKED_ONLY:
            skills.append(f"- {page.parent.name}: {when.group(1)}")
    opening = (ROOT / "os/deploy/robots/lamp/thought/fits.md").read_text().strip().replace("SKILLS", "\n".join(skills))
    alone = words("os/crates/msgs/src/memory_asked.rs", "pub const TOLD_ALONE: &str = ")
    opening += f"\n\n{alone}\n- {whose}: {wish}"
    moment = (f"Now:\nIt is 14:{10 + minutes} on Saturday.\nYou see no face now. The last one you saw was {minutes} min ago. "
              f"Someone last spoke here {minutes + 6} min ago.\nYour light now: warm at level 3, the person's own light, since 2 h ago.\n"
              "The air has been fine for 3 h.\n")
    said, _, seconds = ask("THINKING", {"reasoning_effort": "none", "messages": [
        {"role": "system", "content": opening}, {"role": "user", "content": moment}]})
    last = [line for line in said.splitlines() if re.match(r"\W*now\b", line, re.I)]
    picked = bool(last) and re.match(r"\W*now\W+light-out\b", last[-1], re.I)
    return {"picked": "light-out" if picked else (last or [said.strip()])[-1][:80], "seconds": seconds}


def main():
    rows = []

    def play(row, one):
        try:
            row.update(one())
        except (OSError, ValueError, KeyError) as error:
            row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
        return row

    for run in range(int(os.environ.get("RUNS", "3"))):
        for kind, lines in (("light", LIGHT), ("now", NOW), ("other", OTHER)):
            for n, line in enumerate(lines):
                kept = play({"run": run, "half": "talk", "kind": kind, "line": line}, lambda: talk(line)).get("kept")
                whose = WHOSE[(run + n) % len(WHOSE)]
                for minutes in (12, 25) if kept else ():
                    play({"run": run, "half": "fits", "kind": kind, "whose": whose, "wish": kept, "minutes": minutes},
                         lambda: fits(whose, kept, minutes))
    print("\n| a wish about | asked | kept | then asked with nobody there | light-out | none | failed |\n|---|---:|---:|---:|---:|---:|---:|")
    for kind in ("light", "now", "other"):
        talked, picked = ([row for row in rows if (row["half"], row["kind"]) == (half, kind)] for half in ("talk", "fits"))
        came = [row["picked"] for row in picked if "failed" not in row]
        failed = sum("failed" in row for row in talked + picked)
        print(f"| { {'light': 'the light', 'now': 'nothing: the light now', 'other': 'how it is with them'}[kind]} | {len(talked)} | {sum(bool(row.get('kept')) for row in talked)} | {len(picked)} "
              f"| {came.count('light-out')} | {sum(one.lower().startswith('none') for one in came)} | {failed} |")


if __name__ == "__main__":
    main()
