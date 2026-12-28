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
        print("RESTART", json.dumps(dict(seed=int(cases["seed"]), n=n, seconds=case["seconds"],
              valid=not f["never_begun_again"](messages, case), case=row.split()[1], ids=len(ids),
              notice_ms=notice[1] if notice else None, recovered_ms=offset(epochs[-1][0]) if epochs else None,
              requests=requests, due=at, delay_ms=[offset(f["began_us"](messages,m)) for m,_ in told],
              starts_ms=[offset(starts.get(m.payload.get("ask"))) for m,_ in told],
              whole=[not m.payload.get("cut") and words==m.payload["text"].lower() for m,words in told],
              speaking=[offset(m.at_us) for m in on("voice/state") if at is not None and
                        m.payload.get("state")=="speaking" and at-100000 <= m.at_us <= at+300000][:1]),
              separators=(",",":")))


if __name__ == "__main__":
    report(Path(sys.argv[1]))
