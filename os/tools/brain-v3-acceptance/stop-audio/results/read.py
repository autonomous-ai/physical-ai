"""One row per recording, derived from a directory of unzipped plays-* artifacts."""
import csv
import json
from pathlib import Path
import re
import sys


def recording(path):
    folder = path.parent
    case, = json.loads(path.read_text())["cases"]
    mode = case["mode"]
    events = [json.loads(line) for line in (folder / "audio.log").read_text().splitlines()
              if line.startswith("{") and line.endswith("}")]

    def rows(topic, since=0):
        return [e for e in events if e["t"] == topic and e["us"] >= since]

    def only(topic):
        event, = rows(topic)
        return event

    # Timestamp the trimmed final sample in the last 20 ms microphone block.
    start = only("word/start")["us"] - 20_000
    end = only("word/end")["us"] - 20_000
    assert only("voice/heard")["p"]["text"] == case["request"]["text"]
    assert (case["request"]["speaker"] != case["word"]["speaker"]) == (mode == "other")
    assert not any(e["us"] <= end for e in rows("input/late", start))
    assert events[-1]["us"] >= end + 10_000_000

    def ms(time):
        return round((time - end) / 1000, 1) if time is not None else ""

    def first(topic, test, since=start):
        return next((r["us"] for r in rows(topic, since) if test(r["p"])), None)

    log = (folder / "detector.log").read_text()
    assert "listening_to=mic2/over_voice" in log
    heard = rows("stop/heard")
    assert len(heard) <= 1 and all(e["us"] >= start for e in heard)
    near = re.findall(r"near a stop word: score=([0-9.]+) lamp=moving", log)
    verdicts = [r["p"] for r in rows("call/verdict", start) if r["p"]["kind"] in ("pause", "stop")]
    hold = first("gate/hold", lambda p: p.get("why") == "maybe_stop")
    release = first("gate/hold", lambda p: not p.get("scopes"), hold + 1) if hold else None
    cut = first("act/request", lambda p: p["action"]["kind"] == "stop")
    if heard:
        assert verdicts and verdicts[0].get("unsure") and hold and release
    else:
        assert not verdicts and not hold

    # Only changes of the show itself count. Heartbeats repeat the same pixels.
    changes = []
    still = again = finished = None
    outcome = "active at end"
    if case["act"]:
        began, = [r for r in rows("act/progress") if r["p"].get("what") == case["act"]
                  and r["p"]["status"] == "started"]
        ident = began["p"]["id"]
        done = [r for r in rows("robot/outcome", start) if r["p"]["ask"] == ident]
        prev = None
        for r in rows("light/show"):
            req = r["p"].get("request") or {}
            owns = any(x == ident or str(x).startswith(ident + "-") for x in (req.get("id"), req.get("cause")))
            pixels = req.get("pixels") if owns else None
            if pixels is not None and pixels != prev:
                changes.append(r["us"])
            prev = pixels
        if mode == "dance":
            still = first("body/posture", lambda p: not p["moving"])
            if still:
                again = first("body/posture", lambda p: p["moving"], still + 1)
                if done and again and again >= done[0]["us"]:
                    again = None  # A subsequent movement is not the original dance.
    else:
        began = next(r for r in rows("voice/state") if r["p"]["state"] == "speaking")
        assert end - began["us"] <= 2_000_000
        done = [r for r in rows("robot/outcome", start) if r["p"]["who"] == "voice" and r["p"]["what"] == "say"]
        still = first("voice/state", lambda p: p["state"] == "resting")
        if still:
            again = first("voice/state", lambda p: p["state"] == "speaking", still + 1)
    if done:
        outcome = done[0]["p"]["outcome"]
        finished = done[0]["us"]

    def count(since):
        return sum(since < t < release for t in changes) if changes and release else ""

    result, = [line for line in (folder / "check.log").read_text().splitlines() if line.startswith("CASE ")]
    assert began["us"] < start
    return dict(seed=case["seed"], kind=mode, passed=result.startswith("CASE ok "),
                ask_voice=case["request"]["speaker"], stop_voice=case["word"]["speaker"],
                gain_db=case["word"]["gain_db"], word_end_into_activity_ms=-ms(began["us"]),
                detected_ms=ms(heard[0]["us"]) if heard else "", score=round(heard[0]["p"]["score"], 4) if heard else "",
                near_moving=near[-1] if near and not heard else "",
                verdict="unsure pause" if verdicts else "", stop_request_ms=ms(cut),
                hold_ms=ms(hold), release_ms=ms(release), quiet_or_still_ms=ms(still), resumed_ms=ms(again),
                pixel_changes_in_hold=count(hold), changes_past_1s_in_hold=count(end + 1_000_000),
                next_pixel_ms=ms(next((t for t in changes if release and t >= release), None)),
                outcome=outcome, completed_ms=ms(finished), watched_ms=ms(events[-1]["us"]),
                recording=folder.parent.name + "/" + folder.name)


if __name__ == "__main__":
    records = sorted((recording(path) for path in Path(sys.argv[1]).rglob("cases.json")), key=lambda r: r["seed"])
    assert records and len({r["seed"] for r in records}) == len(records)
    writer = csv.DictWriter(sys.stdout, fieldnames=records[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
