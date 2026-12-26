"""Twenty invented moments for pai-thought. Run from the repo with LAMP_SENSOR_RELAY_KEY set.
Use --check offline. Refresh cases with --from-log LOG after running in os/
cargo test -p pai-thought --lib wake_count -- --nocapture --test-threads=1 >LOG.
Only the thinking step is measured. Read every talk action for an ordinary second call.
"""
import argparse
import json
import os
from pathlib import Path
import re
import urllib.request

HERE = Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
CASES = HERE / "cases.jsonl"


def opening():
    parts = [(LAMP / f"thought/{name}.md").read_text()
             for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def cases(path):
    if path:
        rows = [json.loads(line.split("WAKE ", 1)[1])
                for line in path.read_text().splitlines() if "WAKE {" in line]
    else:
        rows = [json.loads(line) for line in CASES.read_text().splitlines()]
    assert len(rows) == 20
    assert {(r["pair"], r["answered"]) for r in rows} == {
        (n, answer) for n in range(1, 11) for answer in (True, False)}
    for r in rows:
        assert ("wake_again" in str(r["messages"])) != r["answered"]
    if path:
        CASES.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--from-log", type=Path)
    args = parser.parse_args()
    rows = cases(args.from_log)
    system = {"role": "system", "content": opening()}
    _, model, base = next(line.split() for line in (LAMP / "models").read_text().splitlines()
                          if line.startswith("pai-thought "))
    print(model, len(rows), "cases", flush=True)
    if args.check or args.from_log:
        return
    key = os.environ["LAMP_SENSOR_RELAY_KEY"]
    picks = [0, 0]
    unparsed = 0
    for row in rows:
        answered = row["answered"]
        body = {"messages": [system, *row["messages"]], "model": model,
                "temperature": 0.3, "reasoning_effort": "none", "stream": False}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=30) as response:
            text = json.load(response)["choices"][0]["message"]["content"]
        actions = re.split(r"(?im)^\s*\**actions\**\s*:", text, maxsplit=1)
        if len(actions) != 2:
            print(row["pair"], "answered" if answered else "still", "inspect", text, flush=True)
            unparsed += 1
            continue
        acts = actions[1].strip()
        picks[int(answered)] += bool(re.search(r"(?im)^[-*\s]*talk\**:\s*\**wake_again\b", acts))
        print(row["pair"], "answered" if answered else "still", acts, flush=True)
    print("Unparsed records:", unparsed)
    print(f"wake_again selected: still {picks[0]}/10, answered {picks[1]}/10")


if __name__ == "__main__":
    main()
