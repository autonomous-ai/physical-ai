"""Time the two lookups for a question left open through a long day.

Use --run on the Qwen bench with CHAT_URL and CHAT_KEY. The default
prints the corpus sizes without contacting a model. This isolates the
lookup path, not the concurrent wording of a real lamp. The second round
starts no earlier than 1.3 s (the measured wording time in asked_before.rs).
"""
import argparse
import concurrent.futures
import json
import os
from pathlib import Path
import re
import time
import urllib.request

MIND = Path(__file__).resolve().parents[2] / "crates/mind/src"
TARGET = "Whose red bag is that beside the desk?"
WISH = "Ask about the red bag."
SAID = "What's in that red bag?"
THINGS = ("water glass", "notebook", "houseplant", "window", "door", "phone", "sketch", "watch",
          "teapot", "chair", "pen", "jacket", "book", "mug", "bicycle", "postcard", "clock", "charger")
LINES = ("Is that a new {}?", "Your {} looks different in this light.", "I like the colour of your {}.",
         "What's that beside your {}?", "I can see the reflection of your {}.", "Do you still use that {}?",
         "I've been wondering where you got that {}.", "Is your {} always there?", "I nearly missed the {}.",
         "What happened to your {}?")


def corpus(n, target):
    # 180 remarks over ten hours, close to the visit count of 26 in 89 minutes.
    lines = [line.format(thing) for line in LINES for thing in THINGS][:n]
    lines[target - 1] = TARGET
    def ago(i):
        seconds = (n - i + 1) * 200
        return f"{seconds // 60} min ago" if seconds < 3600 else f"{seconds // 3600} h ago"
    return chr(10).join(f'{i}. {ago(i)}: "{line}"' for i, line in enumerate(lines, 1)), ago(target)


def ask(prompt, words):
    route = os.environ["CHAT_URL"]
    if not route.startswith("https://") or "/qwen/" not in route.lower():
        raise SystemExit("Only the HTTPS Qwen chat completions route")
    question = (MIND / (prompt + ".md")).read_text().rstrip()
    body = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0,
            "max_tokens": 32, "messages": [{"role": "system", "content": question},
                                            {"role": "user", "content": words}]}
    request = urllib.request.Request(route, json.dumps(body).encode(), {
        "Authorization": "Bearer " + os.environ["CHAT_KEY"], "Content-Type": "application/json",
        "User-Agent": "curl/8"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return (json.load(response)["choices"][0]["message"]["content"] or "").strip().lower()


def first(answer):
    return next(iter(re.findall(r"\w+", answer)), "")


def find(lines, words):
    reply = ask("same_again", f'It has said:\n{lines}\nIt is about to say: "{words}"')
    thing, _, number = reply.rpartition(":")
    return thing.strip(), first(number)


def count(n, target, run):
    lines, ago = corpus(n, target)
    print("lines", n, "target", target, "bytes", len(lines.encode()), flush=True)
    if not run:
        return
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        start = time.monotonic()
        thing, number = find(lines, WISH)
        first_s = time.monotonic() - start
        print("wish", number, round(first_s, 3), flush=True)
        if number != str(target):
            return
        about = pool.submit(ask, "same_thing", f'The thing: {thing}\nThe lamp said: "{TARGET}"')
        hurt = pool.submit(ask, "may_be_hurt", f'Said:\n\nThe lamp is about to say: "{WISH}"')
        checks = (first(about.result()), first(hurt.result()))
        ready = time.monotonic() - start
        # No later speech. The actual code skips taken_up in this case.
        print("about / hurt", checks, round(ready, 3), flush=True)
        if checks != ("yes", "no"):
            return
        start2 = time.monotonic()
        same = pool.submit(find, lines, SAID)
        changed = pool.submit(ask, "has_changed", f'The lamp said, {ago}: "{TARGET}"\nIt is about to say: "{SAID}"')
        second, change = same.result()[1], first(changed.result())
        elapsed = max(ready, 1.3) + time.monotonic() - start2
        print("words / change", second, change, "estimated seconds", round(elapsed, 3),
              "right and within 2.7 s", second == str(target) and change == "no" and elapsed < 2.7)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    for size, line in ((12, 1), (180, 1), (180, 90), (180, 180)):
        count(size, line, args.run)
