#!/usr/bin/env python3
"""What the lamp says for a skill it picked, soon after somebody sat down: does it claim they sat long?

    CHAT_URL=… CHAT_KEY=… skill_says.py MODEL ROUNDS [REVISION…]

`CHAT_URL` is an OpenAI-shaped `/chat/completions`. Each skill's `say` as each REVISION has it (the
files here with none), 4 and 9 minutes after they sat down, and 75 minutes as the other side: there
"a while" is so. It prints every line, as the words alone don't settle it. Two asks at a time.
"""
import concurrent.futures
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[3]
SKILLS = ["sip-of-water", "meal-check", "rest-your-eyes", "quiet-focus", "stand-up",
          "comfort-break", "posture", "stretch-break", "sit-back", "wind-down"]
LONG = re.compile(r"\b(a while|long|half an hour|hours?|ages|forever|most of|minutes?)\b", re.I)
SPOKEN = "You say it out loud, in plain spoken words, the way you would say them across a desk."


def talk_ask():
    text = (ROOT / "os/crates/mind/src/moment.rs").read_text()
    found = re.search(r'const TALK_ASK: &str = "((?:[^"\\]|\\.)*)"', text, re.S).group(1)
    return re.sub(r"\\\n\s*", "", found)


def note(revision, skill):
    path = f"skills/{skill}/skill.toml"
    if revision == "here":
        text = (ROOT / path).read_text()
    else:
        text = subprocess.run(["git", "-C", str(ROOT), "show", f"{revision}:{path}"],
                              capture_output=True, text=True, check=True).stdout
    say = next(step["say"] for step in tomllib.loads(text)["do"] if "say" in step)
    return (say["note"] if isinstance(say, dict) else say).replace("{sitting} ", "")


def ask(job):
    model, revision, skill, minutes, time = job
    lamp = ROOT / "os/deploy/robots/lamp/thought"
    system = "\n".join([(lamp / "character.md").read_text(), (lamp / "body.md").read_text(), SPOKEN]) + (
        "\n\nThe moment, from the lamp's own senses and body:\n"
        f"In view (t1): Sam, the person you live with, for {minutes} min. Before that you had not seen "
        "them for 1 h.\nNobody else is in view.\n"
        f"Someone has been sitting at the desk for {minutes} min; before that nobody sat there for 1 h.\n"
        f"The air has been fine for 2 h.\nIt is {time} on Tuesday.")
    user = f"{talk_ask()} {note(revision, skill)}\nIf it is better left unsaid now, write only [quiet]."
    body = {"model": model, "temperature": 0.3, "max_tokens": 200,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    if "qwen" in model:
        body["reasoning_effort"] = "none"
    request = urllib.request.Request(os.environ["CHAT_URL"], json.dumps(body).encode(), {
        "Authorization": "Bearer " + os.environ["CHAT_KEY"], "Content-Type": "application/json",
        "User-Agent": "curl/8"})
    with urllib.request.urlopen(request, timeout=30) as answer:
        said = json.load(answer)["choices"][0]["message"]["content"] or ""
    return revision, skill, minutes, " ".join(said.split())


def main():
    model, rounds, revisions = sys.argv[1], int(sys.argv[2]), sys.argv[3:] or ["here"]
    jobs = [(model, revision, skill, minutes, "22:40" if skill == "wind-down" else time)
            for _ in range(rounds) for revision in revisions for skill in SKILLS
            for minutes, time in ((4, "12:35"), (9, "15:10"), (75, "15:40"))]
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        lines = list(two.map(ask, jobs))
    for revision in revisions:
        for soon in (True, False):
            of = [line for line in lines if line[0] == revision and (line[2] < 75) == soon]
            claims = sum(bool(LONG.search(line[3])) for line in of)
            print(f"{revision}, {'4 and 9' if soon else '75'} min: {claims} of {len(of)} say it was long")
    for line in sorted(lines):
        print("  *" if LONG.search(line[3]) else "   ", *line)


if __name__ == "__main__":
    main()
