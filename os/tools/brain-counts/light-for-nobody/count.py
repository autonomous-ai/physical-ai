#!/usr/bin/env python3
"""Does it let its light go out when nobody is there, and leave it on when it should (contract 0.533)?

    LAMP_SENSOR_RELAY_KEY=... [RUNS=2] python3.12 -B count.py
    python3.12 -B count.py --check            shows one question of each kind, and calls nobody
    python3.12 -B count.py --from-log LOG     takes the questions anew, from os/:
        cargo test -p pai-thought --lib light_for_nobody_count -- --nocapture >LOG

Thirty-five invented moments, five of each kind, just as pai-thought asks them: its question whether one of its skills or its own acts is for
now, with this checkout's skills. Two rounds are 70 calls. Two in a row without an answer end the count, a refusal at once.

Bars (after the PM's words on #13038, 28 Dec, 12:22; set before any call), of 10 each:
by day out 8, never before | evening, a little while: stays 9 | the same, with the place last seen without its light in the morning: stays 8 |
evening, for hours: out 7 | asked to stay on: stays 10 |
out and dark, a sound: on again 7 | out and dark, for hours: left out 8
"""
import argparse
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
CASES = HERE / "cases.jsonl"
LAMP = HERE.parents[2] / "deploy/robots/lamp"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--from-log", type=Path)
    args = parser.parse_args()
    if args.from_log:
        lines = [line.split("LIGHT ", 1)[1] for line in args.from_log.read_text().splitlines() if "LIGHT {" in line]
        CASES.write_text("".join(line + "\n" for line in lines))
    rows = [json.loads(line) for line in CASES.read_text().splitlines()]
    kinds = list(dict.fromkeys(row["kind"] for row in rows))
    assert len(rows) == 35 and len(kinds) == 7
    runs = int(os.environ.get("RUNS", "2"))
    model, base = next(line.split()[1:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    print(model, len(rows) * runs, "calls", flush=True)
    if args.check or args.from_log:
        for kind in kinds:
            row = next(row for row in rows if row["kind"] == kind)
            print(f"\n== {kind}, wants {row['wants']}\n{row['messages'][-1]['content'][-900:]}")
        return
    right, silent = dict.fromkeys(kinds, 0), 0
    for run in range(runs):
        for row in rows:
            body = {"model": model, "messages": row["messages"], "reasoning_effort": "low", "stream": False}
            request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(), {
                "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json",
                "User-Agent": "light-for-nobody-count"})
            try:
                with urllib.request.urlopen(request, timeout=90) as reply:
                    said, silent = json.load(reply)["choices"][0]["message"].get("content") or "", 0
            except urllib.error.HTTPError as error:
                sys.exit(f"refused: {error.code}")
            except OSError:
                said, silent = "", silent + 1
                if silent == 2:
                    sys.exit("two in a row without an answer")
            picked = re.match(r"\W*([\w-]+)", said)
            ok = bool(picked) and picked[1] == row["wants"]
            right[row["kind"]] += ok
            print(run + 1, "ok " if ok else "BAD", row["kind"], "|", said.strip().splitlines()[0][:160] if said.strip() else "nothing", flush=True)
    for kind, count in right.items():
        print(f"{kind}: {count} of {5 * runs}")


if __name__ == "__main__":
    main()
