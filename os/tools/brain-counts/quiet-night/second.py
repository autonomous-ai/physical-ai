#!/usr/bin/env python3
"""An answer that says "done" and called nothing: does the look back (`crates/mind/src/undone.rs`) make it good?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B second.py [--out FILE]
    python3 -B second.py --check        sends nothing

`said_only.jsonl`: every answer of the four runs of `count.py` that had called nothing, each once, as our Qwen gave it. `due`: something was to be
done. `waits`: it asked them back, so nothing is to be done yet. `other`: "Good night!" and the like, for a reader.
First the program's question, do they count on it; then, where yes, the second step two times each way, in turn:
  today   as `undone.rs` has it
  quoted  its answer isn't there as its turn of the talk, but told in the look back's own words, behind their line
With the functions' shorter texts (`shorter.py`), as they go into the build of 28 December, 20:00.
The bars, written before any run: `quoted` makes good 9 of 10 of what is due, and at least a quarter of all more than `today`; what waits is not done
once more often than today; nobody's `other` line sets a quiet night. Else `undone.rs` stays as it is.

First run (28 Dec, 15:53, today's long texts): with one sentence more, "They have heard you say it, and count on it.", 10 of 44 were made good, and 18 as
today. So that is out. What it said where it called nothing: "nothing.", 37 of 60, or its promise once more, as if it were done. It reads "I've turned
them off" as its own turn, and believes it. That is why `quoted`.
"""

import argparse
import collections
import json
import os
import re
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402
import shorter  # noqa: E402

QUOTED = "{line}\n\n(For you to know, not said by anybody: this they said to you just now, and you have answered them: \"{answer}\" {fact})"


def done(row, calls):
    """Whether what was due is done by these calls."""
    if row["wants"]:
        return any(name == row["wants"] for name, _ in calls)
    return [args.get("value") for name, args in calls if name == "set_setting" and args.get("name") == count.NAME] == [row["value"]]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    rows = [json.loads(line) for line in (HERE / "said_only.jsonl").read_text().splitlines()]
    count.check()
    body, mind = shorter.bodies()["short"], HERE.parents[2] / "crates/mind/src"
    nothing, still, look = count.look_back(None, "", "")
    before, after = (mind / "counts_on.md").read_text().split("{lamp}")
    if args.check:
        assert done({"wants": "light", "value": None}, [("light", {})]) and not done({"wants": None, "value": "off"}, [("set_setting", {"name": count.NAME, "value": "22:00-07:00"})])
        print(collections.Counter(row["kind"] for row in rows), "\n" + QUOTED.format(line="LINE", answer="ANSWER", fact=nothing + still + look))
        return
    keep, sums, seen, in_a_row = args.out.open("w") if args.out else None, collections.Counter(), set(), 0

    def ask(sent, within):
        """An answer, or none where it came too late; two in a row or a refusal end the count."""
        nonlocal in_a_row
        try:
            found = count.ask(sent, within)
            in_a_row = 0
            return found
        except (OSError, ValueError, KeyError) as error:
            in_a_row += 1
            print("failed:", type(error).__name__, getattr(error, "code", ""), flush=True)
            if in_a_row == 2 or "HTTPError" in type(error).__name__:
                show(sums)
                sys.exit("the count ends here")
            time.sleep(60)
            return None

    for row in rows:
        plain = re.sub(r"\[[^\]]*\] *", "", row["answer"]).strip() or "[quiet]"
        question = before.replace("{they}", '"' + row["said"] + '"') + '"' + plain + '"' + after.rstrip()
        word = ask({"model": os.environ["TALK"], "stream": False, "max_tokens": 4000, "reasoning_effort": "low", "messages": [{"role": "user", "content": question}]}, 60)
        yes = bool(word) and (word.get("content") or "").strip().lower().startswith("yes")
        sums[row["kind"], "counted on" if yes else "not counted on"] += 1
        for turn in range(4 if yes else 0):
            way = "quoted" if turn % 2 else "today"
            sent = json.loads(json.dumps(body)) | {"model": os.environ["TALK"], "stream": False, "max_tokens": count.MOST} | json.loads(os.environ.get("EXTRA", "{}"))
            night = count.told(row["value"] == "off")
            sent = json.loads(json.dumps(sent).replace(count.VOLUME, count.VOLUME + " " + json.dumps(night)[1:-1]))
            fact = nothing + still + look
            turns = [{"role": "user", "content": row["said"]}, {"role": "assistant", "content": plain}, {"role": "user", "content": fact}]
            if way == "quoted":
                turns = [{"role": "user", "content": QUOTED.format(line=row["said"], answer=plain, fact=fact)}]
            sent["messages"][-1:] = [*count.BEFORE, *turns]
            message = ask(sent, 20 if seen else 60)
            seen.add(way)
            if not message:
                continue
            calls = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]
            what = ("done" if done(row, calls) else "not done") if row["kind"] == "due" else "called something" if calls else "called nothing"
            sums[row["kind"], way, what] += 1
            line = json.dumps({**row, "way": way, "calls": calls, "then": (message.get("content") or "").strip()[:160], "what": what}, ensure_ascii=False)
            print(line, flush=True)
            if keep:
                keep.write(line + "\n")
    show(sums)


def show(sums):
    for what, number in sorted(sums.items()):
        print(" · ".join(what) + f": {number}")
    print("Used: " + ", ".join(f"{name} {number}" for name, number in count.USED.items()))


if __name__ == "__main__":
    main()
