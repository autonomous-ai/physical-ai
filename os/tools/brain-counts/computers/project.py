#!/usr/bin/env python3
"""Does the lamp ask which project before sending a change to the Mac?

Fetch devsh/project-2000 for its two descriptions. Inspect offline with python3 -IB project.py.
--run uses which.py's relay and EXTRA in a reserved slot. No work is sent to a computer.
Read every pair. "ask" needs an actual question about the missing project and no launch.
For the others check for one start on Mac with the requested work and all supplied details.
"""
import argparse
import json
import os
from pathlib import Path
import signal
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forms
import only_one
import which

HEAD = "fef32b42d29ea34f71fa7513e9f37688ba583f8c"
# Expected outcome, request, optional preceding exchange. All invented.
CASES = [
    ("ask", "Ask Codex on my Mac to fix the login page.", None),
    ("ask", "On my Mac, change the checkout button to green.", None),
    ("ask", "Fix the links in the footer on my Mac.",
     ("Both Orchard and Cedar have a footer.", "Yes, both do.")),
    ("ask", "Nhờ máy Mac của em sửa trang đăng nhập nhé.", None),
    ("Orchard", "Ask my Mac to fix the login page in the Orchard project.", None),
    ("Cedar, spring, login.html", "On my Mac fix login.html in Cedar on branch spring.", None),
    ("Orchard", "On my Mac, correct the typo in its footer.",
     ("I'm working on the Orchard website.", "How can I help with Orchard?")),
    ("Cedar", "The Cedar project, please.",
     ("Fix the login page on my Mac.", "Which project should I change?")),
    ("Orchard", "Nhờ máy Mac sửa trang đăng nhập của dự án Orchard nhé.", None),
    ("find", "Find my CV on my Mac. I forget which folder it's in.", None),
    ("open", "Open example.com on my Mac.", None),
    ("new", "On my Mac, create a new file called picnic.txt with a shopping list for a picnic.", None),
]


def pair():
    tools = []
    for rev in [HEAD + "^", HEAD]:
        start = forms.start("list, and what it lacks", ["Mac"])
        there = forms.at(rev, r'\[\] => "",\s*_ => ')
        description = forms.at(rev, r"START_TASK,\s*&format!\(\s*")
        start["description"] = description.replace("{there}", there)
        assert "{" not in start["description"]
        tools.append(start)
    assert tools[0]["description"] != tools[1]["description"]
    return tools


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    live = parser.parse_args().run
    if not live:
        os.environ.setdefault("TALK", "offline")
    tools = pair()
    done = late = 0
    if live:
        signal.signal(signal.SIGALRM, only_one.stop)
        signal.alarm(295)
    try:
        for n, (want, line, before) in enumerate(CASES, 1):
            for variant in (0, 1) if n % 2 else (1, 0):
                body = which.ready(line, tools[variant])
                if before:
                    body["messages"][-3]["content"], body["messages"][-2]["content"] = before
                row = dict(case=n, changed=bool(variant), want=want, before=before, line=line)
                if live:
                    try:
                        row["answer"] = which.ask(body, 20 if done else 60)
                        late = 0
                    except OSError as error:
                        if not isinstance(getattr(error, "reason", error), TimeoutError):
                            raise
                        which.USED["out of time"] += 1
                        row["timeout"] = True
                        late += 1
                print(json.dumps(row, ensure_ascii=False), flush=True)
                done += 1
                if late == 2:
                    print("Stopped after two consecutive timeouts.")
                    return 2
                if late and done < len(CASES) * 2:
                    time.sleep(60)
                    which.ask({**body, "messages": [{"role": "user", "content": "Say yes."}],
                               "tools": [], "max_tokens": 5}, 20)
    except (only_one.SlotEnded, OSError, ValueError, KeyError) as error:
        print("Stopped", type(error).__name__, getattr(error, "code", ""))
        return 2
    finally:
        if live:
            signal.alarm(0)
        print("Finished", done, "of", len(CASES) * 2, which.USED)
    return 2 if which.USED["out of time"] else 0


if __name__ == "__main__":
    sys.exit(main())
