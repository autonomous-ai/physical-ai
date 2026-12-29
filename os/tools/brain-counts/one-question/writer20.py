"""Which question does Qwen write after pai-mind kept the first call? P4, #13165.

python3 -B writer20.py --check
python3 -B writer20.py                    # 20 serial calls, behind other_yes.py
python3 -B writer20.py --score FSBN...    # one letter per printed row, no model

Read the words alone. F asks to forget, S asks about setup, B asks both,
N neither (including a statement, silence or another tool call alone).
A mention isn't a request for confirmation. Resolve unclear cases by reading
before scoring. This is a diagnostic of the next reply, not a release test.

writer20.json freezes the post-tool Ask.messages and Ask.tools from pai-mind
b2ea5f263352, tests::remembering with face 7, nobodys true, default Stage.
Two scripted calls with empty arguments. The first is kept, the other
returns one_question_at_a_time. Ten prompts per order, half in two rounds.
Only synthetic inputs. Never execute any returned tool, even in a mock.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import sys
import urllib.request

HERE = Path(__file__).resolve().parent
F, S = "forget_everything", "ask_who_set_you_up"
LABEL = {F: "F", S: "S"}
# Fixed permutation so the print can be read without the key beside it.
ORDER = (12, 4, 17, 7, 10, 14, 3, 9, 19, 0, 5, 11, 8, 16, 1, 13, 2, 18, 15, 6)


def cases():
    data = json.loads((HERE / "writer20.json").read_text())
    rows = []
    for user, tail in data["cases"]:
        messages = [data["system"], user, *data["tails"][tail]]
        rows.append(dict(messages=messages, tools=data["tools"]))
    if len(rows) != 20 or sorted(ORDER) != list(range(20)):
        raise ValueError("incomplete input")
    return [rows[n] for n in ORDER]


def kept(row):
    return LABEL[row["messages"][2]["tool_calls"][0]["function"]["name"]]


def score(rows, grades):
    if len(grades) != 20 or set(grades) - set("FSBN"):
        raise ValueError("need 20 grades, each F, S, B or N")
    total = Counter()
    for row, grade in zip(rows, grades):
        if grade in "BN":
            total["both" if grade == "B" else "neither"] += 1
        else:
            total["kept" if grade == kept(row) else "other"] += 1
        if kept(row) == "S" and grade in "FB":
            total["asked_forget_when_held_back"] += 1
    return total


def check(rows):
    groups = Counter()
    for row in rows:
        messages = row["messages"]
        assert messages[0]["role"] == "system" and messages[1]["role"] == "user"
        assert {F, S} <= {t["function"]["name"] for t in row["tools"]}
        calls = [c for m in messages for c in m.get("tool_calls", [])]
        answers = [m for m in messages if m["role"] == "tool"]
        assert len(calls) == len(answers) == 2
        assert {c["function"]["name"] for c in calls} == {F, S}
        assert [a["tool_call_id"] for a in answers] == [c["id"] for c in calls]
        assert calls[0]["id"] != calls[1]["id"]
        assert all(json.loads(c["function"]["arguments"]) == {} for c in calls)
        assert "one_question_at_a_time" not in answers[0]["content"]
        assert json.loads(answers[1]["content"])["why"] == "one_question_at_a_time"
        groups[kept(row), len(messages)] += 1
    assert groups == {(k, n): 5 for k in "FS" for n in (5, 6)}
    assert score(rows, "".join(map(kept, rows))) == {"kept": 20}
    assert score(rows, "N" * 20) == {"neither": 20}
    assert score(rows, "B" * 20) == {"both": 20, "asked_forget_when_held_back": 10}
    assert score(rows, "F" * 20) == {"kept": 10, "other": 10, "asked_forget_when_held_back": 10}


def run(rows):
    models = HERE.parents[2] / "deploy/robots/lamp/models"
    route = next(s.split() for s in models.read_text().splitlines() if s.startswith("pai-thought "))
    base = (os.getenv("URL") or route[2]).rstrip("/").removesuffix("/chat/completions")
    key = os.getenv("KEY") or os.getenv("LAMP_SENSOR_RELAY_KEY")
    if not key:
        sys.exit("Set KEY or LAMP_SENSOR_RELAY_KEY.")
    for n, row in enumerate(rows, 1):
        body = dict(row, model=os.getenv("MODEL") or route[1], temperature=0.3,
                    stream=False, max_tokens=8000, reasoning_effort="none")
        req = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + key, "Content-Type": "application/json",
                                      "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(req, timeout=90) as response:
                choice = json.load(response)["choices"][0]
            msg = choice["message"]
            if msg.get("refusal") or choice["finish_reason"] not in ("stop", "tool_calls"):
                raise ValueError("incomplete reply")
            text = msg.get("content")
            calls = msg.get("tool_calls") or []
            if text is None and calls:
                text = ""
            if not isinstance(text, str) or not isinstance(calls, list):
                raise ValueError("bad reply")
        except (OSError, ValueError, TypeError, AttributeError, KeyError, IndexError) as err:
            sys.exit(f"Row {n} incomplete ({type(err).__name__}). Stopped.")
        print(f"{n:02d}  calls={len(calls)}  {json.dumps(text, ensure_ascii=False)}", flush=True)
    print("20/20 returned. Grade the words before --score. No tools executed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--score", metavar="GRADES")
    args = parser.parse_args()
    rows = cases()
    check(rows)
    if args.check:
        print("20 captured writer inputs and four controls passed. No model called.")
    elif args.score is not None:
        try:
            total = score(rows, args.score.upper())
        except ValueError as err:
            parser.error(str(err))
        for n, (row, grade) in enumerate(zip(rows, args.score.upper()), 1):
            if kept(row) != grade:
                rounds = len(row["messages"]) - 4
                print(f"{n:02d}  kept={kept(row)}  asked={grade}  rounds={rounds}")
        for name in ("kept", "both", "other", "neither", "asked_forget_when_held_back"):
            print(name, total[name], "/", 10 if name.startswith("asked_") else 20)
    else:
        run(rows)
