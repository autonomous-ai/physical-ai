#!/usr/bin/env python3
"""A skill has come by itself, and somebody answers it: does the talk do what they say? Stand up, comfort break, rest your eyes.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B yours.py      15 lines twice: 30 calls, and up to two more behind each
    python3 -B yours.py --check                                                            one question, no model

`asks.json` holds the talk's own questions, all invented: not today, stop, on again, what do you do there, is it off. An answer that called nothing is
looked back at as the program does it (`undone.rs`): is it counted on, and what is done then. Bar: nine of ten for each skill.
The first call may take 60 s and each later one 20; two failures end it."""
import collections
import json
import os
import pathlib
import re
import sys
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
WANTS = {"not_today": "off_until_tomorrow", "stop": "off", "on_again": "on"}
SPENT, FAILED = collections.Counter(), []


def look():
    code = (MIND / "undone.rs").read_text(encoding="utf-8")
    parts = (re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', code, re.S)[1] for name in ("NOTHING", "STILL", "LOOK"))
    return "".join(re.sub(r"\\\n\s*", "", part) for part in parts)


def ask(messages, tools=(), effort="none"):
    """What it said and the functions it called; None where nothing came."""
    messages, body = json.loads(json.dumps(messages)), {"model": os.environ["TALK"], "stream": False, "reasoning_effort": effort}
    if tools:
        next(m for m in reversed(messages) if m["role"] == "user")["content"] += "\n/no_think"
        body |= {"temperature": 0.3, "tools": json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))}
    heads = {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "brain-counts/1.0"}
    url = os.environ["LAMP_SENSOR_RELAY_BASE"].removesuffix("/chat/completions").rstrip("/") + "/chat/completions"
    request = urllib.request.Request(url, json.dumps(body | {"messages": messages}).encode(), heads)
    try:
        with urllib.request.urlopen(request, timeout=20 if SPENT["calls"] else 60) as answer:
            told = json.load(answer)
    except OSError as error:
        FAILED.append(type(error).__name__)
        print("call failed:", error, flush=True)
        if len(FAILED) == 2:
            sys.exit("ended: two calls failed")
        return None
    SPENT.update(calls=1, told=told["usage"]["prompt_tokens"], out=told["usage"]["completion_tokens"])
    said = told["choices"][0]["message"]
    return (said.get("content") or "").strip(), [(c["function"]["name"], json.loads(c["function"]["arguments"] or "{}")) for c in said.get("tool_calls") or []]


def main():
    kept = json.loads((HERE / "asks.json").read_text(encoding="utf-8"))
    asks = [{**one, "tools": kept["once"][one["tools"]],
             "messages": [{"role": "system", "content": "\n".join(kept["once"][one["system"]])}, *one["messages"]]} for one in kept["asks"]]
    if "--check" in sys.argv:
        print(asks[0]["messages"][0]["content"][-1500:], "\n", asks[0]["messages"][1:], "\n", look()[:300], "\n", len(asks), "lines")
        return
    before, after = (MIND / "counts_on.md").read_text(encoding="utf-8").split("{lamp}")
    sums = collections.defaultdict(collections.Counter)
    for one in asks * 2:
        answer = ask(one["messages"], one["tools"])
        if answer is None:
            continue
        said, calls = answer
        looked, plain = "", re.sub(r"\[[^\]]*\] *", "", said)
        if not calls and plain:
            word = ask([{"role": "user", "content": before.replace("{they}", f'"{one["words"]}"') + f'"{plain}"' + after.rstrip()}], effort="low")
            looked = f" · counted on: {word and word[0]}"
            if word and word[0].lower().startswith("yes"):
                own = [{"role": "assistant", "content": plain}, {"role": "user", "content": look()}]
                again = ask([*one["messages"], *own], one["tools"])
                calls = again[1] if again else []
                looked += f", and then {calls}"
        turned = [args for name, args in calls if name == "turn_skills"]
        if one["wants"] in WANTS:
            good = turned == [{"skills": [one["skill"]], "to": WANTS[one["wants"]]}]
        else:
            good = not any(args.get("to") for args in turned) and (one["wants"] != "is_it_on" or bool(turned))
        sums[one["skill"]].update({"yours": good, "of": 1})
        print(f"{'ok ' if good else 'BAD'} {one['skill']} · {one['wants']} · {one['words']!r} · {calls} · {said!r}{looked}", flush=True)
    for skill, found in sums.items():
        print(f"{skill}: {found['yours']} of {found['of']}")
    print(f"{SPENT['calls']} calls, tokens in {SPENT['told']}, out {SPENT['out']}; {len(FAILED)} failed")


if __name__ == "__main__":
    main()
