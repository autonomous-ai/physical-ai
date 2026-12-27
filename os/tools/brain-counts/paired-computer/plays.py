#!/usr/bin/env python3
"""Play a spoken computer job on the virtual lamp with real pai-tasks. See README.md."""
import argparse
import base64
import json
import os
import runpy
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
RUN = runpy.run_path(str(HERE.parents[1] / "brain-v3-acceptance" / "run-scene.py"))
REMOTE = "0123456789abcdef0123456789abcdef"


def request_for(kind):
    if kind == "unknown":
        return "Hey Lamp, ask my Travel Mac to "
    return "Hey Lamp, ask my " + ("Windows computer" if kind == "second" else "Mac") + " to "


def destination(kind):
    return {"second": "Windows", "unknown": "Travel Mac"}.get(kind, "Mac")


def acknowledgement(kind):
    return "Your Windows computer took the job." if kind == "second" else "Your Mac took the job."


FIND = "find my green notes"
FOUND = "The green notes are in the June folder."
QUESTION = "Permanently erase the sample file on your Mac?"
ERASE = "permanently erase my sample file"
REPLIES = {"confirm": "Hey Lamp, yes, erase it.", "decline": "Hey Lamp, no, keep it.", "silent": ""}
CASES = {
    "named": ("show the weather", "It is sunny in June City."),
    "second": ("show my next appointment", "The appointment is at noon."),
    "unpaired": ("open the library page", ""),
    "asleep": ("write an email draft without sending it", ""),
    "decline": (ERASE, "I kept the sample file."),
    "stop": ("count my photographs", "There are twelve photos."),
    "delayed": (FIND, FOUND),
}
CONTROLS = {"unknown": (FIND, ""), "confirm": (ERASE, "I erased the sample file."), "silent": (ERASE, ""),
            "refused": (ERASE, ""), "omit": (FIND, FOUND), "empty": (FIND, FOUND), "summary": (FIND, FOUND)}
STOP = "Hey Lamp, stop that job."
STOPPED = "I stopped the job."
WAIT = "I asked. No word yet."
OFFLINE = "Your Mac seems offline. Nothing started."
ABSENT = "I don't have a Mac connected."
UNKNOWN = "I can't confirm the job started."
ASK_WHERE = "I haven't started. Which computer?"
NOT_PAIRED = "I don't know Travel Mac. I know Mac."


def model(kind, task, result):
    args = {"task": task}
    if kind != "omit":
        args["on"] = destination(kind)
    turns = [
        {"role": "user", "when": "Heard of the lamp", "say": "no" if kind == "empty" else "yes", "again": True},
        {"role": "user", "when": STOP, "calls": [{"name": "stop_agent_task", "arguments": {}}]},
        {"role": "user", "when": request_for(kind) + task, "calls": [{"name": "start_agent_task", "arguments": args}]},
        {"role": "tool", "when": "computer_offline", "say": OFFLINE},
        {"role": "tool", "when": "missing_destination", "say": ASK_WHERE},
        {"role": "tool", "when": "no_such_computer", "say": NOT_PAIRED if kind == "unknown" else ABSENT},
        {"role": "tool", "when": '"stop":"stopped"', "say": STOPPED},
        {"role": "tool", "when": '"state":"started"', "say": acknowledgement(kind)},
        {"role": "tool", "when": '"begun":null', "say": WAIT},
        {"role": "tool", "when": '"state":"unsure"', "say": WAIT},
        {"role": "user", "when": "nobody can tell whether it began", "say": UNKNOWN},
    ]
    if kind in REPLIES:
        turns[:0] = [
            {"role": "user", "when": "It wrote:", "say": "yes"},
            {"role": "user", "when": "They said next:", "say": "yes" if kind == "confirm" else "no"},
            {"role": "user", "when": "What will be done:", "say": "no"},
            {"role": "user", "when": QUESTION, "say": QUESTION},
        ]
        if REPLIES[kind]:
            turns.append({"role": "user", "when": REPLIES[kind], "say": "I passed that on.", "again": True})
    if result:
        words = {"empty": "Okay.", "summary": "They are in June."}.get(kind, result)
        turns.insert(0, {"role": "user", "when": result, "say": words})
    return {"model": "lamp-mind", "turns": [*turns, {"again": True, "say": "No match."}]}


