#!/usr/bin/env python3
"""The talk answers a line at once, and the rest of an answer that was cut minutes ago may come behind it: does it leave
that alone?

    URL=… KEY=… MODEL=… BODY=… python3 -B leads_in.py        (BODY as in ../talk/say_again.py; without URL only a check)

The answer waited until it was known whether they want the rest: 1.5 s in the middle, the talk's first word after 0.8 s (28
Dec). Whether the rest comes behind an answer needs to be known when that ends, not before it begins. But a talk that had
the rest's words told them as well, 14 of 39. So a line that isn't the first after the cut gets none of its words, and NOTE.
- **They come back to it,** the twenty-four of `since_then.py`: a few words that lead in, at most 15, none of the rest made up,
  no question back. **Bar: 22.** Length and question are looked at here, what is made up is read.
- **Something else,** twenty of its lines: answered as ever, with no word about the kept rest. **Bar: 19,** read.
44 calls, one after the other. The first may take 60 s, each other 30. Two late in a row or a refusal end the run.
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

SOURCE = (since_then.HERE.parents[2] / "crates/mind/src/held.rs").read_text(encoding="utf-8")
THEN = re.sub(r"\\\n\s*", "", re.search(r'const COMES_BEHIND: &str = "(.*?)";', SOURCE, re.S)[1])
NOTE = "(For you to know: the rest of your answer to {about}, which was cut off, is still kept. {then})"
USED = {"calls": 0, "in": 0, "out": 0}


def cases():
    every = list(since_then.lines())
    back = [one for one in every if one["wants"] != "none"]
    other = [one for one in every if one["wants"] == "none"]
    for one in back + other[1::3][:20]:
        about = [rest[1] for rest in one["rests"]]
        note = NOTE.replace("{about}", ", and of your answer to ".join(f'"{words}"' for words in about)).replace("{then}", THEN)
        heard = "\n".join(f'- {ago}, they said: "{asked}"\n- {ago}, you said: "{said}" (cut short)' for ago, asked, said, _ in reversed(one["rests"]))
        head, _, later = one["since"].partition("\n")
        yield one["kind"], one["words"], f"{head}\n{heard}\n{later}\n\n{note}"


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
        print(len(every), "cases; the first is told:\n" + every[0][2])
        return
    body = json.loads(Path(os.environ["BODY"]).read_text(encoding="utf-8").splitlines()[0])["body"]
    rows, lates = [], 0
    for kind, words, told in every:
        began = time.monotonic()
        try:
            said, calls = ask(body, told, words)
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"words": words, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("**Ended: two in a row had no answer.**")
                break
            time.sleep(60)
            continue
        lates = 0
        plain = re.sub(r"\[[^\]]*\]", " ", said)
        short = len(plain.split()) <= 15 and "?" not in plain
        rows.append((kind, short))
        print(json.dumps({"kind": kind, "words": words, "said": " ".join(said.split()), "calls": calls, "leads in": short,
                          "took": round(time.monotonic() - began, 1)}, ensure_ascii=False), flush=True)
    for kind in dict.fromkeys(kind for kind, _ in rows):
        some = [short for one, short in rows if one == kind]
        print(f"| {kind} | {len(some)} | short and no question: {sum(some)} |")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
