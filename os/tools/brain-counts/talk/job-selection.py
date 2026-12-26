"""Which context should leave with the job? Print the questions offline, or run the bench on Qwen."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import urllib.request

HERE = Path(__file__).resolve().parent
SYSTEM = (HERE / "job-selection.md").read_text().strip()
SETS = [("3fda8d46ef", "thirty-jobs.json"), ("9781008573", "twenty-jobs-private.json")]


def load(rev, name):
    if (HERE / name).exists():
        return json.loads((HERE / name).read_text())
    return json.loads(subprocess.check_output(
        ["git", "show", f"{rev}:os/tools/brain-counts/talk/{name}"], cwd=HERE))


def question(row, job):
    data = {"job": job, "request": row["line"]}
    if row["before"]:
        they, you = row["before"][-1]
        data["previous"] = {"they": they, "you": you}
    if row["wishes"]:
        data["wishes"] = [{"number": i, "text": wish} for i, wish in enumerate(row["wishes"], 1)]
    if not ("previous" in data or "wishes" in data):
        return None
    return json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def pick(text):
    url = os.environ["CHAT_URL"]
    if not url.startswith("https://") or "/qwen/" not in url.lower():
        raise SystemExit("Use the HTTPS Qwen route")
    data = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0,
            "max_tokens": 128, "messages": [{"role": "system", "content": SYSTEM},
                                           {"role": "user", "content": text}]}
    headers = {"Authorization": "Bearer " + os.environ["CHAT_KEY"],
               "Content-Type": "application/json", "User-Agent": "curl/8"}
    request = urllib.request.Request(url, json.dumps(data).encode(), headers)
    with urllib.request.urlopen(request, timeout=30) as response:
        reply = json.load(response)["choices"][0]["message"]["content"] or ""
    try:
        choice = json.loads(reply)
    except ValueError:
        return None
    if not isinstance(choice, dict) or set(choice) != {"previous", "wishes"}:
        return None
    if type(choice["previous"]) is not bool or not isinstance(choice["wishes"], list):
        return None
    if any(type(n) is not int or n <= 0 for n in choice["wishes"]):
        return None
    return choice


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--jobs", type=Path, help="Optional JSON array of {id,job} for actual handovers, in order")
    args = parser.parse_args()
    rows = {r["id"]: r for rev, name in SETS for r in load(rev, name)}
    tasks = json.loads(args.jobs.read_text()) if args.jobs else rows.values()
    for task in tasks:
        row = rows[task["id"]]
        text = question(row, task["job"])
        if not args.run:
            print(row["id"], text or "no context")
            continue
        result = pick(text) if text else None
        if result and any(i > len(row["wishes"]) for i in result["wishes"]):
            result = None
        print(row["id"], result if result else ("job alone" if text else "no context"), flush=True)


if __name__ == "__main__":
    main()
