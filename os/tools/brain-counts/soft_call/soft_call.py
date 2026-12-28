#!/usr/bin/env python3
"""Trace isolated plays of "Hey Lamp, what time is it?" without printing anyone's words.

soft_call.py RUN                            # soft15 cases.jsonl and optional bus.jsonl
soft_call.py RUN --bus SESSION... --offset-ms 0   # raw recordings, lamp minus play clock
soft_call.py cases.json                         # exported list with said and events per case
soft_call.py RUN --soft FROM:TO ... --control FROM:TO ...  # input intervals, bus clock, Unix ms

RUN is bus.jsonl[.gz], a folder containing it or a pai-bus record. The input
intervals, never recognitions, define the denominator. Use one isolated call per
case. This is a test of a fixed utterance, not a general speech classifier.

base = peak dB above the base microphone's floor during playback (exclude own
voice). line_db = the same source as reported on the line. Neither is the
head microphone's level. first_ms is the first observed turn or line report
relative to playback start, not the acoustic onset. Allow 500 ms to see a
turn after playback, and follow its ID for 20 s or until the next case.
A whole reply means completed playback, not a check of the time it said.
Missing observations cannot prove a particular component failed.
"""
import argparse
import base64
from collections import Counter, defaultdict
import gzip
import json
from pathlib import Path
import re

TOPICS = ("ears/level", "gate/senses", "name/heard", "hearing/turn", "hearing/line",
          "call/verdict", "mind/decision", "voice/line")
QUESTION = ("what time is it", "what is the time")


def normal(words):
    return " ".join(re.findall("[a-z]+", (words or "").lower().replace("’", "'").replace("what's", "what is")))


def question(words):
    # A mistranscribed addressee and a lost question are different observations.
    text = normal(words)
    return any(text == q or text.endswith(" " + q) for q in QUESTION)


def unpack(event):
    if "header" in event:
        head = event["header"]
        topic = head["topic"]
        if topic not in TOPICS:
            return None
        body = event.get("payload")
        if not isinstance(body, dict):
            body = json.loads(base64.b64decode(event["payload_b64"]))
        return head["at_unix_ms"], topic, body
    return event.get("at", event.get("at_mac_ms", event.get("at_unix_ms"))), event["t"], event["b"]


def events(stream, intervals):
    # Keep only the isolated playbacks and their answers, even on a day's file.
    bad = 0
    for text in stream:
        if not any(topic in text for topic in TOPICS):
            continue
        try:
            row = unpack(json.loads(text))
            if row and row[1] in TOPICS and isinstance(row[2], dict):
                if any(a - 2000 <= row[0] < z + 20000 for a, z, _ in intervals):
                    yield row
        except (KeyError, TypeError, ValueError):
            bad += 1
    if bad:
        print("unreadable records:", bad)


