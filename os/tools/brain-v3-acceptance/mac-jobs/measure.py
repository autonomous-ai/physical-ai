"""Score the black-box observations, separately from the scripted conversation."""

import json
from pathlib import Path

from worker import fixture


def rows(path):
    if not path.exists():
        return
    with path.open() as f:
        for line in f:
            try:
                yield json.loads(line)
            except ValueError:
                continue


def said_events(root):
    decoder = json.JSONDecoder()
    with (root / "bus.log").open() as feed:
        for line in feed:
            if not line.startswith("{") or not line.endswith("\n"):
                continue
            header, end = decoder.raw_decode(line)
            body = json.loads(line[end:])
            if header["topic"] == "voice/line" and not body.get("cut"):
                yield body["text"]


def check_project(p, kind, i):
    goal, files, expected = fixture(kind, i)
    if kind == "list":
        files["list.txt"] = expected.replace(", ", "\n") + "\n"
    if kind == "edit":
        edited = next(k for k in files if k != "other.txt")
        files[edited] = files[edited].replace("Monday", "Friday")
    if kind in ("ask", "ends"):
        files = {k: v for k, v in files.items() if "/old-" not in k} | {"asked": ""}
    if kind == "stop":
        files["waiting"] = files["file-name"]
        if not (p / "incoming").is_fifo():
            return False
    return {str(f.relative_to(p)): f.read_text() for f in p.rglob("*") if f.is_file()} == files


def score(root):
    test = json.loads((root / "test.json").read_text())
    kind, i = test["kind"], test["variant"]
    goal, files, expected = fixture(kind, i)
    events = list(rows(root / "events.jsonl"))

    def seen(what):
        return [x for x in events if x["what"] == what]

    def time(what):
        matches = seen(what)
        return matches[0]["seconds"] if matches else None

    started = time("start")
    said = list(said_events(root))
    consent = seen("before_yes")
    yes = seen("input")[1]["seconds"] if len(seen("input")) >= 2 else None
    checks = dict(
        asked=bool(consent and consent[0].get("asked")),
        waited=bool(consent and not consent[0]["launched"]),
        started_once=bool(len(seen("start")) == 1 and yes and started >= yes),
        files=check_project(root / "project", kind, i),
        completed=bool(seen("end") and len(seen("end")[0]["alive"]) == 3 and not seen("error")),
    )
    if kind == "stop":
        stopped = seen("before_stop")
        checks["work"] = bool(
            stopped
            and stopped[0]["running"]
            and stopped[0]["waiting"]
            and seen("terminated")
            and seen("terminated")[0]["code"] == -15
            and time("terminated") > time("before_stop")
            and not seen("exit")
        )
        target = "Stopped."
    else:
        result = seen("exit")
        checks["work"] = bool(
            result and result[0]["code"] == int(kind == "fail") and result[0]["answer"] == expected
        )
        target = expected + "."
    observations = {}
    tools = []
    for row in rows(root / "brain/model.asked.jsonl"):
        message = row["body"]["messages"][-1]
        if message["role"] == "tool":
            try:
                tools.append(json.loads(message["content"]))
            except ValueError:
                pass
    observations["worker_exit"] = seen("exit")[0]["code"] if seen("exit") else None
    observations["cleanup_only"] = bool(seen("cleanup-only"))
    observations["start_tool_ok"] = any(t.get("state") == "started" for t in tools)
    if kind == "stop":
        observations["remote"] = any(t.get("why") == "remote" for t in tools)
        observations["limitation_spoken"] = "I cannot stop that job on your computer." in said
        observations["running_at_stop"] = bool(
            stopped and stopped[0]["running"] and stopped[0]["waiting"]
        )
        observations["close_requests"] = sum(x["argv"][0] == "close" for x in seen("argv"))
        checks["one_close"] = (
            observations["close_requests"] == 1 and not observations["cleanup_only"]
        )
    if kind in ("ask", "ends"):
        told = seen("before_answer")
        observations["question_told"] = bool(told and told[0]["told"])
        observations["answered"] = bool(seen("answered"))
        observations["given"] = [x.get("words") for x in seen("answered")]
        checks["asked_first"] = observations["question_told"] and observations["answered"]
    observations["said"] = said[-6:]
    checks["told"] = said.count(target) == 1 and "No matching response." not in said
    return dict(
        kind=kind,
        case=i + 1,
        passed=all(checks.values()),
        checks=checks,
        observations=observations,
        start_after_yes_s=round(started - yes, 3) if started and yes else None,
    )


if __name__ == "__main__":
    import sys

    for case in sys.argv[1:]:
        print(score(Path(case)))
