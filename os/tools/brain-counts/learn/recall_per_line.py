"""Count a run from the two ends of recall. Print numbers alone, no lines or words.

python3 -I recall_per_line.py RUN/bus.jsonl RUN/journal.txt

Use the same window and one boot. A private service receipt has no question
id. It can count traffic by caller, never identify a question. The mind's
journal can group completed searches by line. A search that failed on its
first leg need not have a journal line. A deliberate recall may use the
same line id. Counts of replacement drafts are separate from searches.
"""

import argparse
import collections
import json
import re


def count(bus, journal):
    out = collections.Counter()
    questions = set()
    for line in bus:
        try:
            row = json.loads(line)
            topic, body = row["t"], row["b"]
            if not isinstance(body, dict):
                out["no_body"] += 1
                continue
        except (ValueError, KeyError, TypeError):
            out["unreadable"] += 1
            continue
        if topic == "voice/line" and body.get("source") == "reply" and body.get("answers"):
            questions.add(body["answers"])
        elif topic == "hearing/line":
            if body.get("final"):
                out["final_readings"] += 1
            elif body.get("until_us") is not None:
                out["pause_readings"] += 1
            else:
                out["ongoing_readings"] += 1
        elif topic == "memory/recall/done":
            out["receipts"] += 1
            caller = body.get("unit")
            if caller == "pai-mind.service":
                out["mind_receipts"] += 1
            elif caller:
                out["other_receipts"] += 1
            else:
                out["unknown_caller"] += 1
            if body.get("status") != "ok":
                out["non_ok"] += 1
    found = collections.Counter()
    for line in journal:
        match = re.search(r"memory for (\S+): (?:by words |one request after )", line)
        if match:
            found[match[1]] += 1
        if "the talk begun beside the question is thrown away:" in line:
            out["dropped_drafts"] += 1
            if "thrown away: said_on" in line:
                out["continued_speaking"] += 1
        if "reused the line's recall" in line:
            out["reused"] += 1
    out["questions_answered"] = len(questions)
    out["searches_on_answered_lines"] = sum(found[q] for q in questions)
    out["searches_on_other_ids"] = sum(found.values()) - out["searches_on_answered_lines"]
    out["answers_without_journal_match"] = sum(not found[q] for q in questions)
    out["repeated_on_answered_lines"] = sum(max(0, found[q] - 1) for q in questions)
    return dict(out)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus")
    parser.add_argument("journal")
    args = parser.parse_args()
    with open(args.bus, errors="replace") as bus, open(args.journal, errors="replace") as journal:
        print(json.dumps(count(bus, journal), sort_keys=True))