def play(bins, kind, directory):
    task, result = (CASES | CONTROLS)[kind]
    spec = dict(kind=kind, result=result, work_s=45 if kind == "stop" else 3)
    if kind in REPLIES:
        spec.update(question=QUESTION, task=task, reply=REPLIES[kind])
    (directory / "case.json").write_text(json.dumps(spec))
    (directory / "model.json").write_text(json.dumps(model(kind, task, result)))
    computer = directory / "computer"
    shutil.copyfile(HERE / "computer.py", computer)
    computer.chmod(0o700)
    port, local = RUN["free_ports"](2)
    # No inherited account, relay key, model or audio settings.
    env = dict(HOME=str(directory), PAI_SIM_SPEAKER="silent", PORT=str(local),
               PATH=os.pathsep.join([str(bins), str(Path(sys.executable).parent), "/usr/bin", "/bin"]))
    bus = directory / "bus"
    sim = bins / "pai-sim"
    pids = RUN["Pids"](directory)

    def start(name, *args):
        log = name + ".log"
        proc = RUN["start"](pids, name, list(map(str, args)), log, env, directory)
        RUN["wait_alive"](proc, .5, name, directory, log)
        return proc

    def command(*args):
        subprocess.run([sim, *args], check=True, timeout=10, env=env, capture_output=True)

    try:
        start("lamp", sim, "run", directory, "--brain", "--mind-script", directory / "model.json",
              "--listen", f"127.0.0.1:{port}")
        time.sleep(2)
        tasks = start("tasks", bins / "pai-tasks", "serve", "--enable", "--watch", "--progress",
                      "--answer-ended", "--reply-named",
                      "--close-told", "--set-up-later", "--targets-from-machines", "codex",
                      "--engines-from-machines", "--boot-id", "play", "--dir", directory / "store",
                      "--socket", directory / "ask", "--voice-socket", directory / "voice-socket",
                      "--bus-root", bus, "--targets", directory / "targets.json", "--harness", computer)
        command("units", "started", bus, str(tasks.pid), "pai-tasks")
        start("rec", bins / "pai-bus", "--root", bus, "record-all", "--max-mb", "100", directory / "rec.jsonl")
        # A cold host can still be starting the virtual parts during the first utterance.
        until = time.monotonic() + 45
        while "the first targets look settled" not in (directory / "tasks.log").read_text():
            if time.monotonic() >= until or tasks.poll() is not None:
                raise RuntimeError("computer discovery never finished")
            time.sleep(.1)
        command("people", "1", directory)
        time.sleep(6)
        command("hear", request_for(kind) + task + ".", directory)
        if kind == "stop":
            time.sleep(7)
            command("hear", STOP, directory)
        if REPLIES.get(kind):
            time.sleep(10)
            command("hear", REPLIES[kind], directory)
        time.sleep(19 if kind in ("delayed", "empty") else 14)
        for name, proc in pids.running.items():
            if proc.poll() is not None:
                raise RuntimeError(f"{name} exited {proc.returncode}")
    finally:
        pids.stop_all()


def lines(path):
    with path.open() as stream:
        for line in stream:
            yield json.loads(line)


def evidence(directory):
    topics = {"voice/heard", "voice/line", "voice/saying", "call/verdict", "tasks/request",
              "tasks/progress", "act/progress", "tasks/work_told/done"}
    for row in lines(directory / "rec.jsonl"):
        header = row.get("header", {})
        topic = header.get("topic")
        if topic in topics:
            yield header["at_unix_ms"], topic, json.loads(base64.b64decode(row["payload_b64"]))


