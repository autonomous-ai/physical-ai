"""Score one D22 block. No transcript, audio or bus identifiers in the report."""
from collections import Counter, defaultdict
import argparse
import json
from pathlib import Path

from lamp_list import cases

KINDS = {"short": "short", "long": "long", "times": "names/numbers",
         "numbers": "names/numbers", "names": "names/numbers",
         "German": "other-words", "Vietnamese": "other-words"}


def inspect(case, row):
    """Join only the speech start and sample ranges of this ask on the lamp clock."""
    events = row["events"]
    starts = sorted(events["act/progress"], key=lambda a: a["at_us"])
    result = {}
    problems = []
    if row.get("line") != "spoken":
        problems.append("reply")
    cut = case["after_stop"]
    if len(starts) != 1 + int(cut) or len({s["id"] for s in starts}) != len(starts):
        return result, problems + ["starts"]
    samples = events["speaker/played"]
    if any(b.get("of") not in {s["id"] for s in starts} and b["to"] > b["from"] for b in samples):
        problems.append("overlap")

    def trace(start, expected):
        blocks = [b for b in samples if b.get("of") == start["id"]]
        ends = [b.get("ended") for b in blocks if b.get("ended")]
        if not ends or set(ends) != {expected}:
            problems.append(expected)
        sounding = [b for b in blocks if b["to"] > b["from"]]
        if not sounding:
            problems.append("no-samples")
            return []
        if sounding[0]["start_us"] != start["at_us"] or sounding[0]["from"] != 0:
            problems.append("head")
        if any(a["to"] != b["from"] for a, b in zip(sounding, sounding[1:])):
            problems.append("sample-range")
        if any(b["to"] < b["from"] or b["end_us"] < b["start_us"] or
               (b["to"] > b["from"] and b["start_us"] == b["end_us"]) for b in blocks):
            problems.append("bad-range")
        if ends and (blocks[-1].get("ended") != expected or
                     blocks[-1]["to"] != sounding[-1]["to"]):
            problems.append("tail")
        return sounding

    start = starts[-1]
    audio = trace(start, "whole")
    if audio:
        first = next((b for b in audio if b["level"] > 0), None)
        if first is None:
            problems.append("silent")
        else:
            first_ms = start["took_ms"] + (first["start_us"] - start["at_us"]) / 1000
            result["first_ms"] = first_ms
            if not 0 <= first_ms <= 1000:
                problems.append("first")
        result["largest_step_ms"] = max([0] + [(b["start_us"] - a["end_us"]) / 1000
                                                for a, b in zip(audio, audio[1:])])
    if cut:
        lead = trace(starts[0], "dropped")
        if row.get("lead") not in ("dropped", "unsaid") or row.get("stop_error") or not row.get("stop_done_ns"):
            problems.append("stop-cue")
        if lead:
            last = lead[-1]["end_us"]
            if row.get("stop_done_ns") and row.get("line_ns"):
                result["next_ask_ms"] = (row["line_ns"] - row["stop_done_ns"]) / 1e6
            if last > start["at_us"]:
                problems.append("resumed")
            heard = [m["word_us"] for m in events["stop/heard"]
                     if m.get("word") in (None, "stop") and starts[0]["at_us"] <= m["word_us"] < start["at_us"]]
            if len(heard) != 1:
                problems.append("stop-evidence")
            else:
                result["last_minus_heard_ms"] = (last - heard[0]) / 1000
    elif events["stop/heard"]:
        problems.append("unexpected-stop")
    return result, problems


def read_reviews(path):
    reviews = {}
    if path.is_file():
        for line in path.read_text().splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            i, voice, wrong, gap, stop = line.split("\t")
            if (i in reviews or voice not in ("phonon", "other", "?") or
                    (not wrong.isdecimal() and wrong != "?") or gap not in ("yes", "no", "?") or
                    stop not in ("yes", "no", "-", "?")):
                raise ValueError(f"Invalid or duplicate review for {i}")
            reviews[i] = voice, wrong, gap, stop
    return reviews


def report(folder):
    meta = json.loads((folder / "run.json").read_text())
    if meta["block"] not in ("core", "more"):
        raise ValueError("Unknown block")
    plan = cases(meta["block"])
    rows = [json.loads(line) for line in (folder / "plays.jsonl").read_text().splitlines()]
    if [r["id"] for r in rows] != [c["id"] for c in plan[:len(rows)]]:
        raise ValueError("Wrong block, duplicate, out of order or missing id")
    reviews = read_reviews(folder / "review.tsv")
    if reviews.keys() - {r["id"] for r in rows}:
        raise ValueError("A review has no corresponding play")
    counts = defaultdict(Counter)
    print(meta["block"], meta["lamp"], meta["build"], len(rows), "attempts of", len(plan))
    for case, row in zip(plan, rows):
        i = case["id"]
        result, faults = inspect(case, row)
        voice, wrong, gap, stop = reviews.get(i, ("?", "?", "?", "?"))
        if voice != "phonon":
            faults.append("provider-" + voice)
        if wrong != "0":
            faults.append("words-" + wrong)
        if gap != "no":
            faults.append("gap-" + gap)
        if case["after_stop"] and stop != "yes":
            faults.append("stop-" + stop)
        kinds = ["all", KINDS[case["kind"]]]
        if case["after_stop"]:
            kinds.append("after-stop")
        if case["kind"] in ("German", "Vietnamese"):
            kinds.append(case["kind"])
        else:
            kinds.append("English")
        for kind in kinds:
            x = counts[kind]
            x["attempted"] += 1
            x["clean"] += int(not faults)
            x["first_ok"] += int(0 <= result.get("first_ms", -1) <= 1000)
            if voice == "phonon" and wrong.isdecimal():
                x["reviewed"] += 1
                x["wrong"] += int(wrong)
                x["words"] += len(case["text"].split())
        print(i, " ".join(f"{k}={v:.1f}" for k, v in result.items()), ",".join(faults) or "clean")
    for kind, x in counts.items():
        print(kind, f"clean {x['clean']}/{x['attempted']}, first {x['first_ok']}/{x['attempted']}, "
              f"reviewed {x['reviewed']}, wrong words {x['wrong']}/{x['words']}")
    for name in ("all", "English"):
        x = counts[name]
        bar = "incomplete"
        if x["reviewed"] == sum(name == "all" or c["kind"] not in ("German", "Vietnamese") for c in plan):
            bar = "pass" if 200 * x["wrong"] <= x["words"] else "miss"
        print(name, "word check", bar)
    return counts


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    report(p.parse_args().folder)
