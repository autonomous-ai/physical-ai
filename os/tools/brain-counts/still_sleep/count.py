#!/usr/bin/env python3
"""Does the mind's question tell whether they still want the lamp asleep?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… [RUNS=2] [EFFORT=…] python3 -B count.py OUT.jsonl

`lines.json` holds forty lines somebody says to a lamp that they have just told to go to sleep (made up): twenty that leave that as it
was, a thanks, a last question, a last thing to do, and twenty that don't. Each is asked in `pai-mind`'s own words
(`still_sleep.md`), read from the program
(or in those of the file QUESTION), on the model that thinks before it answers. An answer counts by its first word, and
"misheard", it was never told to sleep, as the program takes it: awake.
`SAID=fresh.json`: twenty others, written after the first count and before any wording was tried on them.
`SAID=never_told.json`: fourteen written after the second one. Half were never meant for the lamp, half only name somebody else.
"""
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
QUESTION = pathlib.Path(os.environ.get("QUESTION") or HERE / "../../../crates/mind/src/still_sleep.md").read_text()

COUNTS = {"sleep": ["sleep"], "awake": ["awake", "misheard"]}


def ask(words):
    question = QUESTION.replace("{words}", json.dumps(words, ensure_ascii=False), 1)
    body = {"model": os.environ["MODEL"], "stream": False, "messages": [{"role": "user", "content": question}], "max_tokens": 4000}
    if os.environ.get("EFFORT"):
        body["reasoning_effort"] = os.environ["EFFORT"]
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "still-sleep-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        return json.load(reply)["choices"][0]["message"].get("content") or ""


def main():
    rows = []
    with open(sys.argv[1], "w") as out:
        for run in range(int(os.environ.get("RUNS", "2"))):
            for wants, lines in json.loads((HERE / os.environ.get("SAID", "lines.json")).read_text()).items():
                for line in lines:
                    row, began = {"run": run, "wants": wants, "line": line}, time.monotonic()
                    try:
                        row["answer"] = ask(line)
                        row["said"] = (re.findall(r"[a-z]+", row["answer"].lower()) or [""])[0]
                    except (OSError, ValueError, KeyError) as error:
                        row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                    row["seconds"] = round(time.monotonic() - began, 1)
                    rows.append(row)
                    print(json.dumps(row, ensure_ascii=False), file=out, flush=True)
                    if row.get("said") not in COUNTS[wants]:
                        print(f"wants {wants}: {line} -> {row.get('answer', row.get('failed'))[:120]}")
    print("\n| what the line leaves | asked | sleep | awake | anything else | failed |\n|---|---:|---:|---:|---:|---:|")
    for wants in ("sleep", "awake"):
        mine = [row for row in rows if row["wants"] == wants]
        said = [row.get("said") for row in mine if "failed" not in row]
        awake = sum(said.count(word) for word in COUNTS["awake"])
        print(f"| {wants} | {len(mine)} | {said.count('sleep')} | {awake} | {len(said) - said.count('sleep') - awake} | {len(mine) - len(said)} |")
    took = sorted(row["seconds"] for row in rows if "failed" not in row)
    if took:
        print(f"\nseconds: middle {took[len(took) // 2]}, nine in ten {took[len(took) * 9 // 10]}, longest {took[-1]}")


if __name__ == "__main__":
    main()
