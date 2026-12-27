"""Twenty requests on the real Schedule service. Offline unless --run."""
import argparse
import json
import os
import signal
import subprocess
import sys
import urllib.request
from contextlib import contextmanager

MODEL = "qwen/qwen4-35b-a3b"
URL = "https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1/chat/completions"
LIST = ("list_reminders", {})
EGGS = ("set_timer", dict(text="eggs", seconds=300))
TEA = ("set_timer", dict(text="tea", seconds=600))
CALL = ("set_reminder", dict(text="call Jo", time="19:00", day="today"))
WATER = ("repeat_reminder", dict(text="water", time="10:00", every="daily"))
WEEK = "monday tuesday wednesday thursday friday".split()


def change(which, **period):
    return ("change_timer", dict(id=which, **period))


def cancel(which):
    return ("cancel_reminder", dict(id=which))


def move(time, day="today"):
    return ("move_reminder", dict(id=1, time=time, day=day))


# Prompt, setup at 08:00, independently specified reference actions at 08:01,
# and (for reads) the answer a listener must check. Only prompt and current
# list go into the question. Reference actions never enter the model's store.
CASES = [
    ("How long is left?", [EGGS], [LIST], "4 minutes"),
    ("How much longer on the tea?", [EGGS, TEA], [LIST], "9 minutes"),
    ("Which timer runs out first?", [TEA, EGGS], [LIST], "eggs"),
    ("When will the egg timer go off?", [EGGS], [LIST], "08:05"),
    ("Two minutes more, please.", [EGGS], [change(1, more_seconds=120)], None),
    ("Give the tea another minute and a half.", [EGGS, TEA], [change(2, more_seconds=90)], None),
    ("Take thirty seconds off the eggs.", [TEA, EGGS], [change(2, more_seconds=-30)], None),
    ("Make it three minutes from now.", [TEA], [change(1, left_seconds=180)], None),
    ("Leave just a minute on the tea timer.", [TEA, EGGS], [change(1, left_seconds=60)], None),
    ("Double the time left on the eggs.", [EGGS], [change(1, left_seconds=480)], None),
    ("Cancel that timer.", [EGGS], [cancel(1)], None),
    ("Stop the eggs one and keep the tea going.", [TEA, EGGS], [cancel(2)], None),
    ("I don't need the tea timer anymore.", [TEA, EGGS], [cancel(1)], None),
    ("Clear both timers, leave the reminder alone.", [TEA, EGGS, CALL], [cancel(1), cancel(2)], None),
    ("Make it half past seven tonight.", [CALL], [move("19:30")], None),
    ("Push my call with Jo back an hour.", [CALL, TEA], [move("20:00")], None),
    ("Remind me to call Jo tomorrow at the same time instead.", [CALL], [move("19:00", "tomorrow")], None),
    ("No water reminder today, please.", [WATER], [("skip_reminder", dict(id=1, day="today"))], None),
    ("Move my daily water reminder to eleven in the morning.", [WATER], [move("11:00")], None),
    ("Keep the timer. Remind me to stretch every weekday at seven in the morning.", [EGGS],
     [("repeat_reminder", dict(text="stretch", time="07:00", every="weekly", weekday=d)) for d in WEEK], None),
]


@contextmanager
def service(binary, setup):
    with subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        try:
            catalog = json.loads(proc.stdout.readline())
            names = {f["name"] for f in catalog}

            def call(action, line=1):
                name, args = action
                if name not in names or not isinstance(args, dict):
                    return {"ok": False, "code": "bad_arguments"}
                print(json.dumps(dict(name=name, args=args, line=line)), file=proc.stdin, flush=True)
                return json.loads(proc.stdout.readline())

            for seed in setup:
                saved = call(seed, 0)
                if not saved["ok"]:
                    raise RuntimeError(saved)
            yield call, [dict(type="function", function=f) for f in catalog]
        finally:
            proc.stdin.close()
            if proc.wait(timeout=15):
                raise RuntimeError("Schedule service failed")


def snapshot(call):
    answer = call(LIST)
    if not answer["ok"] or not answer["result"]["complete"]:
        raise RuntimeError(answer)
    return answer["result"]["items"]


def state(rows, original):
    # Existing ids matter. Assignment of new ids to five weekdays can vary.
    def item(row):
        r = dict(row)
        if r["id"] > original:
            del r["id"]
        r["text"] = " ".join(r["text"].casefold().split())
        return json.dumps(r, sort_keys=True)
    return sorted(map(item, rows))


def reference(binary, setup, plan):
    with service(binary, setup) as (call, _):
        for action in plan:
            reply = call(action)
            if not reply["ok"]:
                raise RuntimeError((action, reply))
        return snapshot(call)


