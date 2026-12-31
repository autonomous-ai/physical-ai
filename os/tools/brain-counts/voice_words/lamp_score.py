"""Score one D22 block. No transcript, audio or bus identifiers in the report."""
from collections import Counter, defaultdict
import argparse
import base64
import importlib.util
import json
from pathlib import Path

spec = importlib.util.spec_from_file_location("voice", Path(__file__).resolve().parent.parent / "voice_among_people" / "voice_among_people.py")
voice = importlib.util.module_from_spec(spec)
spec.loader.exec_module(voice)

KINDS = {"short": "short", "long": "long", "times": "names/numbers",
         "numbers": "names/numbers", "names": "names/numbers",
         "German": "other-words", "Vietnamese": "other-words"}


def inspect(row):
    """Join only the speech start and sample ranges of this ask on the lamp clock."""
    events = row["events"]
    starts = events["act/progress"]
    result = {}
    problems = []
    if "lead_ns" in row:
        raise ValueError("Use the matching runner and scorer for an interrupted block")
    if row.get("line") != "spoken":
        problems.append("reply")
    if len(starts) != 1:
        return result, problems + ["starts"]
    start = starts[0]
    samples = events["speaker/played"]
    if any(b.get("of") != start["id"] and b["to"] > b["from"] for b in samples):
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
    return result, problems


def read_reviews(path):
    reviews = {}
    if path.is_file():
        for line in path.read_text().splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            i, voice, wrong, gap = line.split("\t")
            if (i in reviews or voice not in ("phonon", "other", "?") or
                    (not wrong.isdecimal() and wrong != "?") or gap not in ("yes", "no", "?")):
                raise ValueError(f"Invalid or duplicate review for {i}")
            reviews[i] = voice, wrong, gap
    return reviews


def recover_playback(rows, path):
    """Use the same run's bus file for empty playback only. Never match by order or wall time."""
    starts = defaultdict(list)
    blocks = defaultdict(list)
    seen = Counter(a["id"] for row in rows for a in row["events"]["act/progress"])
    wanted = {a["id"] for row in rows if not row["events"]["speaker/played"]
              for a in row["events"]["act/progress"] if seen[a["id"]] == 1}
    if not wanted:
        return
    spans = []
    with voice.opened(path) as source:
        for line in source:
            record = json.loads(line)
            topic = record["header"]["topic"] if "header" in record else record["t"]
            if topic not in ("act/progress", "speaker/played"):
                continue
            body = (json.loads(base64.b64decode(record["payload_b64"], validate=True))
                    if "header" in record else record["b"])
            if topic == "act/progress":
                if (body.get("id") in wanted and body.get("status") == "started" and
                        body.get("kind") == "speech" and body.get("what") == "say"):
                    starts[body["id"]].append({k: body[k] for k in ("id", "at_us", "took_ms")})
            else:
                if body["to"] > body["from"]:
                    spans.append((body.get("of"), body["start_us"], body["end_us"]))
                if body.get("of") in wanted:
                    blocks[body["of"]].append(body)
    for row in rows:
        events = row["events"]
        acts = events["act/progress"]
        if len(acts) != 1 or events["speaker/played"]:
            continue
        key = acts[0]["id"]
        if starts[key] != acts or not blocks[key]:
            continue
        begin = acts[0]["at_us"]
        end = max(b["end_us"] for b in blocks[key])
        if any(other != key and a < end and b > begin for other, a, b in spans):
            continue
        events["speaker/played"] = blocks[key]
        print(row["id"], "playback from bus record")


def report(folder, bus=None):
    from lamp_list import cases
    meta = json.loads((folder / "run.json").read_text())
    if meta["block"] not in ("core", "more"):
        raise ValueError("Unknown block")
    plan = cases(meta["block"])
    rows = [json.loads(line) for line in (folder / "plays.jsonl").read_text().splitlines()]
    if [r["id"] for r in rows] != [c["id"] for c in plan[:len(rows)]]:
        raise ValueError("Wrong block, duplicate, out of order or missing id")
    if bus is not None:
        recover_playback(rows, bus)
    reviews = read_reviews(folder / "review.tsv")
    if reviews.keys() - {r["id"] for r in rows}:
        raise ValueError("A review has no corresponding play")
    counts = defaultdict(Counter)
    print(meta["block"], meta["lamp"], meta["build"], len(rows), "attempts of", len(plan))
    for case, row in zip(plan, rows):
        i = case["id"]
        result, faults = inspect(row)
        voice, wrong, gap = reviews.get(i, ("?", "?", "?"))
        if voice != "phonon":
            faults.append("provider-" + voice)
        if wrong != "0":
            faults.append("words-" + wrong)
        if gap != "no":
            faults.append("gap-" + gap)
        kinds = ["all", KINDS[case["kind"]]]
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
    p.add_argument("--bus", type=Path, help="same run's bus JSONL, plain, .gz or .xz, for missing playback")
    args = p.parse_args()
    report(args.folder, args.bus)
