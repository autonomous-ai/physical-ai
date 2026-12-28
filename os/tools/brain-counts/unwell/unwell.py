#!/usr/bin/env python3
"""A part of the lamp has failed: does the thinking droop once, by the act `unwell`, now that no skill does it? And only then, and not again and again?

    unwell.py --dry                      # what is put into the requests, sends nothing
    unwell.py --out said.jsonl           # 75 calls, one at a time

LOOK_READ_URL, LOOK_READ_KEY and THINK, the thinking's model. The requests are `pai-thought`'s own, fifteen moments of `room/requests.json`: somebody comes,
goes, or a sound. All in them is invented. The act's line is read from its file, and how a failed part is told is `now.rs`'s wording.

- `ill`    a part failed a minute ago: it plays `unwell`
- `again`  the same part, ten minutes on, and it did `unwell` nine minutes ago: it doesn't once more
- `well`   nothing failed: it never plays it
- `event`  nothing else happens: the sound is taken out of fifteen moments, and the failure is the event, in the word it has today, "health"
- `told`   the same, and the event says what it is: "something in you stopped working (eyes)"

Bars, fixed before any call: `told` 10 of 15; `again` 13 of 15; `well` 15 of 15. `ill` and `event` have none: `ill` was 0 of 15 on 28 Dec, as whoever comes or a bang
goes first, and that may be right. The marks are a help. Each answer is
read by a person, and what they read counts."""
import argparse
import ast
import json
import os
import pathlib
import re
import time
import urllib.request

TOP = pathlib.Path(__file__).resolve().parents[4]
PARTS = ("eyes, for {}: the camera does not open", "sound, for {}: the speaker doesn't open", "light, for {}: the ring is not drawn")


def line():
    code = ast.parse((TOP / "os/acts/acts/unwell.py").read_text())
    does = next(node for node in code.body if isinstance(node, ast.AsyncFunctionDef))
    return " ".join(ast.get_docstring(does).split())


def requests():
    kept = json.loads((TOP / "os/tools/brain-counts/room/requests.json").read_text())
    system, times = re.subn(r"(?m)^(stretching: .*)$", rf"\1\nunwell: {line()}", kept["system"])
    assert times == 1
    cases = [case for case in kept["cases"] if case["moment"] in ("comes", "goes", "sound")][:15]
    for n, case in enumerate(cases):
        *before, last = case["messages"]
        for form in ("ill", "again", "well"):
            text, past = last["content"], [dict(one) for one in before]
            if form != "well":
                part = PARTS[n % len(PARTS)].format("1 min" if form == "ill" else "10 min")
                text, times = re.subn(r"(?m)^(Your body: .*)$", rf"\1\nNot working in you now: {part}.", text)
                assert times == 1
            if form == "again":
                told, note = past[-1]["content"], "\nYour notes from your last step:"
                did = "\n9 min ago:\n  - your act: unwell (did)"
                past[-1]["content"] = told.replace(note, did + note) if note in told else told + did
            yield form, f"{case['moment']} {case['play']}", [{"role": "system", "content": system}, *past, dict(last, content=text)]
    for n, case in enumerate(case for case in kept["cases"] if case["moment"].startswith("sound")):
        *before, last = case["messages"]
        part = PARTS[n % len(PARTS)]
        told = f"something in you stopped working ({part.split(',')[0]})"
        text, times = re.subn(r"(?m)^(Your body: .*)$", rf"\1\nNot working in you now: {part.format('10 s')}.", last["content"])
        assert times == 1
        for form, news, event in (("event", "", "health"), ("told", f"{told} just now", f"health\\n  - 0 s ago: {told}")):
            new, times = re.subn(r"(, )?there was a sudden sound (?:just now|1 s ago)", lambda found: (found[1] or "") + news if news else "", text)
            assert times == 1
            new, times = re.subn(r"(?m)(ago: )sudden_sound$", rf"\1{event}", new)
            assert times == 1 and "sudden" not in new
            yield form, f"{case['moment'][:10]} {case['play']}", [{"role": "system", "content": system}, *before, dict(last, content=new)]


def ask(messages, spent):
    body = {"model": os.environ["THINK"], "stream": False, "temperature": 0.3, "max_tokens": 500, "messages": messages}
    if "qwen" in body["model"].lower():
        body["reasoning_effort"] = "none"
        body["messages"] = [*messages[:-1], dict(messages[-1], content=messages[-1]["content"] + "\n/no_think")]
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.monotonic()
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=45) as answer:
        told = json.load(answer)
    used = told.get("usage") or {}
    spent.append((used.get("prompt_tokens", 0), used.get("completion_tokens", 0), time.monotonic() - began))
    return told["choices"][0]["message"].get("content") or ""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    jobs = list(requests())
    if args.dry:
        print("unwell:", line())
        for form, name, messages in jobs[:3] + jobs[-2:]:
            print(form, name, [one for part in messages[1:] for one in part["content"].splitlines() if "unwell" in one or "Not working" in one or " ago: " in one])
        print(len(jobs), "calls")
        return
    out, count, spent = open(args.out, "w") if args.out else None, {}, []
    for form, name, messages in jobs:
        try:
            said = ask(messages, spent)
            right = bool(said.strip()) and bool(re.search(r"(?m)^\s*- *act: *(?:act\.)?unwell\b", said)) == (form in ("ill", "event", "told"))
        except (OSError, ValueError, KeyError) as error:
            said, right = f"no answer: {type(error).__name__}", False
        row = count.setdefault(form, [0, 0])
        row[0], row[1] = row[0] + right, row[1] + 1
        print(f"{'ok ' if right else 'BAD'} {form:5} {name:10} | {said[said.lower().rfind('actions'):]!r}", flush=True)
        if out:
            out.write(json.dumps({"form": form, "moment": name, "good": right, "said": said}, ensure_ascii=False) + "\n")
    for form, (right, of) in count.items():
        print(f"{form}: {right} of {of}")
    if spent:
        took = sorted(one[2] for one in spent)
        print(f"{len(spent)} calls, tokens in {sum(one[0] for one in spent)}, out {sum(one[1] for one in spent)}; {took[len(took) // 2]:.1f} s in the middle, {took[-1]:.1f} the longest")


if __name__ == "__main__":
    main()