def trace(rows, start, end):
    """Measurements use the playback. Match the question, verdict and answer by line."""
    levels, scores, turns = [], [], set()
    lines, verdicts, replies = defaultdict(list), {}, {}
    gate = None
    first = {}
    decisions = {}
    for at, topic, b in rows:
        if topic == "gate/senses" and at <= start:
            gate = b.get("open")
        if topic == "ears/level" and start <= at <= end and not b.get("own_voice"):
            if b.get("floor_db") is not None and b.get("level_db") is not None:
                levels.append(b["level_db"] - b["floor_db"])
        if topic == "name/heard" and start <= at - b.get("ago_ms", 0) <= end:
            scores.append(b["score"])
        line = b.get("line")
        if topic == "hearing/turn" and start <= at <= end + 500 and line and b.get("state") != "ended":
            turns.add(line)
            first.setdefault(line, at)
        if topic == "hearing/line" and line and start <= at:
            if at <= end + 500 or line in turns or line in lines:
                lines[line].append(b)
                first.setdefault(line, at)
        if topic == "call/verdict" and b.get("settled"):
            verdicts[line] = b
        if topic == "mind/decision" and b.get("cause") == "line":
            if b.get("over") in ("cut", "whole"):
                decisions[b["cause_id"]] = b["over"]
            elif b.get("said") is False:
                decisions[b["cause_id"]] = "quiet"
        if topic == "voice/line" and b.get("answers") and b.get("by") == "lamp":
            replies[b["answers"]] = "cut" if b.get("cut") else "whole"

    replies.update(decisions)
    ids = set(lines) | turns
    report = dict(open_at_start={None: "?", True: "yes", False: "no"}[gate],
                  base=f"{max(levels):.1f}" if levels else "?", samples=len(levels),
                  name=f"{max(scores):.2f}" if scores else "-", turns=len(ids))
    # In a reduced export only the completed line may be present.
    if not ids:
        late = {b["line"] for at, t, b in rows if t == "hearing/line" and b.get("final")
                and end < at and b.get("line")}
        if late:
            report.update(late=len(late))
            return "unknown-late-line", report
        return ("gate-closed" if gate is False else "no-turn-observed"), report
    if len(ids) != 1:
        # A call can split into a name and a question. Never borrow the
        # verdict on the name, or pick one of two matching questions.
        questions = [key for key in ids if any(item.get("final") and question(item.get("words"))
                                               for item in lines[key])]
        if len(questions) != 1:
            return "multiple-turns", report
        line = questions[0]
    else:
        line, = ids
    report["first_ms"] = first[line] - start
    finals = [b for b in lines[line] if b.get("final")]
    v = verdicts.get(line)
    address = "?" if v is None else ("lamp" if v["called"]["open"] else "other")
    report.update(address=address, reply=replies.get(line, "?"))
    if not finals:
        return "no-final", report
    last = finals[-1]
    if last.get("opened") in ("typed", "computer", "touch"):
        return "other-input", report
    sound = last.get("sound") or {}
    report.update(line_db=sound.get("over_room_db", "?"), person=last.get("person_sure", "?"),
                  words=len(normal(last.get("words")).split()), first_ok=int(question(finals[0].get("words"))))
    if sound.get("heard_by") in ("nova", "parakeet"):
        report["reader"] = sound["heard_by"]
    if last.get("again") in ("better", "none", "not_read"):
        report["again"] = last["again"]
    if last.get("again") == "coming":
        return "reread-pending", report
    if last.get("words_unknown"):
        return "reader-error", report
    if not normal(last.get("words")):
        return "no-words", report
    words = normal(last["words"])
    report.update(name_read=int("lamp" in words.split()), intact=int(question(words)))
    if not report["intact"]:
        return "changed-words", report
    if address == "?":
        return "no-settled-verdict", report
    if address == "other":
        if v.get("said_to") in ("person", "phone", "self", "pet", "radio", "own", "nobody", "not_known"):
            report["to"] = v["said_to"]
        return "address-rejected", report
    if line not in replies:
        return "no-reply-observed", report
    return replies[line], report


def trials(rows, intervals):
    ordered = sorted(intervals)
    for i, (a, z, group) in enumerate(ordered):
        stop = min(z + 20000, ordered[i + 1][0] if i + 1 < len(ordered) else z + 20000)
        if a >= z or (i and ordered[i - 1][1] >= a):
            raise ValueError("Input intervals must be distinct and isolated")
        yield group, trace([r for r in rows if a - 2000 <= r[0] < stop], a, z)


def cases(stream):
    for case in json.load(stream):
        inputs = case["said"]
        if not any(question(s.get("words")) for s in inputs):
            continue
        if len(inputs) != 1:
            yield "list", ("multiple-inputs", {})
            continue
        play, = inputs
        rows = sorted(((round(t*1000), k, b) for t, k, b in case["events"] if k in TOPICS), key=lambda r:r[0])
        yield from trials(rows, [(round(1000*play["at_s"]), round(1000*play["to_s"]), "list")])


def show(results):
    counts = defaultdict(Counter)
    for group, (status, facts) in results:
        c = counts[group]
        c["plays"] += 1
        c["turn_seen"] += int(bool(facts.get("turns")))
        c["intact"] += facts.get("intact", 0)
        c["addressed"] += int(facts.get("address") == "lamp")
        c["intact+addressed+whole"] += int(status == "whole")
        print(group, c["plays"], status, *(f"{k}={v}" for k,v in facts.items()))
    if not counts:
        raise SystemExit("No known inputs. Supply the playback intervals, including the missed calls.")
    for group, c in counts.items():
        print(group, dict(c))


