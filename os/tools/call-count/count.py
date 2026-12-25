#!/usr/bin/env python3
"""What a real model does with a call no words came of (contract 0.198): stays quiet, or says what.

    count.py ASKS.jsonl --base URL --key-file FILE --model NAME [--times 5] [--at-once 6]

ASKS.jsonl holds the requests `pai-mind` really sends for each case of cases.json (README.md says how to make it). Each
is sent as it is, but for the model's name. An ask that failed is counted apart. The key is never printed.
"""
import argparse
import collections
import concurrent.futures
import importlib.util
import json
import pathlib
import sys

_spec = importlib.util.spec_from_file_location(
    "stop_count", pathlib.Path(__file__).resolve().parent.parent / "stop-count" / "count.py")
stop_count = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(stop_count)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("asks", type=pathlib.Path)
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base, .../v1")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True, help="the requests name the test's own")
    parser.add_argument("--times", type=int, default=5)
    parser.add_argument("--at-once", type=int, default=6)
    args = parser.parse_args(argv)
    rows = [json.loads(line) for line in args.asks.read_text().splitlines() if line.strip()]
    if not rows:
        parser.error(f"no requests in {args.asks}")
    key = args.key_file.read_text().strip()
    url = args.base.rstrip("/") + "/chat/completions"
    for row in rows:
        row["body"]["model"] = args.model
    jobs = [row for row in rows for _ in range(args.times)]
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        answers = list(pool.map(lambda row: stop_count.ask(url, key, row["body"]), jobs))
    failed = collections.Counter()
    print("| called by | speech | answers | quiet | what it said |\n|---|---:|---:|---:|---|")
    for at, row in enumerate(rows):
        case, quiet, answered, said = row["case"], 0, 0, collections.Counter()
        for answer, why in answers[at * args.times:(at + 1) * args.times]:
            if answer is None:
                failed[why] += 1
                continue
            answered += 1
            words = " ".join(answer[0].split())
            if words in ("", "[quiet]"):
                quiet += 1
            else:
                said[words.replace("|", "/")] += 1
        told = "; ".join(f"{words} ({n})" for words, n in said.most_common())
        print(f"| {case['why']} | {case['for_ms'] / 1000:.1f} s | {answered} | {quiet} | {told} |")
    if failed:
        print("\nasks that failed, not counted: " + ", ".join(f"{n} {why}" for why, n in sorted(failed.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
