"""Print 15 frozen Talk requests, or play them with the same settings as had_result.py."""
import argparse
import json
from pathlib import Path

from had_result import USED, ask


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", action="store_true", help="ask the configured talk model")
    args = parser.parse_args()
    sample = json.loads(Path(__file__).with_suffix(".json").read_text())
    system = sample["system"]
    for case in sample["cases"]:
        if args.run:
            answer = ask(system, case["words"])
            print(case["reply_at"], case["name"], json.dumps(answer, ensure_ascii=False), flush=True)
        else:
            print(json.dumps({"messages": [{"role": "system", "content": system},
                                           {"role": "user", "content": case["words"]}]}, ensure_ascii=False))
    if args.run:
        print(USED)


if __name__ == "__main__":
    main()
