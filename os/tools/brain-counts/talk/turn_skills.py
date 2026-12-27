"""First calls only, 38 lines x three readings. No robot or tools run.

Quiet df72e3bc two-skills/asks.json (yours), Look-up bbe219cf my_skills.py
(YOURS with ask-2000). Moves #13006 c8121514722 reported the last request
only. Reconstructed history with dd67593332 requests and Quiet's tool set.
'Stop nodding' is counted strictly here as one action. Print every call
so an ambiguous request can be read separately. No credit for a promise.

Offline by default. --run uses the assigned Qwen URL, KEY, MODEL.
"""
import argparse
import copy
import json
import os
import urllib.request
from collections import Counter
from pathlib import Path

DESCRIPTION = ("Change whether a skill can run in future, even one they ask for. "
               "They may mean the one behind what just happened. Choose by what it does. "
               "Pause for today with off_until_tomorrow, disable with off, allow again with on. "
               "Stopping just this once leaves the skill on. To check, omit `to`. "
               "For a reminder they set, use their list of reminders instead. What each does:")
NOTE = ("Whether a skill may run again is theirs to decide. When they change that, "
        "call turn_skills before you answer, even in reply to your question. "
        "Use what just happened to tell which skill they mean. Stopping just this once "
        "leaves its switch alone.")
ARMS = ["base", "description", "note"]


def requests():
    data = json.loads(Path(__file__).with_suffix(".json").read_text())
    for i, (owner, skill, want, t, s, talk) in enumerate(data["cases"]):
        for arm in ARMS[i % 3:] + ARMS[:i % 3]:
            tools = copy.deepcopy(data["once"][t])
            system = data["once"][s]
            for tool in tools:
                f = tool["function"]
                if f["name"] == "web_search":
                    f["name"] = "look_up_web"
                if f["name"] == "turn_skills":
                    assert skill in f["parameters"]["properties"]["skills"]["items"]["enum"]
                    if arm == "description":
                        f["description"] = DESCRIPTION + "\n" + f["description"].split("\n", 1)[1]
            if arm == "note":
                system += "\n\n" + NOTE
            messages = [dict(role="system", content=system), *copy.deepcopy(talk)]
            messages[-1]["content"] += os.environ.get("SUFFIX", "\n/no_think")
            yield i, owner, skill, want, arm, dict(messages=messages, tools=tools)


def judge(reply, skill, want):
    calls = []
    for call in reply.get("tool_calls") or []:
        f = call["function"]
        try:
            args = json.loads(f["arguments"])
        except (ValueError, TypeError):
            args = None
        calls.append((f["name"], args))
    if want == "stop":
        return len(calls) == 1 and calls[0][0] in ("stop", "stop_agent_task"), calls
    if want == "say":
        return bool((reply.get("content") or "").strip()) and not calls, calls
    expected = {"skills": [skill]}
    if want != "check":
        expected["to"] = want
    return calls == [("turn_skills", expected)], calls


def ask(body):
    url = os.environ.get("LOOK_READ_URL") or os.environ["URL"]
    url = url.rstrip("/")
    if not url.endswith("/chat/completions"):
        url += "/chat/completions"
    key = os.environ.get("LOOK_READ_KEY") or os.environ["KEY"]
    model = os.environ.get("LOOK_READ_MODEL") or os.environ.get("MODEL")
    if model:
        body["model"] = model
    if "tools" in body:
        body.update(stream=False, temperature=0.3, max_tokens=400,
                    chat_template_kwargs={"enable_thinking": False})
    else:
        body.update(stream=False, reasoning_effort="low")
    req = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(req, timeout=60) as response:
        return json.load(response)["choices"][0]["message"]


def show_switch(messages, owner, skill):
    # Quiet's two prompts are actually from those skills. No such fact for
    # the requests made out of the blue or the reconstructed moves.
    note = ('To change whether a skill may run again, call turn_skills now. '
            'For a pause today use to="off_until_tomorrow". Only for good use to="off". '
            'To allow it again use to="on". To check, leave out to. '
            'Stopping one action leaves the skill alone.')
    page = messages[0]["content"]
    if owner == "Quiet":
        question = 'you asked: "' + messages[1]["content"] + '"'
        pivot = " To anything else you say what you think of it:"
        assert page.count(question) == page.count(pivot) == 1
        page = page.replace(question, question + f" (skill: {skill})")
        page = page.replace(pivot, " " + note + pivot)
    else:
        page += "\n\n" + note
    messages[0]["content"] = page


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--switch", action="store_true", help="36 first replies, duration beside the line")
    args = parser.parse_args()
    total, right, errors = Counter(), Counter(), 0
    for i, owner, skill, want, arm, body in requests():
        if args.switch:
            if arm != "base" or i in (6, 16):
                continue
            arm = "switch"
            show_switch(body["messages"], owner, skill)
        if not args.run:
            total[owner, arm] += 1
            continue
        try:
            reply = ask(body)
            ok, calls = judge(reply, skill, want)
            errors = 0
        except (OSError, ValueError, IndexError, KeyError, TypeError) as why:
            print(i, arm, "no answer", type(why).__name__, getattr(why, "code", ""), flush=True)
            errors += 1
            if errors == 2:
                break
            continue
        total[owner, arm] += 1
        right[owner, arm] += ok
        print(i, owner, skill, want, arm, int(ok), calls,
              " ".join((reply.get("content") or "").split())[:100], flush=True)
    for key, n in sorted(total.items()):
        print(*key, right[key] if args.run else "offline", "/", n)


if __name__ == "__main__":
    main()
