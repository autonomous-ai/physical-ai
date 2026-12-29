#!/usr/bin/env python3
"""Trace the lamp's own remarks from a local bus recording. Print counts only."""
import argparse
import base64
from collections import Counter, defaultdict
from datetime import datetime, timedelta, timezone
import gzip
import json
from pathlib import Path
import re

ZONE = timezone(timedelta(hours=7))
TOPICS = {"act/request", "act/progress", "mind/decision"}
# Output labels from the contract only. Never echo arbitrary reasons or ids.
REASONS = set("""
late voice model_failed superseded already_said on_a_call not_offered unsaid
others_are_talking nobody_it_is_for their_turn the_talks held asked_before
not_now only_marks user_interrupted
""".split())
RETRY = re.compile(r"-again-([1-9][0-9]*)\Z")


def rows(path):
    with path.open("rb") as f:
        compressed = f.read(2) == b"\x1f\x8b"
    with (gzip.open if compressed else open)(path, "rb") as stream:
        for index, line in enumerate(stream, 1):
            try:
                row = json.loads(line)
                if "header" in row:
                    topic = row["header"]["topic"]
                    at = row["header"]["at_unix_ms"]
                elif "t" in row:
                    topic, at = row["t"], row["at"]
                elif (row.get("recording", {}).get("format") == 1 or
                      "topic" in row and ("declaration" in row or "notice" in row)):
                    continue
                else:
                    raise ValueError
                if topic not in TOPICS:
                    continue
                body = (json.loads(base64.b64decode(row["payload_b64"], validate=True))
                        if "header" in row else row["b"])
                if not isinstance(body, dict) or type(at) is not int:
                    raise ValueError
                yield at, topic, body
            except (ValueError, TypeError, KeyError, AttributeError):
                raise ValueError(f"Unreadable record at line {index}") from None


def outcome(events, quiet):
    """One outcome per ask. A child speech line can finish after its parent."""
    if any(began and heard and heard > 0 for _, began, heard, _ in events):
        return "heard"
    if any(status == "done" and began and heard is None for status, began, heard, _ in events):
        return "done, amount unknown"
    reasons = quiet | {why for _, _, _, why in events if why}
    if len(reasons) > 1:
        return "multiple reasons"
    if reasons:
        reason = next(iter(reasons))
        return reason if reason in REASONS else "other reason"
    if any(heard == 0 for _, _, heard, _ in events):
        return "zero heard"
    if any(not began for _, began, _, _ in events):
        return "never began"
    if any(status == "failed" for status, *_ in events):
        return "failed"
    return "stopped, amount unknown" if events else "no end observed"


def count(records, start=0, end=None):
    requests, children, quiet = {}, defaultdict(set), defaultdict(set)
    endings, decisions, assigned = set(), set(), set()
    recorded = set()
    for at, topic, b in records:
        if topic == "act/request":
            recorded.add(b["id"])
            action = b["action"]
            if (b["from"] == "thought" and action["kind"] == "talk"
                    and not action.get("answers") and not b.get("asked_by")):
                key = b["id"]
                requests[key] = min(at, requests.get(key, at))
        elif topic == "mind/decision":
            decisions.add(b["cause_id"])
            for line in b.get("says") or []:
                assigned.add(b["cause_id"])
                children[line].add(b["cause_id"])
            if b.get("quiet"):
                quiet[b["cause_id"]].add(b["quiet"])
        elif topic == "act/progress" and b.get("kind") == "speech":
            if b["status"] in {"done", "stopped", "failed"}:
                endings.add((b["id"], b.get("cause"), b["status"], b.get("began", True),
                             b.get("heard"), b.get("why")))

    # A decision can survive the loss of its request. A numbered cause
    # links evidence to a known original but supplies no request time.
    gaps = {}
    for key in decisions - recorded:
        retry = RETRY.search(key) if isinstance(key, str) else None
        if retry:
            root = key[:retry.start()]
            if root in requests and not RETRY.search(root):
                gaps[key] = root
    linked = requests.keys() | gaps.keys()
    by_ask = defaultdict(set)
    for line, cause, *result in endings:
        candidates = {line, cause} | children[line] | children[cause]
        owners = linked & candidates
        if len(owners) > 1:
            raise ValueError("Conflicting links to speech, counts withheld")
        if owners:
            by_ask[owners.pop()].add(tuple(result))

    # The writer keeps the first id and adds -again-N on a retry (thought/stream.rs).
    # Report every attempt in the window. Follow each original through the rest
    # of the file, even if it was finally spoken outside that window.
    attempts, paths = Counter(), Counter()
    groups = defaultdict(list)
    inside = {key for key, at in requests.items() if start <= at and (end is None or at < end)}
    extra = Counter({
        "attempts with a decision": len(inside & decisions),
        "attempts assigned speech": len(inside & assigned),
        "attempts with a speech end": len(inside & by_ask.keys()),
    })
    for key in requests:
        result = outcome(by_ask[key], quiet[key])
        root = RETRY.sub("", key)
        retry = RETRY.search(key)
        number = int(retry[1]) if retry else 0
        if key in inside:
            attempts[result] += 1
            if retry:
                extra["retry attempts"] += 1
                if root not in requests:
                    extra["original missing from input"] += 1
                elif root not in inside:
                    extra["original outside window"] += 1
        if root in inside:
            groups[root].append((number, result))
    missing = defaultdict(Counter)
    for key, root in gaps.items():
        if root in inside:
            result = outcome(by_ask[key], quiet[key])
            extra["retry request missing, decision linked"] += 1
            extra["missing retry request: " + result] += 1
            missing[root][result] += 1
    for root, attempts_of_one in groups.items():
        ordered = sorted(attempts_of_one)
        first = ordered[0][1]
        later = [result for _, result in ordered[1:]]
        if "heard" in later:
            label = "heard on retry"
        elif missing[root]["heard"]:
            label = "retry request missing, heard evidence"
        elif missing[root]:
            label = "retry request missing, speech unconfirmed"
        else:
            label = "last: " + later[-1] if later else "no retry observed"
        paths[first, label] += 1
        if sum(result == "heard" for _, result in ordered) > 1:
            extra["multiple attempts heard"] += 1
    return attempts, paths, extra


def millis(value):
    when = datetime.fromisoformat(value)
    if when.tzinfo is None:
        when = when.replace(tzinfo=ZONE)
    return int(when.timestamp() * 1000)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--from", dest="start", type=millis, default=0)
    parser.add_argument("--to", type=millis)
    parser.add_argument("files", type=Path, nargs="+")
    args = parser.parse_args()
    if args.to is not None and args.to <= args.start:
        parser.error("--to must follow --from")
    try:
        attempts, paths, extra = count((r for f in args.files for r in rows(f)), args.start, args.to)
    except (ValueError, TypeError, KeyError, AttributeError, OSError, EOFError):
        raise SystemExit("Unreadable or inconsistent input. Counts withheld.") from None
    if not attempts:
        raise SystemExit("No own talk requests found in this window.")
    print("Attempts", sum(attempts.values()))
    for key, n in sorted(attempts.items()):
        print(n, key)
    print("Original requests", sum(paths.values()))
    for (first, later), n in sorted(paths.items()):
        print(n, first, "→", later)
    print("Overlapping checks on attempts and retries")
    for key, n in sorted(extra.items()):
        print(n, key)


if __name__ == "__main__":
    main()
