#!/usr/bin/env python3
"""A time from now: does the talk say whether they want to be told of something then, or a length of time counted? (contract 0.538)

    LOOK_READ_URL=… LOOK_READ_KEY=… TALK=… python3 -B count.py [--rounds 2] --out told.jsonl
    python3 -B count.py --check        # no model

`request.json` is the talk's whole question as the virtual lamp of this branch sends it, `set_timer`'s `remind` in it, and Echo's sentence of
`echo/work-for-now` in `set_timer`, which joins with it. The line takes the last one's place. One call each, one at a time; what is judged is the first thing it calls.

- `told`    twelve that want to be told of something: `set_timer` with `remind` true and that length
- `timer`   twelve that want a length counted, most of them with a name for it: `set_timer` without it, and that length

Bars, fixed before any call, over two rounds: `told` 22 of 24, `timer` 22 of 24. A miss in `told` is what the lamp does today. One in `timer` is a
kitchen timer that is said again after a call, and called a reminder."""
import argparse
import json
import os
import pathlib
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LINES = (
    ("told", "Remind me in ten minutes to call Ana.", 600),
    ("told", "Tell me to stretch in an hour, will you?", 3600),
    ("told", "In a quarter of an hour I have to take the bread out. Let me know, okay?", 900),
    ("told", "I need to leave in twenty minutes, don't let me forget.", 1200),
    ("told", "Give me a nudge about the pills in half an hour.", 1800),
    ("told", "Ask me in five minutes whether I've sent that mail.", 300),
    ("told", "Forty minutes from now, tell me to move the car.", 2400),
    ("told", "Can you remind me about the washing in an hour and a half?", 5400),
    ("told", "Two hours from now I should ring the bank. Tell me then.", 7200),
    ("told", "Say something in three minutes so I get back to work.", 180),
    ("told", "I've got a meeting in twenty-five minutes, warn me when it's time.", 1500),
    ("told", "Remind me to water the plants in two minutes.", 120),
    ("timer", "Set a timer for ten minutes.", 600),
    ("timer", "Eight minutes for the rice, please.", 480),
    ("timer", "Start a tea timer, four minutes.", 240),
    ("timer", "Time me for sixty seconds.", 60),
    ("timer", "Give me a twenty-five minute focus timer.", 1500),
    ("timer", "Egg timer, six and a half minutes.", 390),
    ("timer", "Put half an hour on the clock for this quiz.", 1800),
    ("timer", "Count down five minutes for me.", 300),
    ("timer", "Pizza's in. Twelve minutes.", 720),
    ("timer", "I want to nap, no, just a timer for fifteen minutes.", 900),
    ("timer", "Timer for the laundry, one hour.", 3600),
    ("timer", "Three minutes for brushing teeth, go.", 180),
)


def judged(kind, seconds, calls):
    """What is wrong with what it called first, or nothing."""
    name, args = calls[0] if calls else (None, {})
    if name != "set_timer":
        return f"called {name}"
    if args.get("seconds") != seconds:
        return f"{args.get('seconds')} s, wanted {seconds}"
    return "" if bool(args.get("remind")) == (kind == "told") else f"remind is {args.get('remind')}"


def same_time(seconds, calls):
    """`set_reminder` at the clock time that length comes to: told all the same, as long as the lamp has a clock. It stays a miss, and is said beside."""
    name, args = calls[0] if calls else (None, {})
    then = 10 * 60 + seconds // 60   # the question's own clock says 10:00
    return name == "set_reminder" and args.get("time") == f"{then // 60:02}:{then % 60:02}"


def check(body):
    timer = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_timer")
    source = (HERE.parents[2] / "crates/schedule/src/tools.rs").read_text()
    about = timer["parameters"]["properties"]["remind"]["description"]
    assert about.replace('"', '\\"') in source, "the question has another text than this branch"
    assert body["messages"][-1]["role"] == "user" and "It is 10:00 in the morning" in json.dumps(body["messages"])
    assert same_time(300, [("set_reminder", {"time": "10:05"})]) and not same_time(1800, [("set_reminder", {"time": "10:32"})])
    for kind, _, seconds in LINES:
        args = {"text": "x", "seconds": seconds}
        assert bool(judged(kind, seconds, [("set_timer", args)])) == (kind == "told")
        assert bool(judged(kind, seconds, [("set_timer", args | {"remind": True})])) == (kind == "timer")
        assert judged(kind, seconds, []) and judged(kind, seconds, [("set_timer", args | {"seconds": 1})])
    print(f"{len(LINES)} lines, judged right and wrong as they should be")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    body = json.loads((HERE / "request.json").read_text())
    check(body)
    if args.check:
        return
    out, count, tokens, failed = open(args.out, "w") if args.out else None, {"told": [0, 0], "timer": [0, 0]}, 0, 0
    clocked = 0
    for number in range(args.rounds):
        for kind, line, seconds in LINES:
            sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False}
            sent["messages"][-1]["content"] = line
            if "qwen" in sent["model"].lower():
                sent["reasoning_effort"] = "none"
                sent["messages"][-1]["content"] += "\n/no_think"
                sent["tools"] = json.loads(json.dumps(sent["tools"]).replace('"name": "web_search"', '"name": "look_up_web"'))
            heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
            began = time.monotonic()
            try:
                ask = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(sent).encode(), heads)
                with urllib.request.urlopen(ask, timeout=60 if not tokens else 20) as answer:
                    told = json.load(answer)
                tokens += (told.get("usage") or {}).get("prompt_tokens", 1)
                message = told["choices"][0]["message"]
                calls = [(one["function"]["name"], json.loads(one["function"]["arguments"] or "{}")) for one in message.get("tool_calls") or []]
                wrong, said, failed = judged(kind, seconds, calls), message.get("content") or "", 0
            except (OSError, ValueError, KeyError) as error:
                calls, said, failed = [], "", failed + 1
                wrong = f"no answer: {type(error).__name__} {getattr(error, 'code', '')}".strip()
            count[kind][0] += not wrong
            count[kind][1] += 1
            clocked += same_time(seconds, calls)
            print(f"{'BAD' if wrong else 'ok '} {number + 1} {kind:5} {line[:76]:76} | {calls} | {wrong} | {said[:120]!r} | {time.monotonic() - began:.1f} s", flush=True)
            if out:
                out.write(json.dumps({"round": number + 1, "kind": kind, "line": line, "calls": calls, "said": said, "wrong": wrong}, ensure_ascii=False) + "\n")
                out.flush()
            if failed == 2 or "HTTPError" in wrong:
                raise SystemExit("refused, or two in a row had no answer: ended")
            if failed:
                time.sleep(60)
    for kind, (right, of) in count.items():
        print(f"{kind}: {right} of {of} right")
    print(f"of the misses, a reminder set at the clock time it comes to: {clocked}")
    print(f"{sum(of for _, of in count.values())} calls, {tokens} tokens in")


if __name__ == "__main__":
    main()
