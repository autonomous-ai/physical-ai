#!/usr/bin/env python3
"""awake_misses.py k2-namelook72 t1228-soft15 [--scores SESSION]

Print anonymous observations for single calls only. Windows match hear-m2's
called.py. Also show the score by hearing time when ago_ms is available,
using moving.py's window. With --scores use name_heard.jsonl[.gz] from the
at-rest session for the second score and at-rest totals (moving.py clocks
and rounding). These can differ. Check the at-rest distribution
against the original session before identifying the seven sound misses.
Only one new line per play can be credited. Report answers beside an
empty rejected line separately. Leave ambiguous splits unattributed.
"""
import argparse
import base64
import json
import re
from collections import defaultdict
from pathlib import Path

from soft_call import normal, packed, question, read_stream


def reading(body, soft):
    if body.get("words_unknown"):
        return "unknown"
    words = normal(body.get("words"))
    if not words:
        return "empty"
    name = "Y" if "lamp" in words.split() else "N"
    return name + ("/Q" if question(words) else "/-") if soft else name


def detail(line, lines, rows, soft):
    # The first text can be provisional. The last must be a completed read.
    first = next((b for b in lines if b.get("words")), lines[0])
    last = next((b for b in reversed(lines) if b.get("final")), None)
    final = "no-final" if last is None else reading(last, soft)
    if last and last.get("again") == "coming":
        final = "pending"
    votes, decisions, shared = [], [], False
    for _, topic, b in rows:
        if topic == "call/verdict" and b.get("line") == line and b.get("settled"):
            vote = {True: "Y", False: "N"}.get((b.get("called") or {}).get("open"), "?")
            if not votes or votes[-1] != vote:
                votes.append(vote)
        if topic == "mind/decision" and line in (b.get("also") or []):
            shared = True
        if topic == "mind/decision" and b.get("cause_id") == line and b.get("cause", "line") == "line":
            if b.get("said"):
                decisions.append(b["over"] if b.get("over") in ("whole", "cut") else "said")
            elif b.get("acts"):
                decisions.append("acted")
            else:
                decisions.append("no_words" if b.get("quiet") == "no_words" else "silent")
    if shared:
        decisions.append("also")
    answered = any(d in ("said", "cut", "whole", "acted") for d in decisions)
    return (reading(first, soft) + ">" + final, ">".join(votes) or "?",
            "+".join(decisions) or "?", answered)


def name_reports(path):
    """Read detector reports without any microphone samples."""
    with read_stream(packed(path / "name_heard.jsonl") if path.is_dir() else path) as stream:
        for text in stream:
            row = json.loads(text)
            # pai-bus writes a declaration before messages and on redeclaration.
            if "topic" in row and "declaration" in row and "header" not in row:
                continue
            if "notice" in row or "recording" in row:
                continue
            header = row["header"]
            b = json.loads(base64.b64decode(row["payload_b64"]))
            yield header, b


def detector(path):
    """The same detector timestamps as hear/after/moving.py."""
    return [(h["at_unix_ms"] + (b["hearing"] - h["at_us"]) / 1000, b["score"])
            for h, b in name_reports(path)]


def playback(case):
    play, = case["said"]
    start, end = play["from"], play["to"]
    if not start or end <= start:
        raise ValueError("Invalid playback interval")
    rows = sorted(((e["at"], e["t"], e["b"]) for e in case["events"]
                   if isinstance(e.get("b"), dict)), key=lambda r: r[0])
    lines = defaultdict(list)
    old, scores, heard = set(), [], []
    for at, topic, b in rows:
        if topic == "name/heard" and b.get("score") is not None:
            if start - 300 <= at <= start + 3500:
                scores.append(float(b["score"]))
            if b.get("ago_ms") is not None and start - 300 <= at - b["ago_ms"] <= start + 2600:
                heard.append(float(b["score"]))
        line = b.get("line")
        if not line or topic != "hearing/line":
            continue
        # As in called.py, noise can open the turn before playback. Only
        # words already present put this line in the previous conversation.
        if at <= start - 300:
            if b.get("words"):
                old.add(line)
        elif line not in old and (at < end + 6000 or line in lines):
            lines[line].append(b)
    return start, rows, lines, scores, heard


