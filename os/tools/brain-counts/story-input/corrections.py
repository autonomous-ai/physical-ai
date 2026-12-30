"""Did the saved writer input keep a word the final transcript corrected?

python3 -IB corrections.py RUN [RUN ...] --day FILE_OR_FOLDER [...]
Use only with scripted plays from one build and their matching day records.
Indices are one-based run, case and utterance positions, never raw IDs.
This measures word substitutions, not intent, the spoken answer or its score.
"""
from collections import Counter
from difflib import SequenceMatcher
from pathlib import Path
import argparse
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from story_input import first_users, hidden, rows, select, tokens


def corrections(script, live, final):
    """Distinct one-for-one revisions at a place confirmed by the script.

    A growing prefix is not a correction. Require the same adjacent word on
    at least one side in all three versions, and an unambiguous contrast.
    """
    for tag, a, b, i, j in SequenceMatcher(None, live, final, autojunk=False).get_opcodes():
        if tag != "replace" or b - a != 1 or j - i != 1:
            continue
        old, new = live[a], final[i]
        if old in script or old in final or new in live:
            continue
        if script.count(new) != 1 or final.count(new) != 1 or live.count(old) != 1:
            continue
        k = script.index(new)
        if (min(a, i, k) and live[a-1] == final[i-1] == script[k-1]) or (
            b < len(live) and j < len(final) and k+1 < len(script)
            and live[b] == final[j] == script[k+1]
        ):
            yield old, new


def outcome(script, versions, asks):
    if any(not words for _, words in versions):
        return "empty_or_withheld"
    if sum(last for last, _ in versions) != 1 or not versions[-1][0]:
        return "unclear_final"
    if len(versions) == 1:
        return "no_live"
    final = versions[-1][1]
    live = [words for _, words in versions[:-1]]
    changes = {pair for words in live for pair in corrections(script, words, final)}
    if not changes:
        return "no_distinct_swap"
    if len(asks) != 1 or not asks[0]:
        return "missing_or_ambiguous_ask"
    reading = asks[0]
    if reading != final and reading not in live:
        return "unmatched_input"
    if any(old in reading and new not in reading for old, new in changes):
        return "earlier"
    if all(new in reading and old not in reading for old, new in changes):
        return "corrected"
    return "unresolved"


def count(cases, heard, lag, asks, *, trace=None):
    parts = {(i, j): part for i, case in enumerate(cases, 1) if not hidden(case)
             for j, part in enumerate(case.get("said") or [], 1)}
    overlaps = {pos: [] for pos in parts}
    uses = Counter()
    for key, h in heard.items():
        start = h["start"] + lag
        end = start + h["duration"] if h["duration"] else h["last"]
        for pos, part in parts.items():
            if start < part["to"] and end > part["from"]:
                overlaps[pos].append(key)
                uses[key] += 1
    for pos, part in parts.items():
        links = overlaps[pos]
        if hidden(part) or not tokens(part.get("words")):
            yield pos, "no_script"
        elif not links:
            yield pos, "no_line"
        elif len(links) != 1 or uses[links[0]] != 1:
            yield pos, "ambiguous_overlap"
        else:
            key = links[0]
            script = tokens(part["words"])
            versions = heard[key]["versions"]
            status = outcome(script, versions, asks.get(key, []))
            if trace and status in ("missing_or_ambiguous_ask", "unmatched_input", "unresolved"):
                trace(key, script, versions, asks.get(key, []))
            yield pos, status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    parser.add_argument("--day", nargs="+", type=Path, required=True)
    parser.add_argument("--trace-open", action="store_true",
                        help="group unresolved corrections by verdict, decision and first request, counts only")
    args = parser.parse_args()
    trace = None
    if args.trace_open:
        from open_inputs import Trace
        trace = Trace(corrections)
    files = sorted({p.resolve() for d in args.day for p in
                    (d.glob("day.*.jsonl*") if d.is_dir() else [d])
                    if p.name.endswith((".jsonl", ".jsonl.gz"))})
    if not files:
        parser.error("no matching day files")
    runs = []
    keys = Counter()
    for run in dict.fromkeys(r.resolve() for r in args.runs):
        bus = rows(run / "bus.jsonl")
        heard, _, lag = select(trace.observe(bus) if trace else bus)
        keys.update(heard.keys())
        runs.append((list(rows(run / "cases.jsonl")), heard, lag))
    asks = first_users(keys, (r for f in files for r in rows(f)), latest_line=True,
                       decision_ids=trace.ids if trace else None)
    for key in keys:
        if keys[key] > 1:
            asks.pop(key, None)
            if trace:
                trace.reused.add(key)
    print("day files", len(files), "reused line IDs", sum(n > 1 for n in keys.values()))
    total = Counter()
    for n, (cases, heard, lag) in enumerate(runs, 1):
        counts = Counter()
        for (i, j), status in count(cases, heard, lag, asks, trace=trace):
            counts[status] += 1
            if not trace and status in ("corrected", "earlier", "unresolved", "unmatched_input"):
                print(n, i, j, status)
        if not trace:
            print("run", n, dict(sorted(counts.items())))
        total.update(counts)
    print("all", sum(total.values()), dict(sorted(total.items())))
    if trace:
        print("runs", len(runs), "with topic", dict(sorted(trace.coverage.items())))
        for group, size in sorted(trace.groups.items()):
            print(size, *group)
        if trace.calls:
            print("open calls: count request decision_rows ids missing_id said_ids whole_ids cut_ids"
                  " voice_rows cut_rows unlinked_rows voiced_ids voiced_round_one_ids model_ids own_rows")
            for group, size in sorted(trace.calls.items()):
                print(size, *group)


if __name__ == "__main__":
    main()
