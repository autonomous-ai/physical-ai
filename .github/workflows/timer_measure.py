"""Aggregate the joined timer scene in CI. Print timings and case numbers only."""
import json
from pathlib import Path
import runpy
import sys


def measure(folder):
    check = runpy.run_path("tools/brain-v3-acceptance/check.py")
    msgs = check["read"](folder / "rec.jsonl")
    cases = json.loads((folder / "cases.json").read_text())
    rows = [line for line in (folder / "check.log").read_text().splitlines() if line.startswith("CASE ")]
    if len(rows) != 13 or len(cases["cases"]) != 13:
        raise ValueError("incomplete recording")
    ids, due = {}, {}
    for m in check["on"](msgs, "schedule/next"):
        for item in m.payload.get("items", []):
            ids.setdefault(item["text"], item["id"])
    for m in check["on"](msgs, "schedule/due"):
        notice = m.payload.get("oldest") or {}
        if notice.get("late_by_ms") is not None:
            due.setdefault(notice["id"], m.at_us - notice["late_by_ms"] * 1000)
    lines = check["lines_of_its_own"](msgs)
    for n, (case, row) in enumerate(zip(cases["cases"], rows), 1):
        name = case["timer"]
        status = row.split()[1]
        if not row.startswith(f"CASE {status} {name}:"):
            raise ValueError("misaligned case")
        told = [m for m in lines if name in m.payload["text"].lower() and check["really_said"](msgs, m)]
        at = due.get(ids.get(name))
        start = voice = None
        if at is not None and len(told) == 1:
            start = check["began_us"](msgs, told[0]) - at
            # A direct announcement publishes its line on Begun, before the next voice/state.
            events = [m.payload["at_us"] for m in check["on"](msgs, "act/progress")
                      if m.payload.get("status") == "started" and m.payload.get("id") == told[0].payload.get("ask")]
            voice = events[0] - at if len(events) == 1 else None
            print("CROSS", cases["seed"], n, len(events), voice, told[0].at_us - at,
                  next((m.at_us - at for m in check["on"](msgs, "voice/state")
                        if m.at_us >= at and m.payload.get("state") == "speaking"), None))
        print("MEASURE", cases["seed"], n, status, "off" if case["off"] else "on",
              int(at is not None), len(told), start, voice)


if __name__ == "__main__":
    measure(Path(sys.argv[1]))
