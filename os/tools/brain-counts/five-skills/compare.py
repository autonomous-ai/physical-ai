"""Paired fresh requests from tests-9674 54bad2913. Same URL, KEY and MODEL as choose.py."""
import copy
import importlib.util
import json
from pathlib import Path
import sys
import urllib.error

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("choose", HERE/"choose.py")
choose = importlib.util.module_from_spec(spec)
spec.loader.exec_module(choose)


def pairs():
    base = json.loads((HERE/"base.json").read_text())
    changed = copy.deepcopy(base)
    desc = json.loads((HERE/"pages.json").read_text())
    for item in changed["tools"]:
        tool = item["function"]
        if tool["name"] in ("turn_skills","start_skill"):
            lines = tool["description"].splitlines()
            for i,line in enumerate(lines):
                for skill,text in desc.items():
                    if line.startswith("- "+skill+": "):
                        lines[i] = "- "+skill+": "+text
            tool["description"] = "\n".join(lines)
    assert changed != base
    rows = [json.loads(x) for x in (HERE/"second.jsonl").read_text().splitlines()]
    assert len(rows)==40
    variants = [("old",base), ("new",changed)]
    for index, r in enumerate(rows):
        mark = r["n"]
        for name,body in variants[::(-1 if index%2 else 1)]:
            yield name,body,r["skill"],mark,r["said"],[]
    # The pilot stop cases had an idle snapshot. Add the lamp's own over-speech fact from
    # mind/src/lib.rs for speech already underway.
    for skill,mark,line,earlier in choose.questions():
        if mark=="stop":
            talking = copy.deepcopy(changed)
            msg = talking["messages"][0]
            msg["content"]+="\n\nYou were speaking when they said this."
            yield "over_words",talking,skill,mark,line,earlier


def main():
    failures = 0
    for version,body,skill,mark,line,earlier in pairs():
        try:
            answer = choose.one(body,line,earlier)
        except (OSError, KeyError, IndexError, ValueError) as exc:
            answer = {"error":type(exc).__name__, "status":getattr(exc, "code", None)}
            failures += 1
        else:
            failures = 0
        print(json.dumps(dict(version=version,skill=skill,mark=mark,line=line,**answer),ensure_ascii=False), flush=True)
        if failures==2:
            break


if __name__=="__main__":
    main()
