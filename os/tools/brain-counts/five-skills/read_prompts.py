"""Reproduce a picker comparison with the real stream. No inbox data is available to it."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import urllib.request

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
READS = ("morning-mail", "morning-agenda", "tomorrows-plan")
ONLY_ASKED = {"ask-grok", "faq", "move", "pose", "prepare-unplug"}


def minutes(text):
    return sum(int(n) * (60 if unit == "h" else 1) for n, unit in re.findall(r"(\d+) (h|min)\b", text))


def scene(r):
    n, who = r["n"], r["who"]
    people = {"two": 2, "three": 3, "nobody": 0}.get(who.split()[0], 1)
    known = 0 if "not known" in who or "known" not in who else 1 if "one known" in who else people
    sat = 1 if not people or "back after" in who else max(1, minutes(who))
    h, m = map(int, r["clock"].split(":"))
    heard = re.match(r'"([^"]+)"', r["said"])
    seconds = re.search(r"(\d+) (s|min|h) ago", r["said"])
    ago = int(seconds[1]) * {"s": 1, "min": 60, "h": 3600}[seconds[2]] if seconds else 0
    # 42, 49, 60, 63 and 67 mention inbox counts. There is no source for them before a read.
    # Retain the prior greeting and actual reads. Other fixtures have a page or prior request.
    page = r["lamp_before"].split("; their mail")[0] if n < 300 else r["lamp_before"]
    if n in (49, 60, 63, 304, 306, 417, 426, 57):
        page = ""
    if n == 411:
        page = page.split(", and ")[1]
    if n == 432:
        page = ""
    if n == 420:
        page = page.split("; ")[-1]
    last = {57: {"morning-mail": 430}, 304: {"morning-agenda": 7}, 306: {"tomorrows-plan": 9}}
    steps = [{"ago": t, "sees": r["doing"]} for t in [1, 0]]
    return dict(name=n, clock=h*60+m, sat=sat, known=known, people=people, steps=steps,
                page=page, last=last.get(n, {}), speech=heard[1] if heard else None, ago_s=ago,
                to_lamp="to the lamp" in r["said"],
                linked=None if not people else [] if n==426 else ["Gmail"] if n<300 else ["Google Calendar"])


def write(program):
    skills = []
    for file in sorted((ROOT/"skills").glob("*/SKILL.md")):
        when = re.search(r"(?m)^when: (.*)$", file.read_text())
        if when and file.parent.name not in ONLY_ASKED:
            skills.append(dict(skill=file.parent.name, when=when[1], does="x", on=[]))
    assert len(skills)==19
    moments = [scene(json.loads(line)) for line in (HERE/"read_scenes.jsonl").read_text().splitlines()]
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"world.json"
        path.write_text(json.dumps(dict(skills=skills, moments=moments)))
        output = subprocess.check_output([program,str(path)], text=True)
    asks = [json.loads(row) for row in output.splitlines()]
    assert len(asks)==len(moments)
    for ask in asks:
        assert ask["messages"] and len(ask["messages"]) == 2, ask["name"]
    (HERE/"read_requests.json").write_text(json.dumps(asks,ensure_ascii=False,indent=1)+"\n")


def count():
    # No labels, skill hints, case numbers or expected answers in the request.
    errors = 0
    inputs = set()
    pages = json.loads((HERE/"read_when.json").read_text())
    for i,case in enumerate(json.loads((HERE/"read_requests.json").read_text())):
        for version in ["old","candidate"][::(-1 if i%2 else 1)]:
            messages = [dict(m) for m in case["messages"]]
            if version=="candidate":
                for skill,when in pages.items():
                    pattern = r"(?m)^- "+skill+": .+?(?= You last | Last run |$)"
                    messages[0]["content"],n = re.subn(pattern, "- "+skill+": "+when, messages[0]["content"])
                    assert n==1
            body = dict(model="test" if "--check" in sys.argv else os.environ["MODEL"],messages=messages,temperature=.3,
                        reasoning_effort="low",max_tokens=5000)
            if "--check" in sys.argv:
                assert messages[1] == case["messages"][1]
                assert "new since last night" not in str(messages) and "one marked important" not in str(messages)
                inputs.add((case["name"], version))
                continue
            request = urllib.request.Request(os.environ["URL"],json.dumps(body).encode(),
                {"Authorization":"Bearer "+os.environ["KEY"],"Content-Type":"application/json"})
            try:
                with urllib.request.urlopen(request,timeout=70) as response:
                    reply=json.load(response)
                result=dict(answer=reply["choices"][0]["message"]["content"],usage=reply.get("usage"))
                errors=0
            except (OSError,ValueError,KeyError,IndexError) as error:
                errors+=1
                result=dict(error=type(error).__name__)
            print(json.dumps(dict(n=case["name"],version=version,**result),ensure_ascii=False),flush=True)
            if errors>=2:
                return
    if "--check" in sys.argv:
        assert len(inputs) == 2 * len(json.loads((HERE/"read_requests.json").read_text()))
        print(len(inputs), "requests checked locally")


if __name__=="__main__":
    if sys.argv[1:2]==["--write"]:
        write(sys.argv[2])
    else:
        count()
