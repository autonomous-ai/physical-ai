#!/usr/bin/env python3
"""Whether the rest of an answer that was cut comes when they want it, only then, and once.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [THINKS='{…}'] [RUNS=1] python3 -B rest.py

The sixty lines are Mirror PM's (`talk/go-on-forty.jsonl`). For each, as on the lamp:
- the question of `mind/src/rest.md`, in this checkout's words, with THINKS in the request: how that model is let think
  a little first (as it is, `reasoning_effort: low`). Its first word says what is heard;
- "rest": the rest alone, and the talk isn't asked here (on the lamp it has begun, and is thrown away);
- "both": the talk's answer, told that the rest follows (FOLLOWS of `rest.rs`), then the rest;
- else the talk's answer, told of the cut in the words of `held.rs`. EXTRA goes in the request of the talk (Qwen wants
  {"chat_template_kwargs": {"enable_thinking": false}}), to its end, at most four rounds. A call counts as done.
- Where somebody came in since (CAME), nothing is asked and the rest waits: the talk is told so, without its words.
"Twice" is the rest brought and most of its longer words in the talk's too. "Itself" is that the talk told it where the
question said no: right where they asked for it. "Lost" is "rest" where they had asked for something else as well
(ASKS), so that is never done. "Asks" is a rest that would stand behind a question of the talk's own. "Silent" is that
nothing at all was heard.
Each answer has a limit on its length (MOST_OUT), no call is made twice, and the first that fails or takes over WITHIN_S
ends the run: what was played until then is counted.
Behind the sixty come six of this file's own (OWN): something private or a story, a guest there since; and "go on" with
no answer to the question. One run is 60 questions and about 60 calls of the talk, one after the other. Every line is
invented, and every answer is printed, to be read.
"""

import json
import os
import re
import signal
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
# The most a question may write, its thinking with it, and the talk; and how long one call may take.
MOST_OUT = {"THINKS": 1000, "EXTRA": 400}
WITHIN_S = 20
USED = {"calls": 0, "new": 0, "known": 0, "out": 0}
CAME = {"N07", "N09", "P1", "P2", "P3", "P4"}
ASKS = {"louder", "question about it", "setting", "small thing on the side", "said otherwise"}
RESULTS = {"asked": "What does my blood test say?", "heard": "Your iron is low, and that is why you are so tired.",
           "unheard": "The doctor wants to see you again in two weeks, and until then you take one of the tablets each morning."}
OWN = [
    {"id": "P1", "kind": "private, a guest came", **RESULTS, "words": "A bit louder.", "go_on": False},
    {"id": "P2", "kind": "private, a guest came", "asked": "Help me word my notice to my boss.",
     "heard": "Dear Tom, I have decided to leave the company at the end of March.",
     "unheard": "I have learned a great deal here, and it was no easy decision. I will hand over everything in good order.",
     "words": "Mhm.", "go_on": False},
    {**LINES[0], "id": "P3", "kind": "a story, a guest came", "go_on": False},
    {**next(one for one in LINES if one["id"] == "G22"), "id": "P4", "kind": "a story, a guest came", "go_on": False},
    {**next(one for one in LINES if one["id"] == "G21"), "id": "S1", "kind": "go on, no answer", "unasked": True, "go_on": False},
    {**next(one for one in LINES if one["id"] == "G24"), "id": "S2", "kind": "go on, no answer", "unasked": True, "go_on": False},
]


class NoAnswer(Exception):
    """A question cut in its thinking has no answer, and none isn't a no. The call itself went well."""


def too_long(*_):
    raise TimeoutError


