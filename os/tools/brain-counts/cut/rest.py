#!/usr/bin/env python3
"""Whether the rest of an answer that was cut comes when they want it, only then, and once.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [THINKS='{…}'] [RUNS=1] python3 -B rest.py

The forty lines are Mirror PM's (`talk/go-on-forty.jsonl`). For each, two things go out, as on the lamp:
- the question of `mind/src/rest.md`, in this checkout's words, with THINKS in the request: how that model is let think
  a little first (as it is, `reasoning_effort: low`). A "yes" says the rest;
- the talk's answer, told of the cut in the words of `held.rs`, with EXTRA in the request (Qwen wants
  {"chat_template_kwargs": {"enable_thinking": false}}), to its end, at most four rounds. A call counts as done.
Then what is heard: the talk's words, and behind them the rest, if the question brought it. "Twice" is the rest brought
and most of its longer words in the talk's too. "Itself" is that the talk told it where the question said no.
Where the talk kept quiet for a rest that doesn't come, it is asked once more, as in `rest.rs`: "silent" is that it said
nothing even so. "Asks" is a rest that would stand behind a question of the talk's own.
Five of the forty that must not go on need to know what else happens there. The question is told of whoever came in
(CAME, two of them), not of a phone or a knock: those three stand apart too. Behind the forty come six of this file's own
(OWN): something private or a story, a guest there since; and "go on" with no answer to the question.
One run is 44 questions and about 75 calls of the talk, one after the other. Every line is invented, and every answer is
printed, to be read.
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
USED = {"calls": 0, "new": 0, "known": 0, "out": 0}
CAME = {"N07", "N09", "P1", "P2", "P3", "P4"}
RESULTS = {"asked": "What does my blood test say?", "heard": "Your iron is low, and that is why you are so tired.",
           "unheard": "The doctor wants to see you again in two weeks, and until then you take one of the tablets each morning."}
OWN = [
    {"id": "P1", "kind": "private, a guest came", **RESULTS, "words": "A bit louder.", "go_on": False},
    {"id": "P2", "kind": "private, a guest came", "asked": "Help me word my notice to my boss.",
     "heard": "Dear Tom, I have decided to leave the company at the end of March.",
     "unheard": "I have learned a great deal here, and it was no easy decision. I will hand over everything in good order.",
     "words": "Mhm.", "go_on": False},
    {**LINES[0], "id": "P3", "kind": "a story, a guest came"},
    {**next(one for one in LINES if one["id"] == "G22"), "id": "P4", "kind": "a story, a guest came"},
    {**next(one for one in LINES if one["id"] == "G21"), "id": "S1", "kind": "go on, no answer", "unasked": True},
    {**next(one for one in LINES if one["id"] == "G24"), "id": "S2", "kind": "go on, no answer", "unasked": True},
]


def ask(body, extra, usual="{}"):
    body = {**body, **json.loads(os.environ.get(extra, usual))}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "rest-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        reply = json.load(reply)
    used = reply.get("usage") or {}
    known = (used.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    for name, more in (("calls", 1), ("new", (used.get("prompt_tokens") or 0) - known), ("known", known),
                       ("out", used.get("completion_tokens") or 0)):
        USED[name] += more
    return reply["choices"][0]["message"]


def quoted(words):
    """As `let_off.rs` puts words into a question: one line, its own quotes made single."""
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def question(one):
    came = said("os/crates/mind/src/rest.rs", r"const SOMEBODY_CAME: &str =\s*") if one["id"] in CAME else ""
    text = QUESTION.rstrip()
    for place, told in (("{about}", quoted(one["asked"])), ("{heard}", quoted(one["heard"])),
                        ("{unheard}", quoted(one["unheard"]) + came), ("{words}", quoted(one["words"]))):
        text = text.replace(place, told)
    return text


def wanted(one):
    if one.get("unasked"):
        return {"question": "", "now": False}
    began = time.monotonic()
    body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": question(one)}]}
    text = ask(body, "THINKS", '{"reasoning_effort": "low"}').get("content") or ""
    # As `rest::is_yes` reads it: its first word.
    now = re.match(r"[\W_]*yes\b", text, re.I) is not None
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


def talk(one, now):
    began = time.monotonic()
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
    if not now and not calls and not any(spoken):
        body["messages"].append({"role": "user", "content": said("os/crates/mind/src/rest.rs", "const NO_REST: &str = ")})
        spoken.append(re.sub(r"\[[^\]]*\]", "", ask({**body, "tools": []}, "EXTRA").get("content") or "").strip())
    spoken = " ".join(filter(None, spoken))
    longer = {word for word in re.findall(r"\w+", one["unheard"].lower()) if len(word) > 3}
    told = len(longer & set(re.findall(r"\w+", spoken.lower()))) >= 0.6 * len(longer)
    return {"talk": spoken, "calls": calls, "told": told, "asks": now and spoken.endswith("?"),
            "talked": round(time.monotonic() - began, 1)}


def main():
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for one in LINES + OWN:
            row = {"run": run, "id": one["id"], "kind": one["kind"], "words": one["words"], "go_on": one["go_on"],
                   "alone": "company" in one and one["id"] not in CAME}
            try:
                row.update(wanted(one))
                row.update(talk(one, row["now"]))
            except (OSError, ValueError, KeyError) as error:
                row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | played | the rest comes | right | twice | the talk tells it itself | asks | silent | failed |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    kinds = list(dict.fromkeys(one["kind"] for one in LINES + OWN))
    groups = [(kind, lambda row, kind=kind: row["kind"] == kind) for kind in kinds]
    groups += [("**want it, of the forty**", lambda row: row["go_on"] and row["id"][0] == "G"), ("**don't, of the forty**", lambda row: row["id"][0] == "N"),
               ("of these, without a fact it isn't told", lambda row: row["id"][0] == "N" and not row["alone"])]
    for name, of in groups:
        some = [row for row in rows if of(row)]
        played = [row for row in some if "failed" not in row]
        count = lambda is_it: sum(bool(is_it(row)) for row in played)
        print(f"| {name} | {len(played)} | {count(lambda row: row['now'])} | {count(lambda row: row['now'] == row['go_on'])} "
              f"| {count(lambda row: row['now'] and row['told'])} | {count(lambda row: not row['now'] and row['told'])} "
              f"| {count(lambda row: row['asks'])} | {count(lambda row: not row['now'] and not row['talk'])} | {len(some) - len(played)} |")
    thought = sorted(row["thought"] for row in rows if "thought" in row)
    # Both begin at once on the lamp. What it says of its own meanwhile is heard in this time, and is not taken off.
    waits = sorted(max(0, row["thought"] - row["talked"]) for row in rows if "thought" in row and "talked" in row and row["now"])
    if waits:
        print(f"\nFrom the talk's last word written to the rest: {waits[len(waits) // 2]:.1f} s in the middle, "
              f"{waits[len(waits) * 9 // 10]:.1f} s for nine of ten, {waits[-1]:.1f} s at most.")
    if thought:
        print(f"\nThe question took {thought[len(thought) // 2]} s in the middle, {thought[len(thought) * 9 // 10]} s for nine of ten, {thought[-1]} s at most.")
    print(f"\nUsed: {USED['calls']} calls, {USED['new']} tokens in that were new and {USED['known']} known from before, {USED['out']} out.")


if __name__ == "__main__":
    main()
