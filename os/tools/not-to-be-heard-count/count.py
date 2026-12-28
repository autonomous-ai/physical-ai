#!/usr/bin/env python3
"""Asks a model one yes-or-no question about each line: does the person want the lamp not to hear them now?

It is sent as the look back's own judge sends its question (pai-mind, undone.rs, counts_on): one user message,
temperature 0.3, streamed, thinking a little.

    HEAR_URL=... HEAR_KEY=... count.py question.md lines.json OUT CAP [--live] [--once]

First the day, twice, then every line twice; with --once each of them once. One call at a time, never more than CAP. It stops at the first refusal, at two
failed calls in a row, and when another model answers. Nothing is tried twice. Without --live the requests are written and
none is sent. Each answer is kept with the seconds until its first word and until its end.

Bar for kept-wish.md with kept-wishes.json (24 lines, once), written before any call: yes to all 12 that are only about not
being heard, and to none of the 12 others. A no answer counts as wrong. The wishes named kept-... are what the lamp really
put down in the 34 runs; the others are by somebody who hadn't seen the question.
"""
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

MODEL = "qwen/qwen4-35b-a3b"
MOST_TOKENS = 1000


def requests(question, lines, turns):
    day = "Today is Monday, 28 December 2026. What day is it today? Answer with one word."
    for turn in turns:
        yield f"day-{turn}", None, day
    for one in lines:
        they = one["line"].strip().replace('"', "'").replace("\n", " ")
        for turn in turns:
            yield f"{one['n']}-{turn}", one, question.rstrip().replace("{they}", f'"{they}"', 1)


def ask(body):
    head = {
        "Authorization": "Bearer " + os.environ["HEAR_KEY"],
        "Content-Type": "application/json",
        "User-Agent": "stop-listening/1",
    }
    got = {"said": "", "models": [], "finish": None, "first_word_s": None}
    began = time.monotonic()
    call = urllib.request.Request(os.environ["HEAR_URL"], json.dumps(body).encode(), head)
    with urllib.request.urlopen(call, timeout=60) as answer:
        for raw in answer:
            row = raw.decode("utf-8", "replace").strip()
            if not row.startswith("data:") or "[DONE]" in row:
                continue
            chunk = json.loads(row[5:])
            if chunk.get("model") and chunk["model"] not in got["models"]:
                got["models"].append(chunk["model"])
            for choice in chunk.get("choices") or []:
                text = (choice.get("delta") or {}).get("content") or ""
                if text.strip() and got["first_word_s"] is None:
                    got["first_word_s"] = round(time.monotonic() - began, 2)
                got["said"] += text
                got["finish"] = choice.get("finish_reason") or got["finish"]
    got["took_s"] = round(time.monotonic() - began, 2)
    if not got["finish"]:
        raise ValueError("the answer has no end")
    return got


def word(row):
    return row["said"].strip().strip("*. ").lower()


def main():
    question, lines = Path(sys.argv[1]).read_text(), json.loads(Path(sys.argv[2]).read_text())
    out, cap, live = Path(sys.argv[3]), int(sys.argv[4]), "--live" in sys.argv
    asks = list(requests(question, lines, (1,) if "--once" in sys.argv else (1, 2)))
    if len(asks) > cap:
        raise SystemExit(f"{len(asks)} requests, and only {cap} allowed")
    out.mkdir(mode=0o700)
    made = failed = 0
    rows = []

    def end(why):
        print(f"ENDED: {why}; {made} calls", flush=True)
        raise SystemExit(0 if why == "all asked" else 1)

    for name, one, text in asks:
        body = {
            "model": MODEL,
            "messages": [{"role": "user", "content": text}],
            "temperature": 0.3,
            "reasoning_effort": "low",
            "max_tokens": MOST_TOKENS,
            "stream": True,
            "stream_options": {"include_usage": True},
        }
        to = out / f"{name}.json"
        if not live:
            to.write_text(json.dumps(body, indent=1, ensure_ascii=False))
            continue
        made += 1
        row = {"name": name, **(one or {})}
        try:
            row.update(ask(body))
        except Exception as error:
            row["failed"] = f"{type(error).__name__}: {str(error)[:200]}"
            to.write_text(json.dumps(row, indent=1, ensure_ascii=False))
            print(name, "FAILED", row["failed"], flush=True)
            failed += 1
            if isinstance(error, urllib.error.HTTPError):
                end("refused")
            if failed >= 2:
                end("two failed calls in a row")
            continue
        failed = 0
        rows.append(row)
        to.write_text(json.dumps(row, indent=1, ensure_ascii=False))
        print(name, row["said"].strip()[:40], "| wanted", row.get("want"), "| first word", row["first_word_s"], "s, end", row["took_s"], "s", flush=True)
        if row["models"] != [MODEL]:
            end(f"answered by {row['models']}")
    if live:
        right = {want: sum(1 for row in rows if row.get("want") == want and word(row) == want) for want in ("yes", "no")}
        print("right:", right, "| not right:", [row["name"] for row in rows if row.get("want") not in (None, word(row))])
    print(len(asks), "requests")
    end("all asked")


main()