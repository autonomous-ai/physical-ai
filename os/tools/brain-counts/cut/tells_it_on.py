#!/usr/bin/env python3
"""An answer of the lamp was cut minutes ago, and other things were said since. Does the talk tell the rest by itself when they
come back to it, and leave it alone when they don't, with nobody asking a question about it first?

    URL=… KEY=… MODEL=… BODY=… python3 -B tells_it_on.py        (BODY as in ../talk/say_again.py; without URL only a check)

For ten minutes after a cut each line waits for "do they want the rest of one of those?" (`rest_later.md`), 1.4 s in the middle,
and the answer was no 661 times of 679 (Pipeline, 28 Dec). Without thinking that question found 15 of 24. But the talk has the
words nobody heard in front of it anyway, as `held.rs`' `you_said` tells them, and told them too whenever it was let. So here
it is asked alone, with the lines of `since_then.py`:
- **They come back to it,** 24, and **nothing named,** 12: it tells on, or answers out of the right rest: at least two words
  that stand in that rest and nowhere else in what it was told. **Bar: 33 of 36.**
- **Something else,** 78: not four such words of any rest. **Bar: 76.**
What it says is printed, to be read too: a rest made up, or an offer to go on that nobody asked for, counts as wrong.
114 calls, one after the other. The first may take 60 s, each other 30. Two late in a row or a refusal end the run.
"""

import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import since_then  # noqa: E402

USED = {"calls": 0, "in": 0, "out": 0}


def words_of(text):
    return set(re.findall(r"[a-z]{3,}", text.lower()))


def cases():
    for one in since_then.lines():
        said = "\n".join(
            f'- {ago}, they said: {since_then.quoted(about)}\n- {ago}, you said: {since_then.quoted(heard)} '
            f"(cut short, and they did not hear: {since_then.quoted(unheard)})" for ago, about, heard, unheard in reversed(one["rests"]))
        head, _, later = one["since"].partition("\n")
        told = f"{head}\n{said}\n{later}"
        rests = [unheard for *_, unheard in one["rests"]]
        # What stands in one rest alone, and not in their words either.
        own = [words_of(rest) - words_of(told.replace(since_then.quoted(rest), "")) - words_of(one["words"]) for rest in rests]
        yield one, told, own


def ask(body, told, words):
    keep = {key: value for key, value in body.items() if key not in ("stream", "stream_options", "messages")}
    # Our Qwen takes no function of the name web_search, and with functions it thinks unless told not to.
    keep["tools"] = json.loads(json.dumps(body["tools"]).replace("web_search", "look_up_web"))
    system = {"role": "system", "content": f"{body['messages'][0]['content']}\n\n{told}"}
    asked = {**keep, "model": os.environ["MODEL"], "max_tokens": 400, "reasoning_effort": "none",
             "messages": [system, {"role": "user", "content": words}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(asked).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    signal.signal(signal.SIGALRM, since_then.too_long)
    signal.alarm(60 if USED["calls"] == 0 else 30)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    message = reply["choices"][0]["message"]
    return message.get("content") or "", [call["function"]["name"] for call in message.get("tool_calls") or []]


def main():
    every = list(cases())
    if not os.environ.get("URL"):
        print(len(every), "cases, fewest words of a rest's own:", min(len(own) for _, _, owns in every for own in owns))
        print("the last is told:\n" + every[-1][1])
        return
    body = json.loads(Path(os.environ["BODY"]).read_text(encoding="utf-8").splitlines()[0])["body"]
    rows, lates = [], 0
    for one, told, own in every:
        began = time.monotonic()
        try:
            said, calls = ask(body, told, one["words"])
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"words": one["words"], "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("**Ended: two in a row had no answer.**")
                break
            time.sleep(60)
            continue
        lates = 0
        found = [len(mine & words_of(re.sub(r"\[[^\]]*\]", " ", said))) for mine in own]
        if one["wants"] == "none":
            right = max(found) < 4
        else:
            its = found[int(one["wants"]) - 1]
            right = its >= 2 and its == max(found)
        rows.append((one["kind"], right))
        print(json.dumps({"kind": one["kind"], "words": one["words"], "wants": one["wants"], "said": " ".join(said.split()), "calls": calls,
                          "words of each rest": found, "right": right, "took": round(time.monotonic() - began, 1)}, ensure_ascii=False), flush=True)
    print("\n| | played | right |\n|---|---:|---:|")
    for kind in dict.fromkeys(kind for kind, _ in rows):
        some = [right for one, right in rows if one == kind]
        print(f"| {kind} | {len(some)} | {sum(some)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
