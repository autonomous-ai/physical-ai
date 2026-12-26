"""Read bus identities and the actual inputs to the two scripted models."""
import base64
import json
from collections import defaultdict

WATER = "sip-of-water"
CUE = "I have not had a drink since breakfast"


def require(ok, label):
    if not ok:
        raise ValueError(label)


def one(items, label):
    rows = list(items)
    require(len(rows) == 1, f"{label}: expected one, got {len(rows)}")
    return rows[0]


def read(folder):
    topics = defaultdict(list)
    entries = {}
    with (folder / "rec.jsonl").open() as recording:
        start = json.loads(next(recording))["recording"]["recv_us"]
        for line in recording:
            event = json.loads(line)
            if "payload_b64" not in event:
                continue
            name = event["header"]["topic"]
            if name not in ("thought/step", "act/request", "act/turns", "act/progress", "skills/events",
                            "skills/run/done", "skills/holds", "skills/turn/done", "tasks/request", "tasks/progress",
                            "voice/line", "mind/decision", "robot/outcome", "world/state"):
                continue
            data = json.loads(base64.b64decode(event["payload_b64"]))
            if name == "world/state":
                for entry in data.get("happened", {}).get("entries", []):
                    entries[entry["n"]] = entry  # a line can be revised to cut
            else:
                data["_s"] = round((event["recv_us"] - start) / 1e6, 3)
                topics[name].append(data)
    return topics, list(entries.values())


def prompts(folder, name):
    with (folder / "brain" / f"{name}.asked.jsonl").open() as source:
        for line in source:
            call = json.loads(line)
            yield call["scene_us"], "\n".join(m["content"] for m in call["body"]["messages"]
                                             if isinstance(m.get("content"), str))


def task(topics):
    request = one(topics["tasks/request"], "tasks/request")
    step = one((s for s in topics["thought/step"] if any(
        a["kind"] == "task" and a.get("args", {}).get("skill") == "act-it-out" for a in s["actions"])), "task step")
    require(request["id"] == step["id"] + "-0" and request["skill"] == "act-it-out", "wrong task")
    states = {}
    for progress in topics["tasks/progress"]:
        for job in progress["tasks"]:
            if job.get("ask") == request["id"]:
                states.setdefault(job["status"], (job["id"], progress["_s"]))
    require(list(states) == ["started", "done"] and states["started"][0] == states["done"][0], str(states))
    moves = [a for a in topics["act/progress"] if a.get("task") == states["done"][0] and a["status"] == "done"]
    require(len(moves) == len({a["id"] for a in moves}) == 4 and max(a["_s"] for a in moves) <= states["done"][1],
            f"expected four completed moves before task end, got {[a['_s'] for a in moves]} and {states}")
    return dict(request=request["_s"], moves=[m["_s"] for m in moves], states=states)


def water(folder, case, t, entries):
    cut = case.endswith("interrupt")
    outcome = "cut" if cut else "did"
    request = one((a for a in t["act/request"] if a["action"]["kind"] == "skill"), "act/request")
    require(request["action"]["what"] == WATER and request["from"] == "thought", "wrong skill or source")
    steps = [s for s in t["thought/step"] if any(a["kind"] == "skill" for a in s["actions"])]
    if case.startswith("fit"):
        require(not steps and request["cause"].endswith("-fits"), "missing independent fit choice")
    else:
        require(one(steps, "thought/step")["id"] == request["cause"], "wrong step")
    require(t["tasks/progress"] and not t["tasks/request"] and not any(p["tasks"] for p in t["tasks/progress"]),
            "expected an observable idle task list")
    events = [e for e in t["skills/events"] if e["skill"] == WATER]
    require([e["stage"] for e in events] == ["answered", "done"] and events[0]["allowed"], str(events))
    require(one(t["skills/run/done"], "skills/run")["status"] == "ok", "skill refused")
    parent = request["id"]
    child = one((a for a in t["act/turns"] if a.get("cause") == parent and a["kind"] == "talk"
                 and a["turn"] == "given"), "talk turn")["id"]
    voice = one((v for v in t["voice/line"] if v.get("by") == "skill"), "skill voice")
    require(any(d.get("cause_id") == child and voice["ask"] in d.get("says", []) for d in t["mind/decision"]),
            "speech does not belong to that skill")
    said = one((e["said"] for e in entries if "said" in e and e["ref"] == voice["ask"]), "world speech")
    require(said["text"] == voice["text"] and bool(said.get("cut")) == cut, "wrong world speech")
    for ask in (voice["ask"], child, parent):
        terminal = one((a for a in t["act/progress"] if a["id"] == ask and a["status"] != "started"),
                       f"progress {ask}")
        require(terminal["status"] == ("stopped" if cut else "done"), str(terminal))
    ends = []
    for ask, cause in [(child, parent), (parent, request["cause"])]:
        end = one((e for e in t["robot/outcome"] if e["ask"] == ask), f"outcome {ask}")
        require(end["outcome"] == outcome and end.get("cause") == cause, str(end))
        ends.append(end)
    went = one((e["went"] for e in entries if "went" in e and e["ref"] == child), "world outcome")
    require(went["cause"] == parent and went["outcome"] == outcome, str(went))

    require(voice["_s"] <= min(e["_s"] for e in ends), "end before speech")
    thought = list(prompts(folder, "thought"))
    talk = list(prompts(folder, "model"))
    require(any(f"your act: skill {WATER} ({outcome}," in s for _, s in thought), "thought missing end")
    require(any(at >= ends[1]["at_us"] and "what did you just do?" in s and any(voice["text"] in line and "ago, you " in line
                and ("cut short" in line) == cut for line in s.splitlines()) for at, s in talk), "talk missing end")
    heard = [e for e in entries if e.get("heard", {}).get("words") == CUE]
    require(len(heard) == 2, f"expected two cues, got {len(heard)}")
    after = [s for at, s in thought if at >= heard[-1]["at_us"] and "these are your skills" in s and CUE in s]
    offered = [f"- {WATER}:" in s for s in after]
    require(offered and all(value != cut for value in offered), "unexpected offer on repeat cue")
    if cut:
        require(said["ended"] == dict(why="user_interrupted", by="person"), "wrong interruption")
        require(any("Hey Lamp, not now." in s for _, s in talk), "missing refusal")
        require(one(t["skills/turn/done"], "skills/turn")["status"] == "ok", "turn failed")
        require(any('"sip-of-water":"off_until_tomorrow"' in s for _, s in talk), "missing tool result")
        limit = t["skills/holds"][-1]["limits"]["skills"][WATER]
        require(limit["snoozed_until_us"] > heard[-1]["at_us"], "snooze not retained")
    return dict(step=steps[0]["_s"] if steps else None, request=request["_s"], start=events[0]["_s"],
                line=voice["_s"], voice_end=ends[0]["_s"], skill_end=ends[1]["_s"], why=events[-1]["why"],
                offered_again=offered[0], task_requests=len(t["tasks/request"]))


def count(folder, case):
    try:
        topics, entries = read(folder)
        result = task(topics) if case == "task" else water(folder, case, topics, entries)
    except (ValueError, KeyError, IndexError, TypeError, OSError) as error:
        print(f"FAIL {case} {folder}: {error}")
        return 1
    print(f"PASS {case} {folder}", json.dumps(result))
    return 0
