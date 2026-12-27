#!/usr/bin/env python3
"""Does the lamp's own light make what it sees any brighter?

    python3 -B page.py RECORDING...      (recordings of the lamp's bus, one JSON object a line, .gz too)

For each time the light was set to another level: the mean light of the eyes' picture (`eyes/light`, 0 to 255) in the three seconds before,
and from the second to the fourth second after. Only while it was dark before its eyes: in more light the camera's exposure makes up for any
change. It prints levels and numbers alone."""
import base64
import collections
import gzip
import json
import statistics
import sys

S = 1_000_000


def rows(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if "eyes/light" not in line and "light/drawn" not in line:
                continue
            try:
                row = json.loads(line)
                body = json.loads(base64.b64decode(row["payload_b64"])) if "payload_b64" in row else row["payload"]
                yield row["header"]["topic"], row["header"]["at_us"], body
            except (ValueError, KeyError, TypeError):
                continue


def changes(path):
    """Each change of level: from, to, and the picture's light before and after."""
    seen, lit = [], []
    for topic, at, body in rows(path):
        if topic == "eyes/light" and isinstance(body.get("luma"), (int, float)):
            seen.append((at, body["luma"], body.get("dark")))
        elif topic == "light/drawn" and "level" in body:
            level = body["level"] if body.get("on") else 0
            if not lit or lit[-1][1] != level:
                lit.append((at, level))
    seen.sort()
    for n in range(1, len(lit)):
        at, level = lit[n]
        until = lit[n + 1][0] if n + 1 < len(lit) else at + 4 * S
        before = [(luma, dark) for t, luma, dark in seen if max(at - 3 * S, lit[n - 1][0]) <= t < at]
        after = [luma for t, luma, _ in seen if at + S <= t < min(at + 4 * S, until)]
        if before and after and before[-1][1]:
            yield lit[n - 1][1], level, statistics.median(luma for luma, _ in before), statistics.median(after)


def main():
    found = collections.defaultdict(list)
    for path in sys.argv[1:] or sys.exit(__doc__):
        for was, now, before, after in changes(path):
            found[was, now].append((before, after))
    print(f"{'level':>7} {'times':>6} {'before':>7} {'after':>7} {'median change':>14} {'least':>7} {'most':>7}")
    for (was, now), pairs in sorted(found.items()):
        by = sorted(after - before for before, after in pairs)
        print(f"{was:>3} > {now} {len(pairs):>6} {statistics.median(b for b, _ in pairs):>7.1f} {statistics.median(a for _, a in pairs):>7.1f}"
              f" {statistics.median(by):>+14.1f} {by[0]:>+7.1f} {by[-1]:>+7.1f}")
    if not found:
        print("no change of level in the dark")


if __name__ == "__main__":
    main()
