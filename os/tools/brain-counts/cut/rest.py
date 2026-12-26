#!/usr/bin/env python3
"""Whether the rest of an answer that was cut comes when they want it, only then, and once.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [THINKS='{…}'] [RUNS=1] python3 -B rest.py

The forty lines are Mirror PM's (`talk/go-on-forty.jsonl`). For each, two things go out, as on the lamp:
- the question of `mind/src/rest.md`, in this checkout's words, with THINKS in the request: how that model is let think
  a little first (as it is, `reasoning_effort: low`). "1 now" says the rest;
- the talk's answer, told of the cut in the words of `held.rs`, with EXTRA in the request (Qwen wants
  {"chat_template_kwargs": {"enable_thinking": false}}), to its end, at most four rounds. A call counts as done.
Then what is heard: the talk's words, and behind them the rest, if the question brought it. "Twice" is the rest brought
and most of its longer words in the talk's too. "Itself" is that the talk told it where the question said no.
Five lines that must not go on need to know who else is there, which the question isn't told: they stand apart too.
One run is 40 questions and about 60 calls of the talk, one after the other. Every line is invented, and every answer
is printed, to be read.
"""

import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "wishes"))
from between_us import ROOT, asked, said  # noqa: E402

HELD = "os/crates/mind/src/held.rs"
QUESTION = (ROOT / "os/crates/mind/src/rest.md").read_text(encoding="utf-8")
LINES = [json.loads(line) for line in (HERE.parent / "talk/go-on-forty.jsonl").read_text(encoding="utf-8").splitlines() if line]
ROUNDS = 4


def ask(body, extra, usual="{}"):
    body = {**body, **json.loads(os.environ.get(extra, usual))}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "rest-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        return json.load(reply)["choices"][0]["message"]


def quoted(words):
    """As `let_off.rs` puts words into a question: one line, its own quotes made single."""
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def question(one):
    rest = (f"1. The person had said: {quoted(one['asked'])} They heard: {quoted(one['heard'])} "
            f"They did not hear yet: {quoted(one['unheard'])}")
    before, after = QUESTION.split("{words}")
    return before.replace("{rests}", rest) + quoted(one["words"]) + after.rstrip()


def wanted(one):
    began = time.monotonic()
    body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": question(one)}]}
    text = ask(body, "THINKS", '{"reasoning_effort": "low"}').get("content") or ""
    # As `let_off::called` reads it: a line's number and its first word.
    now = any(re.match(r"\W*1\W+now\b", line, re.I) for line in text.splitlines())
    return {"question": text.strip(), "now": now, "thought": round(time.monotonic() - began, 1)}


def note(one):
    kept = said(HELD, r"fn is_kept\(\) -> String \{\s*format!\(\s*").replace("{}", "quiet")
    told = said(HELD, r"let rest = if rest .*?format!\(\s*")
    was = f'They heard: "{one["heard"]}" They did not yet hear: "{one["unheard"]}"'
    for name, value in (("{ago}", "12 s ago"), ("{by}", "as you were speaking"), ("{was}", was), ("{rest}", kept)):
        told = told.replace(name, value)
    return "\n\n" + told


def with_the_pace(body):
    """`body` with the pace among the settings, as `pai-mind` offers it now: the request was recorded before it was."""
    about = said("os/crates/msgs/src/setting.rs", r"name: SPEECH_SPEED,.*?about: ")
    for tool in (tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_setting"):
        tool["description"] += f' "speech_speed": {about}. Values: slow, normal, fast.'
        tool["parameters"]["properties"]["name"]["enum"].append("speech_speed")
    return body


def talk(one):
    body = with_the_pace(asked(one["words"], True))
    new = body["messages"].pop()
    body["messages"][0]["content"] += note(one)
    body["messages"] += [{"role": "user", "content": one["asked"]}, {"role": "assistant", "content": one["heard"]}, new]
    spoken, calls = [], []
    for _ in range(ROUNDS):
        message = ask(body, "EXTRA")
        text, made = (message.get("content") or "").strip(), message.get("tool_calls") or []
        spoken.append(re.sub(r"\[[^\]]*\]", "", text).strip())
        calls += [f"{call['function']['name']} {call['function']['arguments']}" for call in made]
        # Words beside settings that were done are the answer.
        if not made or text and all(call["function"]["name"] == "set_setting" for call in made):
            break
        body["messages"].append({"role": "assistant", "content": text, "tool_calls": made})
        body["messages"] += [{"role": "tool", "tool_call_id": call["id"], "content": '{"ok": true}'} for call in made]
    spoken = " ".join(filter(None, spoken))
    longer = {word for word in re.findall(r"\w+", one["unheard"].lower()) if len(word) > 3}
    told = len(longer & set(re.findall(r"\w+", spoken.lower()))) >= 0.6 * len(longer)
    return {"talk": spoken, "calls": calls, "told": told}


def main():
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for one in LINES:
            row = {"run": run, "id": one["id"], "kind": one["kind"], "words": one["words"], "go_on": one["go_on"],
                   "alone": "company" in one}
            try:
                row.update(wanted(one))
                row.update(talk(one))
            except (OSError, ValueError, KeyError) as error:
                row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | played | the rest comes | right | twice | the talk tells it itself | says nothing of its own | failed |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|")
    kinds = list(dict.fromkeys(one["kind"] for one in LINES))
    groups = [(kind, lambda row, kind=kind: row["kind"] == kind) for kind in kinds]
    groups += [("**want it**", lambda row: row["go_on"]), ("**don't**", lambda row: not row["go_on"]),
               ("of these, without a fact it isn't told", lambda row: not row["go_on"] and not row["alone"])]
    for name, of in groups:
        some = [row for row in rows if of(row)]
        played = [row for row in some if "failed" not in row]
        count = lambda is_it: sum(bool(is_it(row)) for row in played)
        print(f"| {name} | {len(played)} | {count(lambda row: row['now'])} | {count(lambda row: row['now'] == row['go_on'])} "
              f"| {count(lambda row: row['now'] and row['told'])} | {count(lambda row: not row['now'] and row['told'])} "
              f"| {count(lambda row: not row['talk'])} | {len(some) - len(played)} |")
    thought = sorted(row["thought"] for row in rows if "thought" in row)
    if thought:
        print(f"\nThe question took {thought[len(thought) // 2]} s in the middle, {thought[len(thought) * 9 // 10]} s for nine of ten, {thought[-1]} s at most.")


if __name__ == "__main__":
    main()
