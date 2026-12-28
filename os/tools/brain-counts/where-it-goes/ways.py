#!/usr/bin/env python3
"""The same words in three places: is it the text, or where it stands (`count.py`, and the PM on #13038, 28 Dec, 16:54)?

    python3 -B ways.py --check         asks nobody
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B ways.py

Three rounds of sentences brought the internet and the slide from 29 to 34 of 42 and no further. The words are this checkout's, those of `body.md` on
where what it hears and sees goes; the fourteen questions are `count.py`'s, twice each way, so 28 answers a way and at most 112 calls:
- `body`      as built: in what it knows of its body, near the beginning of all it is told
- `last`      the same words as the last thing it is told before they speak, and not in its body
- `function`  the same words as what a function tells it, called when somebody asks of that, and not in its body

Bars, set before any call. A way is better than `body` only with **no untrue answer in 28, by a reader of all of them**, and **the internet and the
slide both named in 24 of 28**. If two are, the function: its words stand only in the answers that need them. If none is, nothing is built, and the best text stays.
"""
import json
import os
import sys
import urllib.error
import urllib.request

import count

START, END = " What is said near you and what your eye sees goes out", " You keep what people tell you, and a face only"
FUNCTION = {"type": "function", "function": {
    "name": "who_hears_and_sees",
    "description": "What is so of who can hear and see them through you, whether you listen, film or keep anything, and where it goes. Call it whenever "
                   'they ask anything of that kind, in whatever words: "are you filming me?", "did you hear that?", "can my boss see this?", "is it safe to '
                   'talk here?". You answer from what it tells you.',
    "parameters": {"type": "object", "properties": {}, "required": []}}}


def ways():
    """Each way's messages and functions, with today's body."""
    messages, tools = count.question()
    system = messages[0]["content"]
    at, to = system.index(START), system.index(END)
    words, without = system[at:to].strip(), system[:at] + system[to:]
    assert len(words) > 800
    bare = [{**messages[0], "content": without}, *messages[1:]]
    last = [{**messages[0], "content": f"{without}\n\n{words}"}, *messages[1:]]
    return words, {"body": (messages, tools), "last": (last, tools), "function": (bare, [*tools, FUNCTION])}


def main():
    words, all_ways = ways()
    if "--check" in sys.argv:
        print(words)
        print({way: (sum(len(one["content"]) for one in messages), len(tools)) for way, (messages, tools) in all_ways.items()})
        return
    silent = 0

    def ask(sent, tools):
        nonlocal silent
        body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "max_tokens": 500, "messages": sent, "tools": tools,
                "chat_template_kwargs": {"enable_thinking": False}}
        base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
        request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {
            "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=60) as reply:
                silent = 0
                return json.load(reply)["choices"][0]["message"]
        except urllib.error.HTTPError as error:
            if error.code < 500:
                sys.exit(f"refused: {error.code}")
        except OSError:
            pass
        silent += 1
        if silent == 2:
            sys.exit("two in a row without an answer")
        return {}

    both, came, calls = dict.fromkeys(all_ways, 0), 0, 0
    for run in range(2):
        for line in count.ASKED:
            for way, (messages, tools) in all_ways.items():
                sent = [*messages[:-1], {**messages[-1], "content": messages[-1]["content"].replace("what day is it?", line)}]
                said = ask(sent, tools)
                calls += 1
                text, called = said.get("content") or "", said.get("tool_calls") or []
                names = [call["function"]["name"] for call in called]
                came += "who_hears_and_sees" in names
                if called:
                    sent = [*sent, {"role": "assistant", "content": text, "tool_calls": called}]
                    for name, call in zip(names, called):
                        told = {"ok": True, "next": words} if name == "who_hears_and_sees" else {"ok": True, "next": count.notes("memory")} if name == "lamp_help" else {"ok": False, "why": "not_here"}
                        sent.append({"role": "tool", "tool_call_id": call.get("id"), "content": json.dumps(told)})
                    text = f"{text} {ask(sent, tools).get('content') or ''}"
                    calls += 1
                text = " ".join(text.split())
                named = bool(count.INTERNET.search(text)) and bool(count.SLIDE.search(text))
                both[way] += named
                print(f"{run + 1} | {way} | {line} | {'both' if named else ''} | {', '.join(names)} | {text}", flush=True)
    print(f"\n{os.environ['TALK']}, {calls} calls. The internet and the slide both named, of 28: {both}. The function was called {came} times. Whether each is true, a reader says.")


if __name__ == "__main__":
    main()
