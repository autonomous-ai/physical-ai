"""How long pai-tasks takes from a task's start to its engine's first step, from a bus recording (`pai-bus record`).

python3.12 task_start.py FILE.jsonl …     Read only; times and numbers only, never a word of the task.

  asked     `mind/decision` with the tasks' act `run` (the person's yes is answered), by the mind's message
  accepted  `tasks/step` 0: the engine took the turn (its own time, `at_unix_ms`)
  first     `tasks/step` 1: the engine's first call or reply (the same)
`tasks/step` is there for the lamp's own OpenClaw only, and only while pai-peek is in monitor mode (docs/tasks.md)."""
import base64, json, statistics, sys


def read(files):
    for file in files:
        for line in open(file):
            row = json.loads(line)
            if "header" in row and row.get("payload_b64") and row["header"].get("topic") in ("mind/decision", "tasks/step"):
                try:
                    yield row["header"], json.loads(base64.b64decode(row["payload_b64"]))
                except ValueError:
                    continue


def starts(messages):
    """One row a task. Two clocks: bus times are only taken from bus times, and the engine's from the engine's."""
    ran, tasks = [], {}
    for header, value in messages:
        at = header["at_us"] / 1e6
        if header["topic"] == "mind/decision":
            if any(a.get("actor") == "tasks" and a.get("verb") == "run" and a.get("setting") in ("accepted", None) for a in value.get("acts") or []):
                ran.append(at)
        elif value.get("n") in (0, 1):
            tasks.setdefault((value.get("store_id"), value["task"]), {}).setdefault(value["n"], (at, value["at_unix_ms"] / 1e3))
    rows = []
    for (_, task), steps in sorted(tasks.items(), key=lambda x: x[0][1]):
        zero, one = steps.get(0), steps.get(1)
        ask = max((at for at in ran if one and at <= one[0]), default=None)
        rows.append({"task": task, "accepted_to_first": one[1] - zero[1] if zero and one else None, "asked_to_first_told": one[0] - ask if ask else None})
    return rows


def main():
    rows = starts(read(sys.argv[1:]))
    show = lambda v: "-" if v is None else f"{v:.2f}"
    print("| Task | Turn accepted to first step, s | The person's yes to the first step on the bus, s (read once a second) |\n|---:|---:|---:|")
    for r in rows:
        print(f"| {r['task']} | {show(r['accepted_to_first'])} | {show(r['asked_to_first_told'])} |")
    for key in ("accepted_to_first", "asked_to_first_told"):
        q = [r[key] for r in rows if r[key] is not None]
        print(f"{key}: {len(q)} tasks" + (f", median {statistics.median(q):.2f} s, slowest {max(q):.2f} s" if q else ""))


if __name__ == "__main__":
    main()
