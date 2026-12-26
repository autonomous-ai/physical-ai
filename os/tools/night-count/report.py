"""Format a single #12992 table, reading only the numerical observations."""

import json
import sys
from collections import Counter
from pathlib import Path

root = Path(sys.argv[1])


def read(name):
    return json.loads((root / (name + ".json")).read_text())


end = read("final" if (root / "final.json").exists() else "current")
times = [read("h" + str(i)) for i in range(9) if (root / f"h{i}.json").is_file()]
visits = read("counts")
steps = Counter()
for _, _, v in visits["visits"]:
    steps.update(v)
print(
    "Elapsed (s)",
    end["elapsed"],
    "from",
    end["started"],
    "on the host,",
    visits["scene_s"],
    "in the scene.",
)
print(
    len(visits["visits"]),
    "full windows.",
    dict(steps),
    "Other counts",
    visits["remaining"],
)
print("Servo", end["servo"], "end state", end["lamp"], end["scene"], end["pipe"])
print()
print(
    "|Topic or process|Total|By hour, first to last|Max gap s|Same|Seq rejected / lost / clock back|Old|"
)
print("|---|---:|---|---:|---:|---|---:|")


def row(*cols):
    print("|" + "|".join(map(str, cols)) + "|")


# Use the last hourly boundary, not the few extra seconds while the scene exits.
window = times[-1]
for topic, s in window["topics"].items():
    hourly = [t["topics"][topic]["n"] for t in times]
    diffs = [b - a for a, b in zip(hourly, hourly[1:])]
    gap = "–" if s["n"] < 2 else "%.3f" % (s["gap_ms"] / 1000)
    order = " / ".join(str(s.get(k, 0)) for k in ["nonincreasing", "lost", "back"])
    old = "–"
    if topic in ("call/verdict", "hearing/line") and s.get("matched"):
        old = str(s.get("stale", 0)) + "/" + str(s["matched"])
    row(
        "`" + topic + "`",
        sum(diffs),
        " ".join(map(str, diffs)),
        gap,
        s.get("same", 0),
        order,
        old,
    )
row(
    "**Process**",
    "**Peak MiB**",
    "**RSS MiB at start and each hour**",
    "",
    "",
    "**Cumulative restarts by sample**",
    "",
)
for name, peak in window["peak_kib"].items():
    rss = " ".join(
        "%.1f" % (t["rss_kib"][name] / 1024) if name in t["rss_kib"] else "–"
        for t in times
    )
    changes = " ".join(str(t["restarts"].get(name, 0)) for t in times)
    row(name, "%.1f" % (peak / 1024), rss, "", "", changes, "")
print()
for name in (
    "expired",
    "malformed",
    "seq_back",
    "meter_errors",
    "regressed",
    "changed",
    "settles",
    "matched",
    "publisher_change",
):
    print(name, {k: s[name] for k, s in end["topics"].items() if s.get(name)})
