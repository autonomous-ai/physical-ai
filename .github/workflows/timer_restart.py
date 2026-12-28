"""Report only timing and case indices for the simulated timer restart scene."""
import json
from pathlib import Path
import re
import runpy
import sys


def report(path):
    f = runpy.run_path("tools/brain-v3-acceptance/check.py")
    messages = f["read"](path / "rec.jsonl")
    cases = json.loads((path / "cases.json").read_text())
    rows = [r for r in (path / "check.log").read_text().splitlines() if r.startswith("CASE ")]
    if len(rows) != 6 or len(cases["cases"]) != 6:
        raise ValueError("missing scene results")
    on = lambda topic: f["on"](messages, topic)
    lines = f["lines_of_its_own"](messages)
    nexts = [(m, i) for m in on("schedule/next") for i in m.payload.get("items", [])]
    worlds = [(m, i) for m in on("world/state")
              for i in ((m.payload.get("self") or {}).get("timers") or {}).get("items", [])]
    control = int(sys.argv[2])
    due = {}
    for m in on("schedule/due"):
        i = m.payload.get("oldest") or {}
        if i.get("late_by_ms") is not None:
            due.setdefault(i["id"], (m.at_us, i["late_by_ms"]))
    starts = {m.payload["id"]: m.payload["at_us"] for m in on("act/progress")
              if m.payload.get("status") == "started"}
    epochs = f["lives"](messages, "schedule/next")
    calls = f["asked"](path / "brain/model.asked.jsonl") or f["asked"](path / "model.asked.jsonl")
    for n, (case, row) in enumerate(zip(cases["cases"], rows), 1):
        name = case["timer"]
        if not row.startswith(f"CASE {row.split()[1]} {name}:"):
            raise ValueError("misaligned case")
        ids = {i["id"] for _, i in nexts if i.get("text") == name}
        notice = due.get(next(iter(ids))) if len(ids) == 1 else None
        at = notice[0] - notice[1] * 1000 if notice else None
        heard = [(m, f["really_said"](messages, m).lower()) for m in lines]
        told = [(m, words) for m, words in heard if re.search(r"\b"+re.escape(name)+r"\b", words)
                and not words.startswith("okay")]
        def offset(us):
            return round((us - at) / 1000, 3) if us is not None and at is not None else None
        requests = [offset(r.get("scene_us")) for r in calls
                    if "is due now" in f["request_text"](r)
                    and f'"text":"{name}"' in f["request_text"](r).replace('\\"','"')]
        def changes(records):
            observed = [(offset(m.at_us), i["due_unix_ms"]) for m, i in records if i["id"] in ids]
            moves = [(t, new - prev) for (_, prev), (t, new) in zip(observed, observed[1:]) if new != prev]
            return [len(observed), len(moves), moves[-7:]]
        if case["restarted"] != {"schedule/next": 2 - 2 * control, "mind/decision": 2 - 2 * control}:
            raise ValueError("wrong replay")
        print("RESTART", json.dumps(dict(seed=int(cases["seed"]), n=n, control=control, sched=changes(nexts), world=changes(worlds), seconds=case["seconds"],
              valid=not f["never_begun_again"](messages, case), case=row.split()[1], ids=len(ids),
              notice_ms=notice[1] if notice else None, recovered_ms=offset(epochs[-1][0]) if epochs else None,
              requests=requests, due=at, delay_ms=[offset(f["began_us"](messages,m)) for m,_ in told],
              starts_ms=[offset(starts.get(m.payload.get("ask"))) for m,_ in told],
              whole=[not m.payload.get("cut") and words==m.payload["text"].lower() for m,words in told],
              speaking=[offset(m.at_us) for m in on("voice/state") if at is not None and
                        m.payload.get("state")=="speaking" and at-100000 <= m.at_us <= at+300000][:1]),
              separators=(",",":")))


def control_copy(path):
    import random
    original = runpy.run_path(str(path))["timers_restarted"]
    source = path.read_text()
    start = source.index("def timers_restarted(")
    end = source.index("PROMISES =", start)
    part = source[start:end]
    part = part.replace('"schedule/next": 2, "mind/decision": 2', '"schedule/next": 0, "mind/decision": 0')
    part = part.replace('events += [(when, f"restart {program}") for program in ("pai-schedule", "pai-mind")]', "pass")
    path.write_text(source[:start] + part + source[end:])
    revised = runpy.run_path(str(path))["timers_restarted"]
    for seed in (1, 3, 4):
        events, turns, cases = original(random.Random(seed))
        for case in cases:
            case["restarted"] = {"schedule/next": 0, "mind/decision": 0}
        kept = [e for e in events if not e[1].startswith("restart ")]
        assert len(events) - len(kept) == 4
        assert (kept, turns, cases) == revised(random.Random(seed))


if __name__ == "__main__":
    if sys.argv[1] == "--without-restarts":
        control_copy(Path(sys.argv[2]))
    else:
        report(Path(sys.argv[1]))
