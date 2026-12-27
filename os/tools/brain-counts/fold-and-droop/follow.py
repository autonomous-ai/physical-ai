"""Retell five written function names and ask Think about the lamp's own parts.

These are invented lines from cfa474df86 (1, 4), 808fd7113d (blind 2, 25, 28),
and tests-9674's corrected, unkeyed moments-unwell.jsonl at 84de7e3a18.
The first replies before each written call were just feeling marks. Talk
drops those from the spoken text and asks again with written_note.
Only an actual function call counts. This asks the model, no skill is run.
"""
import argparse
import json
import os
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
PAGES = HERE.parents[3] / "skills"
LAMP = HERE.parents[2] / "deploy/robots/lamp"


def picks():
    asked = {"ask-grok", "faq", "move", "pose", "prepare-unplug"}
    sentences = []
    for page in sorted(PAGES.glob("*/SKILL.md")):
        when = re.search(r"^when: (.+)$", page.read_text(), re.M)
        if when and page.parent.name not in asked:
            sentences.append(f"- {page.parent.name}: {when[1]}")
    assert len(sentences) == 19
    system = (LAMP / "thought/fits.md").read_text().strip().replace("SKILLS", "\n".join(sentences))
    for line in (HERE / "unwell.jsonl").read_text().splitlines():
        m = json.loads(line)
        now = ("Now:\nIt is {clock}.\nWho is there: {who}.\nWhat you see: {doing}\n"
               "Heard: {said}.\nThe room: {room}.\nYour own parts: {lamp_itself}.").format(**m)
        yield m["n"], dict(messages=[dict(role="system", content=system), dict(role="user", content=now)],
                           reasoning_effort="low")


def retries():
    told = runpy.run_path(str(HERE.parent / "light-asked/asked.py"))["TOLD"]
    for file, indexes in [("asks", {1, 4}), ("fresh", {2, 25, 28})]:
        talk = json.loads((HERE / "talk.json").read_text())
        tools = talk["tools"]
        for tool in tools:
            fn = tool["function"]
            if fn["name"] == "web_search":
                fn["name"] = "look_up_web"
            if fn["name"] == "prepare_to_unplug" and file == "fresh":
                page = (PAGES / "prepare-unplug/SKILL.md").read_text()
                brief = re.search(r"^description: (.+)$", page, re.M)[1]
                fn["description"] = brief + " It begins at once," + fn["description"].split(" It begins at once,")[1]
        for i, line in enumerate((HERE / (file + ".jsonl")).read_text().splitlines(), 1):
            row = json.loads(line)
            n = row.get("n", i)
            if n in indexes:
                messages = [dict(role="system", content=talk["system"]), dict(role="user", content=row["said"]),
                            dict(role="user", content=told.format(each="[prepare_to_unplug]") + "\n/no_think")]
                yield f"{file}-{n}", dict(messages=messages, tools=tools, temperature=0.3, reasoning_effort="none")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--only", choices=("retries", "picks"))
    args = parser.parse_args()
    send = runpy.run_path(str(HERE.parent / "light-asked/asked.py"))["ask"]
    replay, moments = list(retries()), list(picks())
    assert len(replay) == 5 and {n for n, _ in moments} == set(range(261, 281))
    if args.check:
        print(len(replay), "written calls,", len(moments), "unkeyed moments")
        return
    model, base = next(row.split()[1:3] for row in (LAMP / "models").read_text().splitlines()
                       if row.startswith("pai-thought "))
    url = os.environ.get("URL", base).rstrip("/") + "/chat/completions"
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    failed = 0
    for n, body in {"retries": replay, "picks": moments, None: replay + moments}[args.only]:
        answer, error = send(url, key, dict(body, model=os.environ.get("MODEL", model), stream=False))
        print(n, answer, error, flush=True)
        failed += answer is None
        if failed == 2:
            break


if __name__ == "__main__":
    main()
