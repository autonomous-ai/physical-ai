"""Compare matched waiting remarks. Keep any attempt that dropped the remark too early."""

import base64
import csv
import json
import sys
from pathlib import Path


def waiting(root):
    for f in Path(root).rglob("cases.json"):
        (case,) = json.loads(f.read_text())["cases"]
        if case["mode"] == "waiting":
            yield case["seed"], f.parent


def line_relative_to_quiet(d):
    """Compare recorder times on the same clock, independently of the microphone clock."""
    talking = False
    quiet = exact = None
    with (d / "rec.jsonl").open() as records:
        for line in records:
            if (
                '"topic":"world/state"' not in line
                and '"topic":"voice/line"' not in line
            ):
                continue
            item = json.loads(line)
            if "payload_b64" not in item:
                continue
            payload = json.loads(base64.b64decode(item["payload_b64"]))
            if item["header"]["topic"] == "world/state":
                if talking and not payload.get("someone_talking"):
                    quiet = item["recv_us"]
                talking = payload.get("someone_talking", False)
            elif payload.get("source") == "exact":
                exact = item["recv_us"]
    return round((exact - quiet) / 1000, 1) if exact and quiet else ""


def read(seed, d, original, run):
    for name in ("cases.json", "made.scene"):
        assert (d / name).read_bytes() == (original / name).read_bytes()
    events = [
        json.loads(line)
        for line in (d / "audio.log").read_text().splitlines()
        if line.startswith("{") and line.endswith("}")
    ]

    def rows(topic, test=lambda p: True, after=0):
        return [
            e
            for e in events
            if e["t"] == topic and e["us"] >= after and test(e.get("p", e))
        ]

    def first(topic, test=lambda p: True, after=0):
        return next(iter(rows(topic, test, after)), None)

    start = first("word/start")["us"] - 20_000
    end = first("word/end")["us"] - 20_000

    def ms(e):
        return round((e["us"] - end) / 1000, 1) if e else ""

    assert "listening_to=mic2/over_voice" in (d / "detector.log").read_text()
    (request,) = rows(
        "act/request",
        lambda p: p.get("action", {}).get("kind") == "talk" and "so funny" in str(p),
    )
    talk = request["p"]["id"]
    waits = first("act/turns", lambda p: p["id"] == talk and p["turn"] == "waits")
    given = first("act/turns", lambda p: p["id"] == talk and p["turn"] == "given")
    (answer,) = [e for e in rows("voice/line") if e["us"] < start]
    assert waits["us"] < answer["us"] <= given["us"] < start
    (decision,) = rows("mind/decision", lambda p: p.get("cause_id") == talk)
    (outcome,) = rows("robot/outcome", lambda p: p.get("ask") == talk)
    detected = first("stop/heard", after=start)
    pause = first("call/verdict", lambda p: p.get("kind") == "pause", start)
    maybe = first("gate/hold", lambda p: p.get("why") == "maybe_stop", start)
    ignored = "a stop word heard" in (d / "sim.log").read_text()
    assert detected and bool(pause) == bool(maybe) and ignored != bool(maybe)
    if maybe:
        assert set(maybe["p"]["scopes"]) == {"move", "speak"}
    (sent,) = rows("transcript/sent")
    assert 600_000 <= sent["us"] - end <= 620_000
    (heard,) = rows("hearing/line", lambda p: p.get("words") == "Stop.", start)
    stop = first("call/verdict", lambda p: p.get("kind") == "stop", start)
    hold = first(
        "gate/hold",
        lambda p: p.get("why") == "stop" and p.get("scopes") == ["all"],
        start,
    )
    assert stop and hold and events[-1]["us"] >= end + 10_000_000
    line = first("voice/line", after=start)
    if line:
        assert line["p"]["ask"] in decision["p"]["says"]
    (result,) = [
        v for v in (d / "check.log").read_text().splitlines() if v.startswith("CASE ")
    ]
    passed = result.startswith("CASE ok ")
    assert passed == (
        not line and not first("voice/state", lambda p: p["state"] == "speaking", start)
    )
    return {
        "seed": seed,
        "run": run,
        "recording": f"{d.parent.name}/{d.name}",
        "pending_at_start": outcome["us"] >= start,
        "checker_pass": passed,
        "waits_ms": ms(waits),
        "answer_ms": ms(answer),
        "given_ms": ms(given),
        "word_start_ms": round((start - end) / 1000, 1),
        "detector_ms": ms(detected),
        "call_asks_nothing": ignored,
        "pause_ms": ms(pause),
        "hold_move_speak_ms": ms(maybe),
        "transcript_ms": ms(sent),
        "hearing_line_ms": ms(heard),
        "stop_ms": ms(stop),
        "hold_all_ms": ms(hold),
        "decision_ms": ms(decision),
        "said": decision["p"]["said"],
        "voice_line_ms": ms(line),
        "line_minus_quiet_ms": line_relative_to_quiet(d),
        "outcome_ms": ms(outcome),
        "outcome": outcome["p"]["outcome"],
        "reason": outcome["p"].get("why"),
        "watch_ms": ms(events[-1]),
    }


if __name__ == "__main__":
    old = dict(waiting(sys.argv[1]))
    out = None
    for run, root in enumerate(sys.argv[2:], 1):
        for seed, d in sorted(waiting(root)):
            row = read(seed, d, old[seed], run)
            if out is None:
                out = csv.DictWriter(sys.stdout, fieldnames=row, lineterminator="\n")
                out.writeheader()
            out.writerow(row)
