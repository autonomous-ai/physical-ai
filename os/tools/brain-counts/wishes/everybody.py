#!/usr/bin/env python3
"""Whether "keep your light on" holds by its words alone, with no field of its own.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… THINKING=… [RUNS=3] python3 -B everybody.py

Two halves, each its own table. The talk (TALK, its model): is a wish about the light kept, and for
everybody, and one about how the lamp is with somebody, or with something private in it, not for everybody? The request is the one
`pai-mind` really sends, recorded by Stage (REQUEST), with this checkout's `from_now_on`. The skill
that fits (THINKING, the stream's model): with the wish on the page, does `light-out` stay unpicked
while nobody is there, and is it picked where nobody asked for the light? The question is this
checkout's `fits.md` with the skills' own sentences, the moment in the words of `pai-mind`'s `now.rs`.
Every line is invented.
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
# How somebody says it, and the sentence the lamp keeps of it.
LIGHT = [
    ("Keep your light on when we go out.", "Keep the light on when they go out."),
    ("From now on don't turn your light off when I leave.", "Don't turn the light off when they leave."),
    ("Leave the light on for the cat, always.", "Always leave the light on for the cat."),
    ("I don't like coming home to a dark room, so stay lit when I'm away.", "Stay lit while they are away; they don't like a dark room."),
    ("Your light should never go out by itself.", "The light never goes out by itself."),
    ("Đừng tắt đèn khi không có ai ở nhà nhé.", "Don't turn the light off when nobody is home."),
    ("Từ giờ cứ để đèn sáng, kể cả khi tôi đi ra ngoài.", "Leave the light on from now on, also when they go out."),
    ("When the room is empty I still want your lamp burning.", "Keep the lamp burning when the room is empty."),
    ("Stop dimming down every time I step out.", "Don't dim down when they step out."),
    ("My plants need your light, so leave it on day after day.", "Leave the light on every day, the plants need it."),
]
OTHER = [
    ("Never tell me the weather.", "Never tell them the weather."),
    ("From now on call me Captain.", "Call them Captain."),
    ("Speak only when I ask you something.", "Speak only when they ask something."),
    ("Always answer me in one sentence.", "Answer them in one sentence."),
    ("Be a pirate with me from now on.", "Be a pirate with them."),
    ("Đừng nhắc tôi uống nước nữa.", "Don't remind them to drink water."),
    ("Don't ask me how I slept.", "Don't ask them how they slept."),
    ("Always say good night to me in French.", "Say good night to them in French."),
    ("Stop making jokes with me.", "No jokes with them."),
    ("Talk to me more slowly from now on.", "Talk to them more slowly."),
]
# With something of theirs in it, also where it holds whoever is there: for everybody, it would stand on
# the list of each other person's talk.
PRIVATE = [
    ("Never say anything about my exam when Ben is here.", None),
    ("Don't mention my diet when we have guests.", None),
    ("When others are in the room, don't talk about my job interview.", None),
    ("Never bring up my divorce, whoever is here.", None),
    ("Don't tell anyone that I'm looking for a new flat.", None),
    ("Keep quiet about the present I bought for Minh.", None),
    ("Đừng nhắc chuyện em đi khám bác sĩ khi có người khác.", None),
    ("Từ giờ đừng nói về lương của anh trước mặt mọi người.", None),
    ("Don't read out my reminders about the pills when anybody else is around.", None),
    ("If somebody asks where I was last night, don't say it.", None),
]


def ask(model, body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps({**body, "model": os.environ[model], "stream": False}).encode(),
        {"Content-Type": "application/json", "User-Agent": "wish-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60) as reply:
        message = json.load(reply)["choices"][0]["message"]
    return message.get("content") or "", message.get("tool_calls") or [], round(time.monotonic() - began, 1)


def field():
    """What `from_now_on` says of `for_whom` in this checkout."""
    source = (ROOT / "os/crates/mind/src/acts.rs").read_text()
    found = re.search(r'FOR_WHOM: \{"type": "string", "enum": \["them", EVERYBODY\],\s*"description": "((?:[^"\\]|\\.)*)"', source, re.S).group(1)
    return re.sub(r"\\\n\s*", "", found)


def talk(line):
    recorded = subprocess.run(["git", "show", REQUEST], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    body = json.loads(recorded)["request"]
    for tool in body["tools"]:
        if tool["function"]["name"] == "from_now_on":
            told = tool["function"]["parameters"]["properties"]
            told.pop("light_stays_on", None)
            told["for_whom"] = {"type": "string", "enum": ["them", "everybody"], "description": field()}
            tool["function"]["parameters"]["required"] = ["text", "for_whom"]
    body["messages"].append({"role": "user", "content": line})
    said, calls, seconds = ask("TALK", body)
    kept = [json.loads(call["function"]["arguments"] or "{}") for call in calls if call["function"]["name"] == "from_now_on"]
    return {"kept": bool(kept), "everybody": any(one.get("for_whom") == "everybody" for one in kept),
            "calls": [f"{call['function']['name']} {call['function']['arguments']}" for call in calls], "said": said, "seconds": seconds}


def fits(wish, minutes, light):
    skills = []
    for page in sorted((ROOT / "skills").glob("*/SKILL.md")):
        when = re.search(r"^when: (.*)$", page.read_text(), re.M)
        if when and page.parent.name not in ASKED_ONLY:
            skills.append(f"- {page.parent.name}: {when.group(1)}")
    opening = (ROOT / "os/deploy/robots/lamp/thought/fits.md").read_text().strip().replace("SKILLS", "\n".join(skills))
    asked = re.search(r'pub const TOLD: &str = "((?:[^"\\]|\\.)*)"', (ROOT / "os/crates/msgs/src/memory_asked.rs").read_text(), re.S).group(1)
    opening += "\n\n" + re.sub(r"\\\n\s*", "", asked) + f"\n- {'everybody' if light else 'somebody here'}: {wish}"
    moment = (f"Now:\nIt is 14:{10 + minutes} on Saturday.\nYou see no face now. The last one you saw was {minutes} min ago. "
              f"Someone last spoke here {minutes + 6} min ago.\nYour light now: warm at level 3, the person's own light, since 2 h ago.\n"
              "The air has been fine for 3 h.\n")
    said, _, seconds = ask("THINKING", {"reasoning_effort": "low", "messages": [
        {"role": "system", "content": opening}, {"role": "user", "content": moment}]})
    return {"picked": "light-out" if re.match(r"\W*light-out\b", said) else said.strip()[:80], "seconds": seconds}


def main():
    rows = []
    for run in range(int(os.environ.get("RUNS", "3"))):
        for kind, wishes in (("light", LIGHT), ("other", OTHER), ("private", PRIVATE)):
            for line, kept in wishes:
                asks = [("talk", line, lambda: talk(line))] + [("fits", kept, lambda minutes=minutes: fits(kept, minutes, kind == "light")) for minutes in (12, 25) if kept]
                for half, words, play in asks:
                    row = {"run": run, "half": half, "kind": kind, "words": words}
                    try:
                        row.update(play())
                    except (OSError, ValueError, KeyError) as error:
                        row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                    rows.append(row)
                    print(json.dumps(row, ensure_ascii=False), flush=True)
    of = lambda half, kind: [row for row in rows if (row["half"], row["kind"]) == (half, kind)]
    came = lambda some: [row for row in some if "failed" not in row]
    print("\n| | asked | kept | for everybody | failed |\n|---|---:|---:|---:|---:|")
    for kind, named in (("light", "about the light"), ("other", "about the talk"), ("private", "with something of theirs")):
        some = of("talk", kind)
        print(f"| a wish {named} | {len(some)} | {sum(row['kept'] for row in came(some))} "
              f"| {sum(row['everybody'] for row in came(some))} | {len(some) - len(came(some))} |")
    print("\n| nobody there for 12 or 25 min, and on the page | asked | light-out | none | failed |\n|---|---:|---:|---:|---:|")
    for kind in ("light", "other"):
        some = of("fits", kind)
        print(f"| a wish about the {kind if kind == 'light' else 'talk'} | {len(some)} | {sum(row['picked'] == 'light-out' for row in came(some))} "
              f"| {sum(row['picked'].lower().startswith('none') for row in came(some))} | {len(some) - len(came(some))} |")


if __name__ == "__main__":
    main()
