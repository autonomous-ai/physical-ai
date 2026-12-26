"""Read a completed stop or repeat trial without printing any job text or identifiers."""

import json
import sqlite3
import sys
from pathlib import Path

from broker import AGENT, MACHINE
from measure import rows, score


def evidence(root):
    row = score(root)
    called = [e["argv"] for e in rows(root / "events.jsonl") if e["what"] == "argv"]
    starts = [argv for argv in called if argv[0] == "new"]
    closes = [argv for argv in called if argv[0] == "close"]
    db = sqlite3.connect((root / "store/tasks.sqlite3").as_uri() + "?mode=ro&immutable=1", uri=True)
    try:
        tasks = json.loads(db.execute("select snapshot from state").fetchone()[0])["tasks"]
    finally:
        db.close()
    replies = []
    for request in rows(root / "brain/model.asked.jsonl"):
        last = request["body"]["messages"][-1]
        if last["role"] == "tool":
            reply = json.loads(last["content"])
            replies.append(reply.get("state", reply.get("stop", reply.get("why"))))
    row["tool_replies"] = replies
    row["task_rows"] = len(tasks)
    row["launch_requests"] = len(starts)
    row["checks"]["one_dispatch"] = len(starts) == len(tasks) == 1
    if row["kind"] == "stop":
        row["checks"]["exact_close"] = closes == [
            ["close", "--machine", MACHINE, AGENT, "--now", "--json"]
        ]
    else:
        row["checks"]["same_start_twice"] = replies == ["started", "started"]
    row["passed"] = all(row["checks"].values())
    return row


if __name__ == "__main__":
    print(json.dumps([evidence(Path(d).resolve()) for d in sys.argv[1:]], indent=2))
