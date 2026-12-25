"""Recheck the downloaded plays from their recorded inputs and outputs without another run.

python3 -I os/tools/brain-v3-acceptance/controls-audit.py DOWNLOADED > controls-touch.csv
python3 -I os/tools/brain-v3-acceptance/controls-audit.py DOWNLOADED --repeats > controls-repeats.csv
"""
import csv
import json
from pathlib import Path
import re
import runpy
import sys


def diagnosis(rows, case):
    # Window around the input, separate from session-wide log maxima.
    start, end = case["at_ms"][0]-1000, case["at_ms"][-1]+3000
    source = "primary" if case["kind"].startswith("button") else "head"
    faults = set()
    gaps = {"controls/state": 0, "body/joint_states": 0}
    previous = {}
    for t, topic, msg in rows:
        if topic == "controls/touch_state" and start-1000 <= t < end:
            faults.update(s["fault"] for s in msg["sources"] if s["source"] == source and s.get("fault"))
        if topic in gaps and start <= t < end:
            gaps[topic] = max(gaps[topic], t-previous.get(topic, t))
            previous[topic] = t
    times = case["at_ms"]
    jitter = max(abs(t-times[0]-ms) for t, (ms, _) in zip(times, case["steps"]))
    return [" ".join(sorted(faults)), *gaps.values(), round(jitter, 1)]


def main(root, repeats=False):
    here = Path(__file__).resolve().parent
    judge = runpy.run_path(str(here / "controls-play.py"))["judge"]
    plan = json.loads((here / "plays.json").read_text())
    kinds = runpy.run_path(str(here / "made-scene.py"))["HANDS"]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["seed", "machine", "kind", "controls", "reaction", "raw_reaction", "events", "behaviours",
                     "head_ms", "ring_ms", "sleep_ms", "max_state_gap_ms", "max_logged_pause_ms", "max_player_gap_ms", "max_reader_wait_ms",
                     "source_faults", "controls_state_gap_ms", "joints_gap_ms", "input_deviation_ms", "findings"])
    first = plan["first_seed"]
    if repeats:
        runs = [(m, seed) for m in plan["repeat_machines"] for seed in plan["repeat_seeds"]]
    else:
        runs = [(n // plan["plays_each"], first+n) for n in range(plan["machines"] * plan["plays_each"])]
    for machine, seed in runs:
        path = root / f"plays-{machine}" / (("r" if repeats else "h") + f"{seed:03d}")
        kind = kinds[(seed - 1) % len(kinds)]
        data = json.loads((path / "cases.json").read_text()) if (path / "cases.json").exists() else {}
        if "errors" not in data:
            writer.writerow([seed, machine, kind, "died", "died", "died", *[""]*13, data.get("died", "missing verdict")])
            continue
        case = data["cases"][0]
        assert data["seed"] == seed and case["kind"] == kind
        assert data.get("repeat", False) == repeats and int(data.get("machine", machine)) == machine
        with (path / "rec.jsonl").open() as lines:
            rows = list(map(json.loads, lines))
        metrics, bad = judge(rows, case)
        if bad != data["errors"]:
            print(f"{seed}: {data['errors']} -> {bad}", file=sys.stderr)
        log = (path / "sim.log").read_text()
        pauses = re.findall(r"loop didn't run for (\d+) ms", log)
        writer.writerow([seed, machine, kind, int(metrics["reader_ok"]), int(not bad), int(not data["errors"]),
                         " ".join(metrics["events"]), " / ".join(metrics["behaviours"]),
                         metrics.get("head_ms"), metrics.get("ring_ms"), metrics.get("sleep_ms"), metrics["gap_ms"],
                         max(map(int, pauses), default=""),
                         max((gap for _, gap in case.get("wake_gaps_ms", [])), default=""),
                         max((wait for _, wait in case.get("reader_wait_ms", [])), default=""),
                         *diagnosis(rows, case), " / ".join(bad)])


if __name__ == "__main__":
    main(Path(sys.argv[1]), "--repeats" in sys.argv[2:])
