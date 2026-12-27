"""Compare the two ways of judging what a listener heard, #13006 c8114539246.

Offline by default. On the assigned bench only, run with --run, TALK,
LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY and the usual EXTRA settings.
The six examples are those of d10b9f9394. Both sides see the same exchange,
request, full answer, heard words and indication of a cut. Change order
after each example. Count only pairs in which both sides returned a word.
"""
import argparse
from collections import Counter
import json
import os
import re
import signal
import time
import urllib.request

BASE = "A small lamp on a desk was asked to tell a person something when it is due. You are given what is due, what else is due with it, if anything, and the lamp's words that they heard: maybe cut short, and maybe about other things too. Would someone who heard only those words know that this one is due? Words that tell only of another one, however like it, don't tell this one. The end of the sentence may be missing; what counts is whether the thing itself came across. Answer with one word: yes or no."
JOB = (
    "A small lamp on a desk gave a person's request to an agent, and the agent has answered. "
    "You are given what they asked for, the agent's whole answer, and the lamp's words that they heard: "
    "often only the short of it, maybe cut short, maybe in another language. "
    "Does somebody who heard only those words know what they had asked for? "
    "They needn't have heard the rest of the answer. Words that only say that it is done, "
    "or that the lamp looked, don't tell it. Answer with one word: yes or no."
)

# Job, answer the person heard, prefix missing the answer, additional material in the report.
CASES = [
    ("When is the last train to Hanoi?", "The last train leaves at nine.",
     "The last train leaves", "It goes from platform three. Earlier trains leave at six and seven."),
    ("Did the backup finish?", "The backup finished successfully.",
     "The backup", "The archive is 20 MB. Two logs were rotated and the older backups remain in place."),
    ("What is the cheapest fare including tax?", "The cheapest fare is forty dollars with tax.",
     "The cheapest fare is", "It is on the morning service. The afternoon service is fifty dollars."),
    ("How many PDF files are in Downloads?", "Downloads has twelve PDFs.",
     "Downloads has", "There are three pictures too. Two other documents were not PDFs."),
    ("Did the cafe move? Where is it now?", "Yes, it moved to Pine Street.",
     "Yes, it moved", "It used to be on Elm Street. It opens from seven until five."),
    ("When does the library open on Sunday?", "It opens at noon on Sunday.",
     "It opens", "The other days it opens at nine. The reading room is upstairs."),
]
TAIL = (" I checked the details again using the original records and the latest update. "
        "The full report includes the sources, the comparison and a short explanation of "
        "which entries were included and which other entries did not apply to your question. "
        "I can also show the full list separately.")


def pairs():
    for n, (request, answer, prefix, extra) in enumerate(CASES, 1):
        report = f"{answer} {extra}{TAIL}"
        assert len(report) > 300 and answer.startswith(prefix)
        for label, heard, want in [
            ("cut-after", answer, "yes"), ("inline", "Okay. " + answer, "yes"),
            ("cut-before", prefix, "no"), ("unrelated", "Okay, I turned the light down.", "no"),
        ]:
            cut = " (cut short)" if label.startswith("cut-") else ""
            base = (f'What is due: the result of the work they asked for, "{request}". It is done. '
                    f'The answer to convey is "{report}"\nHeard of the lamp\'s words: "{heard}"{cut}')
            job = (f'What they asked for: "{request}"\nThe agent\'s whole answer: "{report}"\n'
                   f'All that they heard from the lamp: "{heard}"{cut}\n'
                   f'They wanted this: "{request}"\nDid what they heard give them that?')
            both = [("base", BASE, base), ("job", JOB, job)]
            yield n, label, want, (both if n % 2 else both[::-1])


def messages(system, prompt):
    return [{"role": "system", "content": system},
            {"role": "user", "content": "What day is it today?"},
            {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."},
            {"role": "user", "content": prompt}]


def expired(*_):
    raise TimeoutError("deadline")


def ask(turns, seconds, used):
    body = json.loads(os.getenv("EXTRA") or "{}")
    body.update(model=os.environ["TALK"], temperature=0.3, stream=True,
                stream_options={"include_usage": True}, max_tokens=4100, messages=turns)
    data = json.dumps(body).encode()
    if len(data) + body["max_tokens"] > 30000:
        raise ValueError("too long")
    headers = {"Content-Type": "application/json",
               "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], data, headers)
    used["calls"] += 1
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        text, usage = "", {}
        with urllib.request.urlopen(request, timeout=seconds) as reply:
            for line in reply:
                if not line.startswith(b"data:"):
                    continue
                row = line[5:].strip()
                if row == b"[DONE]":
                    break
                item = json.loads(row)
                if "error" in item:
                    raise ValueError("model error")
                usage = item.get("usage") or usage
                for choice in item.get("choices", []):
                    delta = choice.get("delta", {})
                    if delta.get("refusal"):
                        raise ValueError("refused")
                    text += delta.get("content") or ""
        used["in"] += usage.get("prompt_tokens", 0)
        used["out"] += usage.get("completion_tokens", 0)
        used["missing_usage"] += not usage
        word = re.search(r"[^\W\d_]+", text)
        if not word or word[0].lower() not in ("yes", "no"):
            raise ValueError("no verdict")
        return word[0].lower()
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


def count(send, pause=time.sleep):
    used, right, total = Counter(), Counter(), Counter()
    try:
        for n, label, want, both in pairs():
            pair = {}
            for tag, system, text in both:
                try:
                    pair[tag] = send(messages(system, text), 20 if used["calls"] else 60, used)
                except TimeoutError:
                    print(n, label, tag, "timeout", flush=True)
                    used["timeouts"] += 1
                    pause(60)
                    send([{"role": "user", "content": "Answer yes."}], 20, used)
                    break
            if len(pair) == 2:
                total[label] += 1
                for tag, got in pair.items():
                    right[tag, label] += got == want
                print(n, label, want, pair["base"], pair["job"], flush=True)
    finally:
        for label in ("cut-after", "inline", "cut-before", "unrelated"):
            print(label, "base", right["base", label], "job", right["job", label], "of", total[label])
        print("used", dict(used))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--run", action="store_true")
    if cli.parse_args().run:
        signal.signal(signal.SIGALRM, expired)
        try:
            count(ask)
        except (OSError, ValueError, KeyError) as exc:
            raise SystemExit("Stopped: " + type(exc).__name__) from None
    else:
        for n, label, want, both in pairs():
            for tag, system, text in both:
                print(json.dumps(dict(case=n, group=label, want=want, version=tag,
                                      messages=messages(system, text))))