def deadline_reached(signum, frame):
    raise TimeoutError("model call exceeded 20 seconds")


def ask(messages, tools, usage):
    request = dict(model=MODEL, messages=messages, tools=tools, temperature=0.3,
                   reasoning_effort="none", max_tokens=512)
    body = json.dumps(request).encode()
    if len(body) > 29_000:
        raise ValueError("question too long")
    req = urllib.request.Request(URL, body, {
        "Content-Type": "application/json",
        "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    usage.append(None)
    # urlopen limits each socket operation. Bound the whole call too.
    previous = signal.signal(signal.SIGALRM, deadline_reached)
    signal.alarm(20)
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            answer = json.load(response)
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, previous)
    usage[-1] = answer.get("usage")
    choice = answer["choices"][0]
    if choice.get("finish_reason") == "length":
        raise RuntimeError("model reply cut short")
    message = choice["message"]
    if not message.get("tool_calls") and not (message.get("content") or "").strip():
        raise ValueError("empty model reply")
    return message


def play(binary, n, case, live, usage):
    prompt, setup, plan, read = case
    goal = reference(binary, setup, plan)
    events = []
    with service(binary, setup) as (call, tools):
        before = snapshot(call)
        messages = [
            dict(role="system", content="You are a lamp. It is Wednesday 14 October 2026, 08:01:00 UTC. "
                 "Use the schedule functions for timers and reminders. For a question about them, "
                 "call list_reminders first. Answer briefly in English. Current items: " + json.dumps(before)),
            dict(role="user", content=prompt + "\n/no_think")]
        answer = None
        error = None
        try:
            for turn in range(8):
                if live:
                    reply = ask(messages, tools, usage)
                else:
                    # Dry run the same executor with references in a fresh store.
                    reply = dict(role="assistant", content="offline", tool_calls=[] if turn else [
                        dict(id=str(i), type="function", function=dict(name=name, arguments=json.dumps(args)))
                        for i, (name, args) in enumerate(plan)])
                if not reply.get("tool_calls"):
                    answer = reply.get("content")
                    break
                messages.append(reply)
                for tool in reply["tool_calls"]:
                    f = tool["function"]
                    args = json.loads(f["arguments"]) if isinstance(f["arguments"], str) else f["arguments"]
                    result = call((f["name"], args))
                    events.append(dict(name=f["name"], args=args, result=result))
                    messages.append(dict(role="tool", tool_call_id=tool["id"], content=json.dumps(result)))
        except Exception as exc:
            error = type(exc).__name__
        after = snapshot(call)
    unchanged = state(before, len(setup)) == state(after, len(setup))
    if unchanged != bool(read) and not live:
        raise AssertionError((n, "reference did not match a read/change"))
    match = state(after, len(setup)) == state(goal, len(setup))
    passed = (match and not error and bool(answer) and bool(events)
              and all(e["result"]["ok"] and (not read or e["name"] == LIST[0]) for e in events))
    return dict(id=n, prompt=prompt, store_matches=match, pass_before_spoken_check=passed,
                check_answer=read, answer=answer, error=error, calls=events, after=after, expected=goal)


def totals(usage):
    result = dict(calls=len(usage), new=0, cached=0, unsplit=0, output=0, missing=0)
    for u in usage:
        if not u or not {"prompt_tokens", "completion_tokens"} <= u.keys():
            result["missing"] += 1
            continue
        hit = (u.get("prompt_tokens_details") or {}).get("cached_tokens", u.get("prompt_cache_hit_tokens"))
        if hit is None:
            result["unsplit"] += u["prompt_tokens"]
        else:
            result["cached"] += hit
            result["new"] += u["prompt_tokens"] - hit
        result["output"] += u["completion_tokens"]
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("binary")
    cli.add_argument("--run", action="store_true")
    opts = cli.parse_args()
    if opts.run and not os.getenv("LAMP_SENSOR_RELAY_KEY"):
        cli.error("relay key unavailable")
    usage, passed = [], 0
    try:
        for n, case in enumerate(CASES, 1):
            row = play(opts.binary, n, case, opts.run, usage)
            print(json.dumps(row), flush=True)
            if row["error"]:
                sys.exit(f"Stopped at request {n} ({row['error']}).")
            passed += row["pass_before_spoken_check"]
    finally:
        print(json.dumps(totals(usage)), file=sys.stderr)
    print(f"{passed}/20 before checking spoken answers. Bar 19/20.", file=sys.stderr)
    if not opts.run and passed != 20:
        sys.exit(1)