def interval(s):
    a, z = s.split(":")
    return int(a), int(z)


def packed(path):
    return path if path.exists() else Path(str(path) + ".gz")


def read_stream(path):
    return (gzip.open if path.suffix == ".gz" else open)(path, "rt")


def session_files(paths):
    for path in paths:
        if not path.is_dir():
            yield path
        elif (bus := packed(path / "bus.jsonl")).exists():
            yield bus
        else:
            for topic in TOPICS:
                part = packed(path / (topic.replace("/", "_") + ".jsonl"))
                if part.exists():
                    yield part


def listed_results(path, recordings, offset):
    """Use the runner's actual times. Missing playback, repeats or short gaps invalidate the set."""
    plays, seen, rows = [], set(), []
    with read_stream(path) as stream:
        for text in stream:
            case = json.loads(text)
            key = case.get("id", "")
            match = re.fullmatch(r"soft15-([1-5])-(00|10|20)", key)
            if not match:
                continue
            if key in seen:
                raise SystemExit("Duplicate soft15 case. Use one run.")
            seen.add(key)
            said = case.get("said") or []
            if len(said) != 1 or not said[0].get("from") or not said[0].get("to"):
                raise SystemExit("Missing playback interval for " + key)
            a, z = said[0]["from"], said[0]["to"]
            plays.append((a + offset, z + offset, match[2] + "dB-down", int(match[1])))
            if not recordings:
                for event in case.get("events", []):
                    if event.get("t") in TOPICS and isinstance(event.get("b"), dict):
                        rows.append((event["at"], event["t"], event["b"]))
    if not plays:
        raise SystemExit("No soft15 playbacks found")
    plays.sort()
    intervals = [(a, z, group) for a, z, group, _ in plays]
    if recordings:
        for source in session_files(recordings):
            with read_stream(source) as stream:
                rows.extend(events(stream, intervals))
    rows.sort(key=lambda r: r[0])
    print("topics near plays", dict(Counter(t for _,t,_ in rows)))
    print("recorded", len(plays), "of 15")
    invalid = len(plays) != 15
    for (_, z, _, _), (a, _, _, _) in zip(plays, plays[1:]):
        if a - z < 60000:
            print("short play gap, ms", a - z)
            invalid = True
    if not rows or rows[-1][0] < plays[0][0] or rows[0][0] > plays[-1][1]:
        raise SystemExit("No recording in the playback window")
    def results():
        for (_, _, _, voice), (group, (status, facts)) in zip(plays, trials(rows, intervals)):
            yield group, (status, dict(voice=voice, **facts))
    if invalid:
        raise SystemExit("Incomplete list or short gap. Do not use as a matched comparison.")
    return list(results())


def listed(path, recordings, offset):
    show(listed_results(path, recordings, offset))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    for group in ("soft", "control"):
        parser.add_argument("--" + group, type=interval, action="append", default=[])
    parser.add_argument("--bus", nargs="+", type=Path)
    parser.add_argument("--offset-ms", type=int, default=0, help="recording clock minus playback clock")
    args = parser.parse_args()
    path = args.run
    times = [(a, z, group) for group in ("soft", "control") for a, z in getattr(args, group)]
    if not times and (path.is_dir() or path.name.startswith("cases.jsonl")):
        recordings = args.bus or []
        if path.is_dir():
            path = packed(path / "cases.jsonl")
        if not recordings and packed(path.parent / "bus.jsonl").exists():
            recordings = [path.parent]
        if args.offset_ms and not recordings:
            raise SystemExit("Use --offset-ms only with a separate recording")
        listed(path, recordings, args.offset_ms)
        return
    if path.is_dir():
        path = packed(path / "bus.jsonl")
    with read_stream(path) as stream:
        if times:
            rows = sorted(events(stream, times), key=lambda r:r[0])
            print("topics near plays", dict(Counter(t for _,t,_ in rows)))
            show(trials(rows, times))
        else:
            if not next((line.lstrip().startswith("[") for line in stream if line.strip()), False):
                raise SystemExit("Use a case array or specify --soft START:END for each play in Unix ms.")
            stream.seek(0)
            show(cases(stream))


if __name__ == "__main__":
    main()