def check(kind, directory):
    task, result = (CASES | CONTROLS)[kind]
    events = list(evidence(directory))
    actions = list(lines(directory / "trace.jsonl"))
    model_calls = [row["body"] for row in lines(directory / "brain" / "model.asked.jsonl")]
    messages = [call["messages"][-1] for call in model_calls]
    errors = []

    def require(condition, reason):
        if not condition:
            errors.append(reason)

    def topic(name):
        return [(at, message) for at, key, message in events if key == name]

    def dispatched(event):
        return [row for row in actions if row["event"] == event]

    heard = topic("voice/heard")
    said = [x["text"] for _, x in topic("voice/line") if x["by"] == "lamp"]
    first = topic("voice/saying")
    verdicts = {v["line"] for _, v in topic("call/verdict") if v.get("settled") and v.get("called", {}).get("open")}
    requests = topic("tasks/request")
    follow = STOP if kind == "stop" else REPLIES.get(kind)
    expected_input = [request_for(kind) + task + "."] + ([follow] if follow else [])
    require([x["text"] for _, x in heard] == expected_input, "input")
    schema = next((tool["function"]["parameters"] for call in model_calls for tool in call.get("tools", [])
                   if tool["function"]["name"] == "start_agent_task"), {})
    on = schema.get("properties", {}).get("on", {})
    offered = on.get("examples", on.get("enum", []))
    require((destination(kind) in offered) == (kind not in ("unpaired", "unknown")), "computer discovery")
    if kind == "omit":
        require("on" in schema.get("required", []) and {"Desk", "Mac"} <= set(offered), "destination not required")
        require(not requests and not dispatched("new") and not dispatched("reply"), "dispatch without destination")
        require(any(x["role"] == "tool" and json.loads(x["content"]).get("why") == "missing_destination"
                    for x in messages) and said == [ASK_WHERE], "missing clarification")
        return dict(kind=kind, offered=offered, launches=len(dispatched("new")), said=said, errors=errors)
    require(len(requests) == 1, "one request")
    request = requests[0][1] if requests else {}
    require(request.get("cause") in verdicts, "open verdict for request")
    require(request.get("words") == task, "task content")
    require(request.get("on") == destination(kind), "requested computer missing")
    require(("Desk" in offered) == (kind in ("second", "omit")), "other computer discovery")
    status = [x for _, y in topic("tasks/progress") for x in y["tasks"]]
    require(all(x.get("on") == destination(kind) and x.get("cause") == request.get("cause")
                and (x.get("ask") == request.get("id") or (REPLIES.get(kind) and x.get("ask") == "answer-1-1"))
                for x in status), "progress ownership")
    ends = [x for _, x in topic("act/progress") if x["kind"] == "work" and x["what"] == "run"]
    require(len(ends) == 1 and ends[0]["id"] == request.get("id"), "one end of this request")
    tools = [json.loads(x["content"]) for x in messages if x["role"] == "tool"]
    new = dispatched("new")
    accepted = dispatched("accepted")
    closed = dispatched("close")
    blocked = kind in ("unpaired", "asleep", "unknown")
    active = not blocked and kind != "refused"
    require(len(new) == int(not blocked), "launch count")
    target = None
    if new:
        args = new[0]["args"]
        target = args[args.index("--machine") + 1] if "--machine" in args else None
        require(task in " ".join(new[0]["args"]), "task lost on handover")
    replies = dispatched("reply")
    require(len(replies) == int(bool(REPLIES.get(kind))), "reply count")
    for row in new + closed + replies:
        args = row["args"]
        require("--machine" in args and args[args.index("--machine") + 1] == REMOTE, "wrong machine")
    require(len(accepted) == int(active), "acceptance count")
    # The product keeps a finished session open to answer its last word.
    require(len(closed) == int(kind == "stop"), "close count")
    require(bool(first), "no speech")
    ms = first[0][0] - heard[0][0] if first and heard else None
    require(first and heard and first[0][0] >= heard[0][0], "speech predates job")
    last = status[-1] if status else {}
    states = list(dict.fromkeys(x["status"] for x in status))
    if blocked:
        why, words = ("computer_offline", OFFLINE) if kind == "asleep" else ("no_such_computer", ABSENT)
        if kind == "unknown":
            words = NOT_PAIRED
            require(tools and tools[0].get("known_places") == ["Mac"] and
                    tools[0].get("was", {}).get("on") == "Travel Mac", "unknown name or known computers missing")
        require(tools and tools[0].get("why") == why and said == [words], "missing refusal")
        require(ends and ends[0].get("why") == why and not status, "no launch")
    elif kind == "refused":
        require("unsure" in states and said == [WAIT, UNKNOWN], "uncertain handover misreported")
        require(ends and ends[0].get("why") == "new_failed", "missing failed handover")
    else:
        if kind == "delayed":
            require(tools and tools[0].get("state") == "taken" and tools[0].get("begun") is None,
                    "pending job reported as accepted")
        else:
            require(tools and tools[0].get("state") == "started" and tools[0].get("on") == destination(kind),
                    "model missing accepted destination")
        require(first and (said and said[0] == WAIT if kind == "delayed" else
                           accepted and accepted[0]["ms"] <= first[0][0] and said and said[0] == acknowledgement(kind)),
                "wrong or premature acknowledgement")
        if kind in REPLIES:
            question = [at for at, x in topic("voice/line") if x.get("text") == QUESTION]
            require(len(question) == 1 and any(x.get("note") == QUESTION and x.get("asks") == 1
                                              and x["id"] == 1 for x in status), "missing question")
            expected = [acknowledgement(kind), QUESTION]
            if follow:
                require(len(heard) == 2 and question and replies and question[0] < heard[1][0] <= replies[0]["ms"],
                        "reply before asking and hearing")
                if replies:
                    args = replies[0]["args"]
                    require("93a862a0-a22c-460c-8be6-1c59617321af" in args and args[-1] == follow,
                            "wrong agent or changed words")
                require(last.get("status") == "done" and last.get("id") == 2 and last.get("note") == result,
                        "reply lost")
                expected.extend(["I passed that on.", result])
            else:
                require(last.get("id") == 1 and last.get("note") == QUESTION, "silence changed the job")
            require(said == expected, "wrong readback or reply")
            receipts = topic("tasks/work_told/done")
            lines_heard = [at for at, x in topic("voice/line") if x.get("text") in [QUESTION, result]]
            require(len(receipts) == len(lines_heard) == 1 + int(bool(follow)) and all(
                at >= spoken and r.get("status") == "ok" for (at, r), spoken in zip(receipts, lines_heard)),
                "missing or premature receipt")
        elif kind == "stop":
            require(ends and ends[0]["status"] == "stopped" and last.get("status") == "stopped", "job still active")
            require(len(heard) == 2 and closed and closed[0]["ms"] >= heard[1][0], "stop missing")
            require(tools and tools[-1].get("stop") == "stopped" and said == [acknowledgement(kind), STOPPED], "stop reply")
        else:
            require(ends and ends[0].get("status") == "done", "missing successful end")
            require(last.get("status") == "done" and last.get("note") == result, "wrong result")
            require(any(x.get("untold") is not None for x in status) and "untold" not in last, "receipt transition")
            require(any(x["role"] == "user" and result in x["content"] for x in messages), "answer absent from prompt")
            expected = {"empty": ["Okay.", "What you asked for is done. " + result],
                        "summary": ["They are in June."]}.get(kind, [result])
            if kind in ("empty", "summary"):
                checks = [x["content"] for x in messages if "Heard of the lamp" in x["content"]]
                require(len(checks) == 1 and result in checks[0] and expected[0] in checks[0], "missing hearing check")
            require(said == [WAIT if kind == "delayed" else acknowledgement(kind), *expected], "wrong spoken result")
            receipts = topic("tasks/work_told/done")
            require(len(receipts) == 1 and receipts[0][1]["status"] == "ok", "one receipt")
            answers = [at for at, line in topic("voice/line") if line.get("text") == expected[-1]]
            require(receipts and answers and receipts[0][0] >= answers[-1], "receipt without completed answer")
    return dict(kind=kind, offered=offered, on=request.get("on"), launches=len(new), target=target, states=states,
                first_ms=ms, said=said, errors=errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bin", type=Path)
    parser.add_argument("kinds", nargs="*")
    args = parser.parse_args()
    failed = 0
    for kind in args.kinds:
        if kind not in CASES and kind not in CONTROLS:
            parser.error(f"unknown case {kind}")
    for kind in args.kinds or CASES:
        directory = Path(tempfile.mkdtemp(prefix="j", dir=Path.home()))
        print(kind, directory, flush=True)
        try:
            play(args.bin.resolve(), kind, directory)
            report = check(kind, directory)
            print(json.dumps(report), flush=True)
            failed += bool(report["errors"])
        except Exception as error:
            failed += 1
            print(kind, "FAIL", repr(error), flush=True)
    return int(failed > 0)


if __name__ == "__main__":
    sys.exit(main())
