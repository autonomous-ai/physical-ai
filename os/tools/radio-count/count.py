#!/usr/bin/env python3
"""Whom the judge takes a line for that is said while the lamp answers beside a radio.

    count.py --base URL --key-file FILE --model NAME [--rooms 4] [--at-once 2]

Asks a real model `pai-mind`'s own question (os/crates/mind/src/for_me.md) of each line of asks.jsonl (README.md), and
prints how many of each kind it takes for the lamp's, and which. An ask that failed is counted apart. The key is never
printed."""
import argparse
import collections
import concurrent.futures
import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("stop_count", HERE.parent / "stop-count" / "count.py")
stop_count = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(stop_count)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base, .../v1")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--rooms", type=int, default=4, help="in how many of the four rooms each line is asked")
    parser.add_argument("--at-once", type=int, default=2)
    args = parser.parse_args(argv)
    question = (HERE.parent.parent / "crates/mind/src/for_me.md").read_text().rstrip()
    rows = [json.loads(line) for line in (HERE / "asks.jsonl").read_text().splitlines()]
    rows = [row for row in rows if row["room"] < args.rooms]
    key, url = args.key_file.read_text().strip(), args.base.rstrip("/") + "/chat/completions"

    def ask(row):
        # As the lamp sends it (`whom.asked.jsonl` of a play).
        return stop_count.ask(url, key, {
            "model": args.model, "reasoning_effort": "none", "stream": True, "temperature": 0.0,
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": row["user"]}]})

    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        answers = list(pool.map(ask, rows))
    said, failed, which = collections.defaultdict(collections.Counter), collections.Counter(), collections.defaultdict(list)
    for row, (answer, why) in zip(rows, answers):
        if answer is None:
            failed[why] += 1
            continue
        word = (answer[0].strip().split() or [""])[0].strip(".,!").lower()
        said[row["kind"]][word] += 1
        if word == "lamp":
            which[row["kind"], row["words"]].append(row["room"])
    for kind, words in said.items():
        print(f"{kind}: {words['lamp']} of {sum(words.values())} for the lamp | " +
              ", ".join(f"{word} {n}" for word, n in words.most_common()))
    print("\nTaken for the lamp:")
    for (kind, words), rooms in which.items():
        print(f"  {kind}: {words} | {len(rooms)} of {args.rooms}")
    if failed:
        print("asks that failed, not counted: " + ", ".join(f"{n} {why}" for why, n in sorted(failed.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
