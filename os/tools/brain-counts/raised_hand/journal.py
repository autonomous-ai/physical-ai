"""Read a saved pai-eyes journal on stdin. Print totals for reporting intervals only."""
from collections import Counter
import re
import sys

PREFIX = "pai-eyes: hands: "
REPORT = re.compile(
    r"(\d+) of (\d+) looks searched, (\d+) palms, (\d+) hands; "
    r"gestures said: ([^;]+); NPU failures: ([^;]+); CPU "
)


def groups(field):
    if field != "none":
        for pair in field.split(", "):
            key, n = pair.rsplit(" ", 1)
            yield key, int(n)


def total(lines):
    counts = Counter()
    for line in lines:
        _, prefix, report = line.partition(PREFIX)
        if not prefix:
            continue
        match = REPORT.match(report)
        if not match:
            counts["unreadable"] += 1
            continue
        searched, looks, palms, hands = map(int, match.groups()[:4])
        try:
            if searched > looks or not hands <= palms <= 2 * searched:
                raise ValueError
            raised = sum(n for k, n in groups(match[5]) if k == "raised_hand")
            failures = list(groups(match[6]))
        except ValueError:
            counts["unreadable"] += 1
            continue
        counts.update(reports=1, looks=looks, searched=searched, palms=palms,
                      hands=hands, raised=raised)
        # hands_look::search keeps at most two palms per look. A sum of
        # two might be two in one look or one in each of two looks.
        for label, n in (("palm", palms), ("hand", hands)):
            counts["searches without " + label + " min"] += max(0, searched - n)
            counts["searches without " + label + " max"] += searched - (n + 1) // 2
        for key, n in failures:
            op, _, reason = key.partition(" ")
            if op not in ("palm", "hand"):
                op = "other"
            if reason not in ("out of time", "breaker open", "rate", "busy", "private",
                              "withdrawn", "failed"):
                reason = "other"
            counts[op + " " + reason] += n
    return counts


if __name__ == "__main__":
    result = total(sys.stdin)
    if not result["reports"]:
        sys.exit("no readable pai-eyes hand reports")
    for key, value in result.items():
        print(key, value)
    if result["unreadable"]:
        sys.exit("incomplete totals")