def trace(case, points=None):
    start, rows, lines, scores, heard = playback(case)
    if points is not None:
        heard = [round(score, 2) for at, score in points if start - 300 <= at <= start + 2600]
    parts = [detail(k, seq, rows, case["id"].startswith("soft15-")) for k, seq in lines.items()]
    return max(scores, default=None), max(heard, default=None), parts


def load(paths, points=None):
    groups = defaultdict(dict)
    for path in paths:
        with read_stream(packed(path / "cases.jsonl") if path.is_dir() else path) as stream:
            for text in stream:
                c = json.loads(text)
                key = c.get("id", "")
                match = re.fullmatch(r"st-(?:sam|dan|kar)-[1-8]|soft15-[1-5]-(00|10|20)", key)
                if not match:
                    continue
                group = groups[match[1] or "rest"]
                if key in group:
                    raise ValueError("Duplicate playback " + key)
                group[key] = trace(c, points if not match[1] else None)
    if ("rest" in groups and len(groups["rest"]) != 24) or not groups:
        raise ValueError("Expected all 24 single calls at rest or soft15")
    if groups.keys() - {"rest"} and any(len(groups[g]) != 5 for g in ("00", "10", "20")):
        raise ValueError("Incomplete soft15")
    return groups


def credited(parts):
    """Preserve the single-line count and expose recoveries from empty, rejected turns."""
    if len(parts) == 1:
        return parts[0][-1]
    # No credit across two readings, pending finals or a second decision.
    candidates = [p for p in parts if p != ("empty>empty", "N", "?", False)]
    if len(candidates) != 1:
        return False
    reading_pair, vote, _, answered = candidates[0]
    return answered and vote == "Y" and reading_pair.split(">")[-1].startswith(("Y", "N"))


def show(groups, session=False):
    print("play score(arrival/hearing) first>final (Y=name Q=time question) settled decision")
    print("- no score, ? no record, | split, also shared decision (not credited)")
    for group, plays in sorted(groups.items()):
        index = int(session and group == "rest")
        if index:
            print("rest totals by original detector time")
            print("score>=.5 by arrival", sum((v[0] or 0) >= .5 for v in plays.values()),
                  "arrival only", sum((v[0] or 0) >= .5 > (v[1] or 0) for v in plays.values()))
        detected = answered = split = missing = beside_empty = 0
        for key, (score, heard, parts) in sorted(plays.items()):
            detected += (plays[key][index] or 0) >= .5
            credit = credited(parts)
            answered += credit
            beside_empty += len(parts) > 1 and credit
            split += len(parts) > 1
            missing += not parts
            levels = "/".join("-" if n is None else str(round(n, 4)) for n in (score, heard))
            print(key, levels, " | ".join(" ".join(p[:3]) for p in parts) or "no-line")
        print(group, "plays", len(plays), "score>=.5", detected, "said/acted", answered,
              "split", split, "credited beside empty", beside_empty, "no-line", missing)
        if group == "rest":
            for voice in ("sam", "dan", "kar"):
                subset = [p for k, p in plays.items() if k.startswith(f"st-{voice}-")]
                misses = [p[2] for p in subset if (p[index] or 0) < .5]
                print(voice, "below .5 or absent", len(misses), "of which said/acted",
                      sum(credited(parts) for parts in misses))
        if not any(p[index] is not None for p in plays.values()):
            print("No name scores observed. Verify topic coverage before counting misses.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    parser.add_argument("--scores", type=Path)
    args = parser.parse_args()
    points = detector(args.scores) if args.scores else None
    show(load(args.runs, points), session=points is not None)
