"""Summarize a complete, invented time_spoken_recall_over_bus run on stdin.

Use only the release pai_memory unit test from lampos-arm64-tests. It creates
its own empty scratch directory and 9,600 synthetic exchanges. Give it the
installed semantic model directory via PAI_MEMORY_SEMANTIC_MODEL and run it
with --ignored --nocapture time_spoken_recall_over_bus. Pipe both outputs here.
No live database, logs or service sockets are inputs.

Client call to reply, without cancellation, to measure the tail. Report where
the 350 ms per-call and 400 ms overall limits in pai-mind would have fallen.
This does not measure the caller's scheduling time or task handoff.
"""
import math
import statistics
import sys


def read(lines):
    groups, vectors = {}, {}
    passed = False
    for line in lines:
        if line.startswith("VECTOR96 "):
            _, case, run, wait = line.split()
            vectors.setdefault((case, run), []).append(int(wait))
        if line.startswith("BUS96 "):
            _, case, run, phase, _, elapsed, _, _, digest = line.split()
            row = groups.setdefault((case, run), {})
            if int(phase) in row:
                raise ValueError("duplicate measurement")
            row[int(phase)] = int(elapsed), digest
        if line.startswith("test result: ok. 1 passed; 0 failed;"):
            passed = True
    keys = {(c, str(i)) for c in ("topic", "wide", "miss") for i in range(11)}
    if not passed or groups.keys() != keys or vectors.keys() != keys:
        raise ValueError("missing test result or incomplete run")
    for key, row in groups.items():
        if set(row) != {0, 1, 2} or len(vectors[key]) not in (1, 2):
            raise ValueError("missing timing")
        used = len(vectors[key]) == 2
        if row[2][1] != row[int(used)][1]:
            raise ValueError("neither expected result nor valid fallback")
        yield row[0][0], row[1][0], row[2][0], used


def report(samples):
    def times(label, values):
        p90 = sorted(values)[math.ceil(0.9 * len(values)) - 1]
        print(label, "ms first, median, p90, max",
              *(round(v / 1000, 2) for v in
                [values[0], statistics.median(values), p90, max(values)]))
    times("two asks", [a + b for a, b, _, _ in samples])
    times("one ask", [c for _, _, c, _ in samples])
    print("of", len(samples), "word replies previously in time",
          sum(a < 350000 for a, _, _, _ in samples))
    print("meaning in time before, after",
          sum(max(a, b) < 350000 and a + b < 400000 for a, b, _, _ in samples),
          sum(ready and c < 350000 for _, _, c, ready in samples))
    print("one ask >=350ms, >=400ms, lost a timely first reply",
          sum(c >= 350000 for _, _, c, _ in samples),
          sum(c >= 400000 for _, _, c, _ in samples),
          sum(a < 350000 <= c for a, _, c, _ in samples))


if __name__ == "__main__":
    report(list(read(sys.stdin)))
