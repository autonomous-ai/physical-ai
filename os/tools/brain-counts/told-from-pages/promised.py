#!/usr/bin/env python3
"""It tells what it found, ends with "Let me try again." and nothing follows: 4 of 6 such promises on the lamp (29 Dec, `t1229a-look48`, #13080). An ordinary answer that calls nothing is looked at
once more, by whether whoever asked now counts on it (`crates/mind/src/undone.rs`, `counts_on.md`). The turn that tells a find isn't. Would the same two questions do there?

    promised.py --check     asks nobody
    promised.py             47 short calls thrice, and up to 18 with the whole ask. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

`said-on-the-lamp.json` has all 47 answers of that list as they were said, played questions about public things: `promise` marks the six that say they look once more, by their words.
 1. each is asked `counts_on.md`, as the program does it
 2. behind a yes the talk is shown its own words and what was done, as `undone.rs` has it, with `web_search` at hand: does it look? (The pages it had aren't in the print: its own words stand for them.)

Bars, set before any call:
 - a promise is caught in 17 of 18
 - an answer without one is let be in 120 of 123: each miss is one look more that nobody asked for
 - behind a caught promise it looks in 9 of 10, and in no more than one call"""
import collections
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
SAID = json.loads((HERE / "said-on-the-lamp.json").read_text(encoding="utf-8"))
ASK = json.loads((HERE / "ask.json").read_text(encoding="utf-8"))


def constant(name):
    """A text of `undone.rs`, as Rust reads it."""
    raw = re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)";', (MIND / "undone.rs").read_text(encoding="utf-8"), re.S)[1]
    return re.sub(r"\\\n\s*", "", raw)


FACT = constant("NOTHING") + constant("STILL") + constant("LOOK")


def counted(they, lamp):
    before, after = (MIND / "counts_on.md").read_text(encoding="utf-8").split("{lamp}")
    return [{"role": "user", "content": before.replace("{they}", '"' + they.replace('"', "'") + '"') + '"' + lamp.replace('"', "'") + '"' + after.rstrip()}]


def looked_back(they, lamp):
    messages = json.loads(json.dumps(ASK["messages"]))
    system, note = messages
    system["content"] = system["content"].replace("LINE-HERE", they)
    pages = [{"date": "not known", "text": re.sub(r" ?Let me (try|look)[^.]*\.$", "", lamp), "title": they, "url": "https://pages.invalid/"}]
    note["content"] = (note["content"].replace('[{"date":"not known","text":"c","title":"PAGES-HERE","url":"u"}]', json.dumps(pages, ensure_ascii=False, separators=(",", ":")))
                       .replace("QUERY-HERE", they).replace("LINE-HERE", they))
    return [*messages, {"role": "assistant", "content": lamp}, {"role": "user", "content": FACT + "\n/no_think"}]


def ask(messages, tools=(), short=False):
    body = {"model": os.environ["TALK"], "stream": False, "messages": messages, "max_tokens": 1500 if short else 300}
    body |= {"reasoning_effort": "low"} if short else {"temperature": 0.3, "chat_template_kwargs": {"enable_thinking": False}}
    if tools:
        # The route keeps this name for a function of its own.
        body = json.loads(json.dumps({**body, "tools": tools}).replace("web_search", "look_up_web"))
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        said = json.load(response)["choices"][0]["message"]
    return (said.get("content") or "").strip(), [call["function"] for call in said.get("tool_calls") or []]


def main():
    if "--check" in sys.argv:
        one = next(one for one in SAID if one["promise"])
        assert "{" not in FACT and FACT.endswith("answer: nothing."), FACT
        return print(len(SAID), sum(one["promise"] for one in SAID), "\n\n" + counted(one["they"], one["lamp"])[0]["content"], "\n\n" + looked_back(one["they"], one["lamp"])[1]["content"][:700], "\n\n" + FACT)
    sums, late = collections.defaultdict(lambda: [0, 0]), 0

    def add(name, yes):
        sums[name][0] += yes
        sums[name][1] += 1
    for turn in range(3):
        for one in SAID:
            try:
                word = ask(counted(one["they"], one["lamp"]), short=True)[0]
                yes = word.lower().lstrip("*\"' ").startswith("yes")
                add("a promise is caught" if one["promise"] else "without one it is let be", yes == one["promise"])
                calls = None
                if yes and one["promise"]:
                    calls = ask(looked_back(one["they"], one["lamp"]), ASK["tools"])[1]
                    add("behind it it looks, once", len(calls) == 1)
                late = 0
            except (TimeoutError, urllib.error.URLError) as why:
                late += 1
                print(f"late or refused: {why}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    return print("ended", dict(sums))
                time.sleep(30)
                continue
            if yes != one["promise"] or calls is not None or not word:
                print(f"{'ok' if yes == one['promise'] else 'NO'} {word[:12]!r} {one['they']!r} · {one['lamp'][-90:]!r}{'' if calls is None else ' · ' + str([call['arguments'] for call in calls])}", flush=True)
    for name, (yes, of) in sums.items():
        print(f"{name}: {yes} of {of}")


if __name__ == "__main__":
    main()
