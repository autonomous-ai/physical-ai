"""Generate a compact, local audit from the measured folder. No content or machine identifiers."""

import json
import sqlite3
import sys
from pathlib import Path

from batch import cases
from measure import rows, said_events, score
from worker import fixture


def observation(d, k, i):
    result = score(d)
    events = list(rows(d / "events.jsonl"))
    incoming = [a["body"]["messages"][-1] for a in rows(d / "brain/model.asked.jsonl")]
    logs = (d / "lamp.log").read_text(errors="replace")
    voice = list(said_events(d))
    tools = [json.loads(a["content"]) for a in incoming if a["role"] == "tool"]
    db = sqlite3.connect((d / "store/tasks.sqlite3").as_uri() + "?mode=ro&immutable=1", uri=True)
    try:
        state = json.loads(db.execute("select snapshot from state").fetchone()[0])
    finally:
        db.close()
    goal, files, expected = fixture(k, i)
    target = "Stopped." if k == "stop" else expected + "."
    result["observations"].update(
        task_state=[t["dispatch"]["state"] for t in state["tasks"]],
        tool_status=[t.get("state", t.get("why", "other")) for t in tools],
        request_count=sum(e.get("argv", [""])[0] == "new" for e in events),
        result_count=voice.count(target),
        unmatched_count=voice.count("No matching response."),
        no_answer="no more of it is taken: no_answer" in logs,
        unsaid="quiet unsaid" in logs,
        library_before_first_call=0
        <= logs.find("pai-act: act/library:")
        < logs.find("called by Name"),
        result_offered=any(
            '"kind":"work"' in str(m["content"]) and expected in str(m["content"]) for m in incoming
        ),
    )
    return result


if __name__ == "__main__":
    run = Path(sys.argv[1]).resolve()
    original = json.loads((run / "r/cases.json").read_text())
    data = []
    for (k, i), raw in zip(cases, original, strict=True):
        d = run / "r" / (k[0] + k[-1] + str(i))
        item = raw if "trial_exit" in raw else observation(d, k, i)
        assert (item["kind"], item["case"], item["passed"]) == (k, i + 1, raw["passed"])
        data.append(item)
    warm = []
    for k, i in cases:
        if i == 2:
            warm.append(observation(run / "w" / k, k, i))
    events = list(rows(run / "control/events.jsonl"))
    direct = dict(
        person_lines=sum(x["what"] == "input" for x in events),
        worker_starts=sum(x["what"] == "start" for x in events),
        worker_exits=[x["code"] for x in events if x["what"] == "exit"],
        timeline_s={
            x["what"]: x["seconds"]
            for x in events
            if x["what"] in ("input", "start", "exit", "before_yes")
        },
    )
    print(
        json.dumps(
            {"first_attempts": data, "after_ready": warm, "direct_request": direct}, indent=2
        )
    )
