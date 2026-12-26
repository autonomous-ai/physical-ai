"""Run the whole matrix once. Keep every failure in the denominator."""

import concurrent.futures
import json
import os
import subprocess
import sys
from pathlib import Path

from measure import score

kinds = ["find", "list", "edit", "script", "fail", "stop", "long", "ask", "ends"]
# Every fourth case from the one given, for one of four machines.
part = int(sys.argv[4]) if len(sys.argv) > 4 else None
cases = [(k, i) for i in range(5) for k in kinds]
if part is not None:
    cases = cases[part::4]


def run(spec):
    k, i = spec
    d = root / (k[0] + k[-1] + str(i))
    with d.with_suffix(".log").open("x") as out:
        result = subprocess.run(
            [
                sys.executable,
                "-B",
                str(Path(__file__).with_name("trial.py")),
                binaries,
                d,
                k,
                str(i),
                "--ready",
                "--close-told",
            ],
            stdout=out,
            stderr=out,
        )
    if result.returncode:
        return dict(kind=k, case=i + 1, passed=False, trial_exit=result.returncode)
    return score(d)


if __name__ == "__main__":
    os.umask(0o077)
    binaries = Path(sys.argv[1]).resolve()
    root = Path(sys.argv[2]).resolve()
    root.mkdir()
    with concurrent.futures.ThreadPoolExecutor(max_workers=int(sys.argv[3])) as pool:
        results = []
        for row in pool.map(run, cases):
            print(json.dumps(row), flush=True)
            results.append(row)
        (root / "cases.json").write_text(json.dumps(results, indent=2) + "\n")
