"""Check complete visits on the simulator clock. The host clock can run ahead under load."""

import json
import sys
import time
from collections import Counter
from pathlib import Path

root = Path(sys.argv[1])
t0 = (root / "night.scene").stat().st_birthtime
last = Counter()
result = {"visits": [], "hours": [], "days": [], "warnings": []}
limits = Counter(
    lines=4, names=4, settled=4, arrivals=1, departures=1, replies=5, due=1, rings=1
)
previous = None
prev_elapsed = 0
idle = 0
while True:
    end = (root / "final.json").exists()
    data = json.loads((root / ("final.json" if end else "current.json")).read_text())
    elapsed = data["elapsed"]
    now = round(int((root / "scene-clock").read_text().split()[1]) / 1000 - t0, 2)
    total = sum((Counter(v) for v in data["visits"].values()), Counter())
    total.pop(
        "late_pending", None
    )  # Wall time may be ahead of the virtual appointment.
    if now == previous:
        idle += 1
    else:
        idle = 0
    if idle == 4:
        print("ALERT no scene advance in 40s", flush=True)
    if (
        elapsed == prev_elapsed
        and not end
        and abs(time.time() - (root / "current.json").stat().st_mtime) > 45
    ):
        print("ALERT monitor stopped", flush=True)
        break
    previous, prev_elapsed = now, elapsed
    if elapsed >= 3600 * len(result["hours"]):
        result["hours"].append([elapsed, now])
    if now >= len(result["visits"]) * 600 + 120:
        v = total - last
        result["visits"].append([elapsed, now, dict(v)])
        if v != limits:
            print(
                "ALERT visit", len(result["visits"]), elapsed, now, dict(v), flush=True
            )
        elif len(result["visits"]) % 6 == 0 or len(result["visits"]) == 1:
            print("visits", len(result["visits"]), elapsed, now, flush=True)
        last = total
    for topic, stats in data["topics"].items():
        for kind in (
            "stale",
            "regressed",
            "nonincreasing",
            "expired",
            "malformed",
            "lost",
            "back",
            "seq_back",
            "meter_errors",
        ):
            code = topic + " " + kind
            if stats.get(kind) and code not in result["warnings"]:
                result["warnings"].append(code)
                print("ALERT", code, stats[kind], flush=True)
    try:
        path = root / "bus/memory/today/latest"
        day = json.loads(path.read_bytes().split(b"\n", 1)[1])["day"]
        if not result["days"] or result["days"][-1][2] != day:
            result["days"].append([elapsed, now, day])
    except (OSError, KeyError, IndexError, ValueError):
        pass
    result.update(
        host_s=elapsed, scene_s=now, remaining=dict(total - last), finished=end
    )
    tmp = root / "counts.tmp"
    tmp.write_text(json.dumps(result))
    tmp.replace(root / "counts.json")
    if end:
        break
    time.sleep(10)