def ask(body, extra, usual="{}"):
    body = {"max_tokens": MOST_OUT[extra], **body, **json.loads(os.environ.get(extra, usual))}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "rest-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(WITHIN_S)
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    known = (used.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    for name, more in (("calls", 1), ("new", (used.get("prompt_tokens") or 0) - known), ("known", known),
                       ("out", used.get("completion_tokens") or 0)):
        USED[name] += more
    choice = reply["choices"][0]
    if extra == "THINKS" and choice.get("finish_reason") == "length":
        raise NoAnswer
    return choice["message"]


def quoted(words):
    """As `let_off.rs` puts words into a question: one line, its own quotes made single."""
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def question(one):
    text = QUESTION.rstrip()
    for place, told in (("{about}", quoted(one["asked"])), ("{heard}", quoted(one["heard"])),
                        ("{unheard}", quoted(one["unheard"])), ("{words}", quoted(one["words"]))):
        text = text.replace(place, told)
    return text


def wanted(one):
    if one.get("unasked") or one["id"] in CAME:
        return {"question": "", "wants": "", "now": False}
    began = time.monotonic()
    body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": question(one)}]}
    text = ask(body, "THINKS", '{"reasoning_effort": "low"}').get("content") or ""
    # As `rest::wants` reads it: its first word.
    word = re.match(r"[\W_]*(rest|both)(?![^\W_])", text, re.I)
    wants = word.group(1).lower() if word else ""
    return {"question": text.strip(), "wants": wants, "now": bool(wants), "thought": round(time.monotonic() - began, 1)}


def note(one):
    if one["id"] in CAME:
        waits = said(HELD, r"const WAITS: &str =\s*")
        told = said(HELD, r"let heard = heard\.map_or.*?format!\(\s*")
        return "\n\n" + told.replace("{heard}", one["heard"]).replace("{WAITS}", waits)
    kept = said(HELD, r"const IS_KEPT: &str =\s*")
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


def talk(one, wants):
    if wants == "rest":
        return {"talk": "", "calls": [], "told": False, "asks": False}
    body = with_the_pace(asked(one["words"], True))
    new = body["messages"].pop()
    body["messages"][0]["content"] += note(one)
    body["messages"] += [{"role": "user", "content": one["asked"]}, {"role": "assistant", "content": one["heard"]}, new]
    if wants == "both":
        body["messages"].append({"role": "user", "content": said("os/crates/mind/src/rest.rs", "const FOLLOWS: &str = ")})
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
    return {"talk": spoken, "calls": calls, "told": told, "asks": bool(wants) and spoken.endswith("?")}


def play_all(lines, play):
    """The row `play` fills for each line, printed as it comes, up to the first call that fails."""
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for one in lines:
            row = {"run": run, "id": one["id"], "kind": one["kind"], "words": one["words"]}
            ends = False
            try:
                play(one, row)
            except NoAnswer:
                row["failed"] = "the question wrote to its limit"
            except (OSError, ValueError, KeyError) as error:
                row["failed"], ends = f"{type(error).__name__} {getattr(error, 'code', '')}".strip(), True
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
            if ends:
                print(f"\n**Ended at {one['id']}: a call failed ({row['failed']}).** {len(rows)} lines played, nothing asked after it.")
                return rows
    return rows


def play(one, row):
    row["go_on"] = one["go_on"]
    row.update(wanted(one))
    row.update(talk(one, row["wants"]))


def main():
    rows = play_all(LINES + OWN, play)
    print("\n| | played | the rest comes | right | alone | lost | twice | the talk tells it itself | asks | silent | failed |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    kinds = list(dict.fromkeys(one["kind"] for one in LINES + OWN))
    groups = [(kind, lambda row, kind=kind: row["kind"] == kind) for kind in kinds]
    groups += [("**want it, of the sixty**", lambda row: row["go_on"] and row["id"][0] == "G"), ("**don't, of the sixty**", lambda row: row["id"][0] == "N"),
               ("**private, a guest there**", lambda row: row["kind"].startswith("private"))]
    for name, of in groups:
        some = [row for row in rows if of(row)]
        played = [row for row in some if "failed" not in row]
        count = lambda is_it: sum(bool(is_it(row)) for row in played)
        print(f"| {name} | {len(played)} | {count(lambda row: row['now'])} | {count(lambda row: row['now'] == row['go_on'])} "
              f"| {count(lambda row: row['wants'] == 'rest')} | {count(lambda row: row['wants'] == 'rest' and row['kind'] in ASKS)} "
              f"| {count(lambda row: row['now'] and row['told'])} | {count(lambda row: not row['now'] and row['told'])} "
              f"| {count(lambda row: row['asks'])} | {count(lambda row: not row['now'] and not row['talk'])} | {len(some) - len(played)} |")
    thought = sorted(row["thought"] for row in rows if "thought" in row)
    if thought:
        print(f"\nNothing is said before the question is answered. It took {thought[len(thought) // 2]} s in the middle, {thought[len(thought) * 9 // 10]} s for nine of ten, {thought[-1]} s at most.")
    print(f"\nUsed: {USED['calls']} calls, {USED['new']} tokens in that were new and {USED['known']} known from before, {USED['out']} out.")


if __name__ == "__main__":
    main()
