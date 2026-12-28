"""Score the twelve paired trials. Reject incomplete or failed runs."""

import sys
from pathlib import Path
from statistics import median

KINDS = ("hour", "clock", "daily1", "day", "daily2")
LIMIT_MS = 300


def read_run(log):
    lines = log.splitlines()
    results = [line for line in lines if line.startswith("test result:")]
    # Six continuous workers, 36 workers across restarts, then the parent.
    if len(results) != 43 or any("ok. 1 passed" not in line for line in results):
        raise SystemExit("No successful long_timers test")
    rows = []
    for line in lines:
        if not line.startswith("MEASURE "):
            continue
        _, trial, kind, restart, receive, publish, late = line.split()
        rows.append((int(trial), kind, restart, int(receive), int(publish), int(late)))
    expected = [(n, kind, str(bool(n % 2)).lower()) for n in range(12) for kind in KINDS]
    if [row[:3] for row in rows] != expected:
        raise SystemExit("Missing, duplicate or out-of-order samples")
    return rows


def report(name, rows):
    delays = [row[3] for row in rows]
    passed = sum(0 <= delay <= LIMIT_MS for delay in delays)
    print(f"{name:12} {passed}/{len(rows)}   receipt ms min {min(delays)}, "
          f"median {median(delays)}, max {max(delays)}")


def main(path):
    rows = read_run(Path(path).read_text())
    report("all", rows)
    for kind in KINDS:
        report(kind, [row for row in rows if row[1] == kind])
    for value, label in (("false", "continuous"), ("true", "restarted")):
        report(label, [row for row in rows if row[2] == value])
    for i, label in ((4, "bus publish"), (5, "scheduler late_by_ms")):
        values = [row[i] for row in rows]
        print(f"{label} min {min(values)}, median {median(values)}, max {max(values)}")
    misses = [row for row in rows if not 0 <= row[3] <= LIMIT_MS]
    for row in misses:
        print("MISS", *row)
    return int(bool(misses))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
