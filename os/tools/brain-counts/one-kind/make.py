#!/usr/bin/env python3
"""Writes asks.json for kinds.py: python3 -B make.py HEAD [LINES ASKS], in a checkout that has HEAD (the skills joined, each kind with its own switch, 0.520).

What the talk is told of the skills is taken from HEAD's own files, put together as `acts.rs` does it (`Listed::of`, `skill_note`, `turn_skills`).
All around it is one of my-three's questions, and before the line stands one ordinary exchange. Every line is invented."""
import json
import pathlib
import re
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
HEAD = sys.argv[1]
LINES, ASKS = sys.argv[2:4] if len(sys.argv) > 2 else ("lines.json", "asks.json")
JOINED = {"stand-up": ("comfort-break", "stretch-break"), "posture": ("sit-back",)}


def show(path):
    return subprocess.run(["git", "show", f"{HEAD}:{path}"], capture_output=True, text=True, check=True, cwd=ROOT).stdout


def rust(text):
    """The words of a Rust string: a backslash at a line's end goes with what the next one begins with."""
    return re.sub(r"\\\n\s*", "", text).replace("\\n", "\n").replace('\\"', '"')


def front(name):
    head = show(f"skills/{name}/SKILL.md").split("---")[1]
    return dict(re.findall(r"^(description|when): (.*)$", head, re.M))


def short(text, most):
    if len(text.encode()) <= most:
        return text
    return text.encode()[: most - 3].decode(errors="ignore").rsplit(" ", 1)[0] + "…"


ACTS = show("os/crates/mind/src/acts.rs")
NOTE = rust(re.search(r'text\.push_str\(\s*"(\\n\\nWhat you do by yourself.*?)",\s*\);', ACTS, re.S)[1])
OTHERS = rust(re.search(r'text\.push_str\("(\\n\\nHow others[^"]*)"\)', ACTS)[1])
TELLS = rust(re.search(r'&format!\(\s*"(Turn a skill below.*?)\{what\}"', ACTS, re.S)[1])
BESIDE = re.search(r'what\.push_str\("( What you do by yourself, and[^"]*)"\)', ACTS)[1]
EACH = re.search(r'format!\("( What each of the others does:)\{each\}"\)', ACTS)[1]
ALONE = re.search(r'format!\("(Of \{of\} only this[^"]*)"', ACTS)[1]
OFF = re.search(r'SkillTurn::Off \{\s*return Some\("([^"]*)"', ACTS)[1]
MOST = int(re.search(r"BRIEF_MOST: usize = ([\d_]+)", subprocess.run(["git", "grep", "-h", "BRIEF_MOST: usize", HEAD, "--", "os/crates/msgs/src"],
                                                                 capture_output=True, text=True, check=True, cwd=ROOT).stdout)[1].replace("_", ""))


def switches(name):
    """[(switch, its kinds)] in the order of the kinds' names, as `skills/brief` lists them."""
    found = {}
    for kind, old in sorted(tomllib.loads(show(f"skills/{name}/skill.toml")).get("was", {}).items()):
        found.setdefault(f"{old}-alone" if old == name else old, []).append(kind.replace("_", " "))
    return list(found.items())


def unasked(name):
    """`Skill::starts_unasked`: what the talk is told as done by itself."""
    skill = tomllib.loads(show(f"skills/{name}/skill.toml"))
    if skill.get("trigger") or skill.get("triggers") or skill.get("schedule"):
        return True
    return "tool" not in skill and ("when" in front(name) or bool(skill.get("do") or skill.get("limits")))


def main():
    old = json.loads((HERE.parent / "my-three/asks.json").read_text(encoding="utf-8"))
    system = "\n".join(old["once"][old["asks"][0]["system"]])
    tools = old["once"][old["asks"][0]["tools"]]
    turn = next(tool["function"] for tool in tools if tool["function"]["name"] == "turn_skills")
    gone = {one for kinds in JOINED.values() for one in kinds}
    listed = [name for name in turn["parameters"]["properties"]["skills"]["items"]["enum"] if name not in gone]
    there = set(subprocess.run(["git", "ls-tree", "--name-only", f"{HEAD}:skills"], capture_output=True, text=True, check=True, cwd=ROOT).stdout.split())
    listed = [name for name in listed if name in there]
    told = {name: front(name) for name in listed}
    does = {name: short(told[name]["description"], MOST) for name in listed}
    itself = [name for name in listed if unasked(name)]
    names, others = [], []
    for name in listed:
        names.append(name)
        if name not in itself:
            others.append(f"\n- {name}: {does[name]}")
        for switch, kinds in switches(name):
            names.append(switch)
            others.append(f"\n- {switch}: " + ALONE.replace("{of}", name).replace("{}", ", ".join(kinds)))
    turn["parameters"]["properties"]["skills"]["items"]["enum"] = names
    turn["description"] = TELLS + BESIDE + EACH + "".join(others)

    cases, asks = json.loads((HERE / LINES).read_text(encoding="utf-8")), []
    marks = ('- 20 s ago, you asked: "How about standing up for a minute?" (one of your skills: stand-up)', "\n\nIf someone says they might harm")
    assert all(system.count(mark) == 1 for mark in marks)
    for case in cases:
        off = set(case.get("off", ()))
        mine = {switch for switch, _ in switches(case["skill"])}
        assert off <= mine and set(case["ends_off"]) <= mine, case
        note = NOTE + "".join(f"\n- {name} ({OFF if name == case['skill'] and off == mine else 'on'}): {does[name]}" for name in itself)
        if off:
            note += OTHERS + "".join(f"\n- {switch}: {OFF}" for switch, _ in switches(case["skill"]) if switch in off)
        said = marks[0].replace("How about standing up for a minute?", case["lamp"]).replace("skills: stand-up", f"skills: {case['skill']}")
        text = system.replace(marks[0], said).replace(marks[1], note + marks[1])
        asks.append({**case, "switches": sorted(mine), "system": text})
    # What is the same in every question stands once.
    once = {"tools": tools, "head": HEAD}
    (HERE / ASKS).write_text(json.dumps({**once, "asks": asks}, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
    print(len(asks), "questions,", len(itself), "it does by itself:", ", ".join(itself))


main()
