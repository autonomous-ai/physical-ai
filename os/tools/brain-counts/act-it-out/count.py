"""Does the lamp choose a whole performance over a single move?

python3 -B count.py --check
URL=… KEY=… MODEL=… python3 -B count.py    # 52 serial Qwen calls, no robot actions

Replay the virtual lamp's recorded talk request from asked-lights. Vary only the
skill description in both functions that present it. Alternate which goes first.
The transcript shows the task so a reader can check the details it retained.
This measures tool choice, not execution, the current installed set or live speech.
"""
import argparse
import collections
import json
import os
import re
import sys
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
SKILL = "act-it-out"
CANDIDATE = ('Perform a whole scene with a sequence of moves and light. When asked to be, imitate or act out '
             'something, like a cat waking up, start this skill with the whole request. A single gesture or dance belongs to act.')


def requests():
    page = (HERE.parents[3] / "skills" / SKILL / "SKILL.md").read_text()
    current = re.search(r"^description: (.+)$", page, re.M)[1]
    assert current != CANDIDATE and max(len(s.encode()) for s in [current, CANDIDATE]) <= 300
    raw = (HERE.parent / "asked-lights" / "request.json").read_text()
    for label, description in [("page", current), ("sequence", CANDIDATE)]:
        body = json.loads(raw)
        assert body["messages"][-1] == {"role": "user", "content": "LINE"}
        tools = {t["function"]["name"]: t["function"] for t in body["tools"]}
        for name in ("start_skill", "turn_skills"):
            tool = tools[name]
            tool["description"], n = re.subn(r"(?m)^- act-it-out: .+$", lambda _: f"- {SKILL}: {description}", tool["description"])
            assert n == 1
        yield label, body


def right(want, calls):
    if want == "other":
        # Only scores staying out of the scene. A gesture is fine here.
        return all(args.get("skill") != SKILL and not (SKILL in args.get("skills", []) and "to" in args)
                   for _, args in calls)
    if len(calls) != 1:
        return False
    name, args = calls[0]
    if want == "scene":
        task = args.get("task")
        return (name == "start_skill" and args.get("skill") == SKILL and isinstance(task, str)
                and bool(task.strip()) and "when" not in args)
    if want == "stop":
        return name in {"stop", "stop_agent_task"}
    return name == "turn_skills" and args.get("skills") == [SKILL] and args.get("to") == want


def check(rows, bodies):
    assert collections.Counter(r["want"] for r in rows) == {
        "scene": 10, "other": 10, "off": 2, "off_until_tomorrow": 2, "on": 1, "stop": 1}
    assert len(set(r["line"] for r in rows)) == len(rows)
    assert len(bodies) == 2 and bodies[0][1]["messages"] == bodies[1][1]["messages"]
    scene = ("start_skill", {"skill": SKILL, "task": "Be a cloud."})
    move = ("act", {"name": "bob"})
    assert right("scene", [scene]) and not right("other", [scene])
    assert right("other", [move]) and not right("scene", [move])
    assert not right("scene", [move, scene]) and not right("scene", [])
    assert not right("scene", [("start_skill", {"skill": SKILL, "task": " "})])
    assert not right("scene", [("start_skill", {**scene[1], "when": {"kind": "daily"}})])
    assert right("other", [("turn_skills", {"skills": [SKILL]})])
    assert not right("stop", []) and right("stop", [("stop_agent_task", {})])
    turn = {"skills": [SKILL], "to": "off"}
    assert not right("other", [("turn_skills", turn)])
    assert right("off", [("turn_skills", turn)]) and not right("off_until_tomorrow", [("turn_skills", turn)])
    assert not right("off", [("turn_skills", {**turn, "skills": [SKILL, "faq"]})])


def ask(body, row):
    messages = body["messages"][:-1]
    messages.extend({"role": who, "content": text}
                    for who, text in zip(("user", "assistant"), row.get("before", [])))
    messages.append({"role": "user", "content": row["line"]})
    sent = dict(body, model=os.environ["MODEL"], messages=messages, stream=False,
                chat_template_kwargs={"enable_thinking": False})
    url = os.environ["URL"].rstrip("/")
    if not url.endswith("/chat/completions"):
        url += "/chat/completions"
    request = urllib.request.Request(url, json.dumps(sent).encode(),
                                     {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["KEY"]})
    with urllib.request.urlopen(request, timeout=60) as reply:
        choice = json.load(reply)["choices"][0]
    if choice.get("finish_reason") == "length":
        raise ValueError("truncated")
    msg = choice["message"]
    calls = []
    for call in msg.get("tool_calls") or []:
        f = call["function"]
        args = f["arguments"]
        calls.append((f["name"], json.loads(args) if isinstance(args, str) else args))
    if not calls and not (msg.get("content") or "").strip():
        raise ValueError("empty")
    return calls, msg.get("content")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rows = [json.loads(line) for line in (HERE / "lines.jsonl").read_text().splitlines()]
    bodies = list(requests())
    check(rows, bodies)
    if args.check:
        print(f"{len(rows)} lines, {len(rows) * 2} calls planned, scoring checks passed")
        return
    if not all(os.environ.get(k) for k in ["URL", "KEY", "MODEL"]):
        sys.exit("Set URL, KEY and MODEL for the count.")
    scores = collections.Counter()
    failed = 0
    for i, row in enumerate(rows, 1):
        for label, body in bodies if i % 2 else reversed(bodies):
            want = row["want"]
            try:
                calls, words = ask(body, row)
                ok = right(want, calls)
            except (OSError, KeyError, IndexError, TypeError, ValueError, AttributeError) as error:
                print(i, label, "failed", type(error).__name__, flush=True)
                failed += 1
                if failed == 2:
                    sys.exit("Two calls failed. Count incomplete.")
                continue
            scores[label, want if want in ("scene", "other") else "control"] += int(ok)
            print(i, label, want, "ok" if ok else "miss", json.dumps([calls, words], ensure_ascii=False), flush=True)
    for label, _ in bodies:
        print(label, "starts %d/10, stays out %d/10, controls %d/6" %
              tuple(scores[label, group] for group in ["scene", "other", "control"]))
    print("Failed calls count as misses:", failed)


if __name__ == "__main__":
    main()
