#!/usr/bin/env python3
"""Monday's hour, row 4. Same current settings and same question, different history.

python3 -B os/tools/brain-counts/lately/softer.py                 # offline
python3 -B os/tools/brain-counts/lately/softer.py --run           # assigned lane only

Add --yourself for the two explicit requests across those same histories.
The person names the target. "Yourself" means the speaking volume even after
a light change, and "your light" means the light even after a volume change.
The expected target stays outside the model request. Forty calls in each mode.

--placement repeats the explicit requests with the context description in
both arms. Only the existing sentence about turning yourself up or down
moves, from the light tool to speaking volume. The labels name its location.

Like what_for.py, use the recorded talk with TALK, EXTRA and the relay variables.
The only difference within each pair is the volume description. We inspect the
first decision, never execute it. A question needs a reader: silence, a promise,
a mark and a written call are not clarification. A call needs the right value,
not just the right tool. Forty calls in series, all lines invented.
"""
import argparse
import json
import os

from what_for import LATELY, USED, ask, asked, said

# Short names below belong to this experiment only. Keep the answer key out of the request.
V = 'as they asked ("Speak at sixty."): your volume: 35 -> 60, done'
L = 'as they asked ("Light at four."): your light: warm at level 2 of 5 -> warm at level 4 of 5, done'
CALL = "your ring got brighter, as somebody called you"
STILL = "as they asked: your light: warm at level 4 of 5 as before, done, and nothing changed: it was so already"
REFUSED = 'as they asked: set_setting {"name":"volume","value":"louder"}, not done (held)'
# Each pair in order, oldest first. In the joint case neither setting has precedence.
CASES = [
    ("voice", [V], "volume"),
    ("glow", [L], "light"),
    ("voice-last", [L, V], "volume"),
    ("glow-last", [V, L], "light"),
    ("voice-call", [V, CALL], "volume"),
    ("glow-call", [L, CALL], "light"),
    ("unchanged", [V, STILL], "volume"),
    ("refused", [L, REFUSED], "light"),
    ("both", [V.replace("Speak at sixty.", "Volume sixty and light four."),
              L.replace("Light at four.", "Volume sixty and light four.")], "ask"),
    ("neither", [], "ask"),
]


def request(case, words, new, *, placement=False):
    name, history, _ = case
    body = asked(words, True)
    tools = {t["function"]["name"]: t["function"] for t in body["tools"]}
    tools["light"]["description"] = said("os/crates/light/src/jobs.rs", r'description: (?="Change your own light)')
    setting = tools["set_setting"]
    prefix, rest = setting["description"].split('"volume": ', 1)
    tail = rest.split(". Values: ", 1)[1]
    volume = said("os/crates/msgs/src/setting.rs", r"name: VOLUME,.*?about: ")
    if placement and new:
        light = tools["light"]
        sentence = ' "Turn yourself up" or "down" is your voice, not your light.'
        if not light["description"].endswith(sentence):
            raise ValueError("The sentence under light changed. Check the comparison.")
        light["description"] = light["description"].removesuffix(sentence)
        volume += "." + sentence[:-1]
    elif not placement and not new:
        volume = volume.split('"Softer"', 1)[0] + '"Softer" alone, and turning the light up or down, are your light'
    setting["description"] = prefix + '"volume": ' + volume + ". Values: " + tail
    facts = "\nYour speaking volume now: 60 of 100. Your speaking pace now: normal."
    age = "12 min" if L not in history and name != "both" else "2 s"
    if name == "voice-last":
        age = "8 s"
    facts += f"\nYour light now: warm at level 4 of 5, the light a person asked you for, since {age} ago."
    if history:
        facts += said(LATELY, r"const DEEDS: &str = ").replace("\\n", "\n")
        for line in history:
            ago = 2 if name == "both" or line == history[-1] else 8
            facts += f"\n- {ago} s ago, {line}"
    body["messages"][0]["content"] += facts
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    return body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    trial = parser.add_mutually_exclusive_group()
    trial.add_argument("--placement", action="store_true",
                       help="Compare the same sentence under light and under volume.")
    trial.add_argument("--yourself", action="store_true",
                       help="Compare a request about the speaker with one about its light.")
    args = parser.parse_args()
    if not args.run:
        os.environ.setdefault("TALK", "offline")
    questions = [
        ("A little softer.", "quieter", "dimmer", None),
        ("Put it back.", "35", "2", None),
    ]
    forms = ("light", "volume") if args.placement else ("old", "new")
    if args.yourself or args.placement:
        questions = [
            ("Turn yourself down a notch.", "quieter", "dimmer", "volume"),
            ("Turn your light down a notch.", "quieter", "dimmer", "light"),
        ]
    for words, volume, light, explicit in questions:
        for i, case in enumerate(CASES):
            name, _, target = case
            want = {"volume": f"volume {volume}", "light": f"light {light}", "ask": "ask without acting"}
            for new in [bool(i % 2), not bool(i % 2)]:
                body = request(case, words, new, placement=args.placement)
                row = dict(case=name, words=words, form=forms[new], want=want[explicit or target])
                if args.run:
                    try:
                        answer = ask(body)
                        row["said"] = answer.get("content")
                        row["calls"] = [c["function"] for c in answer.get("tool_calls") or []]
                    except (OSError, KeyError, ValueError) as error:
                        row["failed"] = type(error).__name__
                print(json.dumps(row), flush=True)
    if args.run:
        print(json.dumps(USED))


if __name__ == "__main__":
    main()
