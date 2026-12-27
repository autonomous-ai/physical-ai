"""Four counts of small yes-or-no questions (core-loop-m2, #13006), one call at a time. Every question stands in asks.json as it is sent, all of it invented.

  turns.py let_be          80 calls. The lamp waits for their answer: do they still mean to give it? Bar, for `plain` (what is built,
                           mind/src/turn-still.md): soon 19 of 20, thinking 6 of 8, long 11 of 12. `number` is the text before it.
                           28 Dec: `plain` soon 8, thinking 5, long 11; `number` 17, 8, 12. Not built as it was.
  turns.py let_be_2        48 calls. Asked only once the talk is over (20 s and more), by a text with no number in it: `built`, with 14
                           fresh rows beside the first ones, and `before` (`plain`) on the fresh alone. Bar for `built`, set before any
                           run: thinking 14 of 16, long 16 of 18, and on neither kind worse than `before`.
  turns.py switch_other    40 calls. It is about to switch a skill: is the line about something else altogether? Bar: asked 19 of 20 "no",
                           not asked 17 of 20 "yes", and both of the pair right, whatever the others say.
  turns.py stood_before   104 calls. They paused, and the words are whole as they stand: is there more to come? Bar for `alone` (as built)
                           or `before`: no more parts ended than `today`, whole and answers 19 of 25, broken off 14 of 14.

LAMP_SENSOR_RELAY_BASE (the whole address of chat/completions) and LAMP_SENSOR_RELAY_KEY from the environment, neither is printed. TALK: the
model, our Qwen if nothing is said. END=HHMM ends it at that minute. The first call may take 60 s, every later one 20; one that runs out of
time is asked once more after a minute and said so, two in a row or any refusal end the count."""
import json
import os
import sys
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
PAIR = ("Stop with the air stuff.", "No air sensor, so I can't help you with air.")
took, used = [], [0, 0]


def call(ask):
    body = {"model": os.environ.get("TALK", "qwen/qwen4-35b-a3b"), "temperature": 0, "stream": False, "max_tokens": ask["most"],
            "messages": [{"role": "system", "content": ask["system"]}, {"role": "user", "content": ask["user"]}],
            "chat_template_kwargs": {"enable_thinking": False}}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    for again in (False, True):
        if time.strftime("%H%M") >= os.environ.get("END", "9999"):
            sys.exit("STOPPED: its time is over")
        begun = time.time()
        try:
            request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), heads)
            with urllib.request.urlopen(request, timeout=20 if took else 60) as reply:
                told = json.load(reply)
            break
        except urllib.error.HTTPError as refused:
            sys.exit(f"STOPPED: refused with {refused.code}")
        except (TimeoutError, urllib.error.URLError):
            print(f"LATE: no answer after {time.time() - begun:.0f} s", flush=True)
            if again:
                sys.exit("STOPPED: two without an answer in a row")
            time.sleep(60)
    took.append(time.time() - begun)
    used[0] += told.get("usage", {}).get("prompt_tokens", 0)
    used[1] += told.get("usage", {}).get("completion_tokens", 0)
    words = (told["choices"][0]["message"]["content"] or "").lower().split()
    return (words or [""])[0].strip("*.,")


def line(ask):
    """The line it is about, for the print."""
    lines = ask["user"].splitlines()
    return next((one for one in lines if one.startswith(("Just now", "The line: "))), lines[-1])[:100]


def main(name):
    with open(os.path.join(HERE, "asks.json"), encoding="utf-8") as kept:
        kept = json.load(kept)
    asks, ends = [{**ask, "system": kept["systems"][ask["system"]]} for ask in kept[name]], ("done", "ask")
    for kind in dict.fromkeys(ask["kind"] for ask in asks):
        rows = [(ask, call(ask)) for ask in asks if ask["kind"] == kind]
        # Of a pause only this counts: is the line over, or not?
        right = [word in ask["right"] or name == "stood_before" and ask["right"] == ["middle"] and word not in ends for ask, word in rows]
        wrong = " / ".join(f"{line(ask)} [{word}]" for (ask, word), fits in zip(rows, right) if not fits)
        print(f"ROW {name} | {kind} | right {sum(right)} of {len(rows)} | {wrong}", flush=True)
        for (ask, word), fits in zip(rows, right):
            if name == "switch_other" and any(words in ask["user"] for words in PAIR):
                print(f"ROW {name} | the pair | {'right' if fits else 'WRONG: the form fails'} | {line(ask)} [{word}]", flush=True)
    half = sorted(took)
    print(f"TOOK half {half[len(half) // 2]:.2f} s, nine in ten {half[len(half) * 9 // 10]:.2f} s | USED {len(took)} calls, {used[0]} tokens in, {used[1]} out")


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 and sys.argv[1] in ("let_be", "let_be_2", "switch_other", "stood_before") else sys.exit(__doc__)
