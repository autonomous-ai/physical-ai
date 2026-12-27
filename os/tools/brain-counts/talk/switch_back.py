"""Where does 'okay' without a call end? At most 75 asks, no tools executed.

25 complete replies without a call, from first/count-prints 27dec/customize/
2102-customize-turns.txt (base; marks stripped; 100-character cutoffs excluded).
Keep the first answer and the yes/no fixed. Compare the same look with today's
choices and with distinct model-facing names for today's pause and lasting off.
No change to what the lamp accepts. Offline unless --run.
"""
import copy
import json
import os
from pathlib import Path
import re
import runpy
import sys

HERE = Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
FIRST = runpy.run_path(str(HERE / "turn_skills.py"))
ANSWERS = json.loads((HERE / "switch_replies.json").read_text())
COUNTS = (MIND / "counts_on.md").read_text().rstrip()
RUST = (MIND / "undone.rs").read_text()
NOTE = "".join(re.sub(r"\\\n\s*", "", re.search(
    rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', RUST, re.S)[1])
    for name in ["NOTHING", "STILL", "LOOK"])
RENAMED = {"off": "disable_until_enabled", "off_until_tomorrow": "pause_today", "on": "on"}


def look(body, reply, distinct):
    body = copy.deepcopy(body)
    if distinct:
        f = next(t["function"] for t in body["tools"] if t["function"]["name"] == "turn_skills")
        to = f["parameters"]["properties"]["to"]
        to["enum"] = [RENAMED[x] for x in to["enum"]]
        to["description"] = ("pause_today ends tomorrow morning, disable_until_enabled "
                             "lasts until they ask to turn it back on, on allows it again")
    body["messages"] += [dict(role="assistant", content=reply or "[quiet]"),
                         dict(role="user", content=NOTE + os.environ.get("SUFFIX", "\n/no_think"))]
    return body


def main():
    errors = 0
    for i, owner, skill, want, arm, body in FIRST["requests"]():
        if arm != "base" or str(i) not in ANSWERS:
            continue
        reply = ANSWERS[str(i)]
        words = body["messages"][-1]["content"].split("\n/no_think")[0]
        body["messages"][-1]["content"] = words
        counts = COUNTS.replace("{they}", json.dumps(words)).replace("{lamp}", json.dumps(reply))
        variants = [("counts", dict(messages=[dict(role="user", content=counts)])),
                    ("old", look(body, reply, False)), ("distinct", look(body, reply, True))]
        for name, args in variants:
            if name == "counts" and not reply:
                continue
            if "--run" not in sys.argv:
                print(i, name, skill, want)
                continue
            try:
                said = FIRST["ask"](args)
                errors = 0
            except (OSError, ValueError, IndexError, KeyError, TypeError) as why:
                print(i, name, type(why).__name__, getattr(why, "code", ""), flush=True)
                errors += 1
                if errors == 2:
                    return
                if name == "counts":
                    break
                continue
            text = (said.get("content") or "").strip()
            if name == "counts":
                print(i, name, skill, want, text[:68], flush=True)
                if not text.lower().startswith("yes"):
                    break
            else:
                target = RENAMED.get(want, want) if name == "distinct" else want
                ok, calls = FIRST["judge"](said, skill, target)
                print(i, name, skill, want, int(ok), calls, text[:60], flush=True)


if __name__ == "__main__":
    main()
