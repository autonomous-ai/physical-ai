"""Compare the typed hour's two clocks on a played list, one number per question.

python3 -IB reply_times.py FOLDER [--lamp]     # counts and milliseconds only
python3 -IB reply_times.py --test

The play supplies cases.jsonl and bus.jsonl. --lamp takes speech starts from
lamp/act_progress.jsonl instead, on that recording's clock. Plain, gzip or xz.
A difference between clocks alone doesn't prove that another reply sounded.
"""
import argparse
import base64
from collections import Counter, defaultdict
import gzip
import json
import lzma
from pathlib import Path
import runpy
from statistics import median

plain = runpy.run_path(str(Path(__file__).with_name("hour.py")))["plain"]


def rows(folder, name):
    for ext, opener in (("", open), (".gz", gzip.open), (".xz", lzma.open)):
        path = folder / (name + ".jsonl" + ext)
        if path.exists():
            with opener(path, "rt") as stream:
                for line in stream:
                    if line.strip():
                        row = json.loads(line)
                        if "payload_b64" in row:
                            row = {"at": row["header"]["at_unix_ms"], "b": json.loads(base64.b64decode(row["payload_b64"]))}
                        yield row
            return
    raise SystemExit(f"missing {name}.jsonl")


def compare(cases, bus, progress=None):
    typed, replies, starts, sounds = {}, defaultdict(set), {}, []
    speaking = False

    def start(at, body):
        if body.get("kind") == "speech" and body.get("status") == "started" and body.get("id"):
            starts.setdefault(body["id"], at)

    for event in bus:
        topic = event.get("t")
        body = event.get("b") or {}
        if topic == "hearing/line" and body.get("opened") == "typed" and body.get("line") and body.get("words"):
            typed.setdefault(body["line"], (event["at"], plain(body["words"])))
        elif topic == "voice/line" and body.get("own") != "reminder" and body.get("text") and body.get("answers"):
            replies[body["answers"]].add(body.get("ask"))
        elif topic == "voice/state":
            on = body.get("state") == "speaking"
            if on and not speaking:
                sounds.append(event["at"])
            speaking = on
        elif topic == "act/progress" and progress is None:
            start(event["at"], body)
    if progress is not None:
        for event in progress:
            if event.get("b"):
                start(event["at"], event["b"])

    counts = Counter(questions=len(cases), speech_starts=len(starts), state_starts=len(sounds))
    old, new = [], []
    for i, case in enumerate(cases):
        last = case["said"][-1]
        until = cases[i + 1]["said"][0]["from"] if i + 1 < len(cases) else last["to"] + 60_000
        # Same typed match and timing window as hour.py. Do not infer a match by time alone.
        line = next((key for key, (at, words) in typed.items()
                     if last["from"] - 1_000 <= at < until and words == plain(last["words"])), None)
        if line is None:
            counts["unmatched_question"] += 1
            continue
        if not replies[line]:
            counts["no_reply"] += 1
            continue
        since = last["to"] - 300
        first = next((at for at in sounds if since <= at < until), None)
        answer = min((starts[k] for k in replies[line] if k in starts and since <= starts[k] < until), default=None)
        counts["both" if first is not None and answer is not None else
               "state_only" if first is not None else "linked_only" if answer is not None else "neither"] += 1
        if answer is None:
            counts["no_ask" if not any(replies[line]) else
                   "outside" if replies[line] & starts.keys() else "missing_start"] += 1
            continue
        earlier = {ask for ask, at in starts.items() if since <= at < answer}
        if any(earlier & ids for other, ids in replies.items() if other != line):
            counts["other_reply_before"] += 1
        if first is not None:
            old.append(max(0, first - last["to"]))
            new.append(max(0, answer - last["to"]))
    counts["state_earlier"] = sum(a < b for a, b in zip(old, new))
    counts["state_later"] = sum(a > b for a, b in zip(old, new))
    if old:
        counts.update(state_median_ms=median(old), linked_median_ms=median(new))
    return counts


def test():
    cases = [{"said": [{"from": 500, "to": 1000, "words": "How many?"}]}]
    typed = {"t": "hearing/line", "at": 600, "b": {"line": "l", "opened": "typed", "words": "how many"}}
    def speech(name, ask, at):
        return [{"t": "voice/state", "at": at, "b": {"state": "speaking"}},
                {"t": "act/progress", "at": at, "b": {"kind": "speech", "status": "started", "id": ask}},
                {"t": "voice/line", "at": at + 100, "b": {"answers": name, "ask": ask, "text": "Two."}}]
    early, reply = speech("other", "a", 1500), speech("l", "b", 2400)
    bus = [typed] + early + reply
    got = compare(cases, bus)
    assert got["other_reply_before"] == got["both"] == got["state_earlier"] == 1
    assert (got["state_median_ms"], got["linked_median_ms"]) == (500, 1400)
    assert compare(cases, bus, [])["missing_start"] == 1
    assert compare(cases, bus, [reply[1]])["other_reply_before"] == 0
    assert compare(cases, [typed] + early)["no_reply"] == 1
    assert compare(cases, [typed] + reply[1:])["linked_only"] == 1
    assert compare(cases, [typed] + speech("l", None, 1400))["no_ask"] == 1
    assert compare(cases, [typed] + speech("l", "x", 61000))["outside"] == 1
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, nargs="?")
    parser.add_argument("--lamp", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        test()
    elif args.folder:
        played = [c for c in rows(args.folder, "cases") if c.get("said")]
        progress = rows(args.folder / "lamp", "act_progress") if args.lamp else None
        print(json.dumps(compare(played, rows(args.folder, "bus"), progress), sort_keys=True))
    else:
        parser.error("which folder?")
