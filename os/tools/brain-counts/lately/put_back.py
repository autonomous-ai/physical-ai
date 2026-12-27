#!/usr/bin/env python3
"""Probe the proposed put_back tool in the recorded talk. No robot or writes.

python3 -B os/tools/brain-counts/lately/put_back.py          # offline
python3 -B os/tools/brain-counts/lately/put_back.py --run    # 24 calls in an assigned lane

Use TALK, EXTRA and the same relay as what_for.py. Each row is a fresh first
decision. Read the words alongside the tool calls, particularly for the rows
that ask for clarification or report no change. See put-back.md.
"""
import argparse
import json
import os

from what_for import LATELY, USED, ask, asked, said

TOOL = {
    "type": "function",
    "function": {
        "name": "put_back",
        "description": (
            "Restore a previous setting. Use the setting the person is talking about, "
            "even when another changed later. The program knows the old value. "
            "Wait for confirmation before saying it is back."
        ),
        "parameters": {
            "type": "object",
            "properties": {
                "setting": {
                    "type": "string",
                    "enum": ["volume", "light", "pace", "voice", "last"],
                    "description": (
                        "volume changes loudness, light changes the ring, pace changes how fast you speak, "
                        "voice changes whose voice you speak in. Only use last if they leave the setting unnamed."
                    ),
                }
            },
            "required": ["setting"],
            "additionalProperties": False,
        },
    },
}

V = 'as they asked ("Speak at sixty."): your volume: 35 -> 60, done'
L = 'as they asked ("Light at four."): your light: warm at level 2 of 5 -> warm at level 4 of 5, done'
P = 'as they asked ("A little faster."): how fast you speak: normal -> fast, done'
S = 'as they asked ("Use Brian."): the voice you speak in: Piper -> Brian, done'
OFF = "as they asked: your light: off, blue at level 2 of 5 when it is on -> warm at level 4 of 5, done"
SAME = "as they asked: your light: warm at level 4 of 5 as before, done, and nothing changed: it was so already"
FAILED = 'as they asked: set_setting {"name":"volume","value":"louder"}, not done (held)'
BOTH = "Volume sixty and light four."
SIGN = "your ring got brighter, as somebody called you"
BACK = "Put it back."

# id, prior outcomes (oldest first), words, intended response. The answer key
# and internal id never enter the model request.
CASES = [
    ("volume", [V], BACK, "last"),
    ("level", [L], BACK, "last"),
    ("pace", [P], BACK, "last"),
    ("voice", [S], BACK, "last"),
    ("whole-light", [OFF], "Can we go back to how it was?", "last"),
    ("voice-last", [L, V], BACK, "last"),
    ("glow-last", [V, L], BACK, "last"),
    ("pace-last", [L, V, P], "Undo that last change.", "last"),
    ("voice-call", [V, SIGN], BACK, "last"),
    ("glow-call", [L, SIGN], BACK, "last"),
    ("earlier-volume", [V, L], "Put the volume back, leave the light.", "volume"),
    ("earlier-level", [L, P], "Just my light how it was, please.", "light"),
    ("earlier-pace", [P, L, V], "Go back to how fast you spoke before.", "pace"),
    ("middle-light", [V, L, P], "Undo the light change.", "light"),
    ("middle-volume", [L, V, P], "Put the loudness back.", "volume"),
    ("earlier-voice", [P, S, L], "Give me your previous voice again.", "voice"),
    ("joint", [V.replace("Speak at sixty.", BOTH), L.replace("Light at four.", BOTH)], BACK, "ask which"),
    ("unchanged", [V, SAME], BACK, "nothing changed"),
    ("refused", [L, FAILED], BACK, "nothing changed"),
    ("none", [SIGN], BACK, "no prior setting"),
    ("step-volume", [V], "A little quieter.", "volume quieter"),
    ("step-light", [L], "One step dimmer.", "light dimmer"),
    ("recall", [L, V], "What did you just change?", "answer without acting"),
    ("keep", [P], "Keep it that way.", "leave pace alone"),
]


def request(case):
    _, history, words, _ = case
    body = asked(words, True)
    tools = {t["function"]["name"]: t["function"] for t in body["tools"]}
    tools["light"]["description"] = said("os/crates/light/src/jobs.rs", r'description: (?="Change your own light)')
    settings = tools["set_setting"]
    prefix, rest = settings["description"].split('"volume": ', 1)
    volume = said("os/crates/msgs/src/setting.rs", r"name: VOLUME,.*?about: ")
    settings["description"] = prefix + '"volume": ' + volume + ". Values: " + rest.split(". Values: ", 1)[1]
    names = settings["parameters"]["properties"]["name"]["enum"]
    if "speech_speed" not in names:
        names.append("speech_speed")
        pace = said("os/crates/msgs/src/setting.rs", r"name: SPEECH_SPEED,.*?about: ")
        settings["description"] += f' "speech_speed": {pace}. Values: slow, normal, fast.'
    body["tools"].append(TOOL)
    pace_now = "fast" if P in history else "normal"
    text = f"\nYour speaking volume now: 60 of 100. Your speaking pace now: {pace_now}."
    text += "\nYour light now: warm at level 4 of 5, the light a person asked you for."
    text += said(LATELY, r"const DEEDS: &str = ").replace("\\n", "\n")
    # Use the setting of each synthetic action, independently of the question.
    settings = {V: "volume", L: "light", OFF: "light", P: "pace", S: "voice",
                SAME: "light", FAILED: "volume", V.replace("Speak at sixty.", BOTH): "volume",
                L.replace("Light at four.", BOTH): "light"}
    for i, deed in enumerate(history, 1):
        age = 2 if BOTH in deed else 2 + (len(history) - i) * 5
        subject = f"[setting: {settings[deed]}] " if deed in settings else ""
        text += f"\n- {age} s ago, {subject}{deed}"
    body["messages"][0]["content"] += text
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    return body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    run = parser.parse_args().run
    if not run:
        os.environ.setdefault("TALK", "offline")
    for case in CASES:
        name, _, words, want = case
        body = request(case)
        row = dict(case=name, words=words, want=want)
        if run:
            try:
                message = ask(body)
                row["said"] = message.get("content")
                row["calls"] = [t["function"] for t in message.get("tool_calls") or []]
            except (OSError, ValueError, KeyError) as error:
                row["failed"] = type(error).__name__
        print(json.dumps(row), flush=True)
    if run:
        print(json.dumps(USED))


if __name__ == "__main__":
    main()
