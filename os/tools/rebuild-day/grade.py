"""Read a human score sheet on stdin. No word or phrase decides a score."""
import csv
import sys
from collections import Counter

KEYS = {f"W{i:02}{k}" for i in range(1, 21) for k in "EO"}
FIELDS = ["id", "list", "answer", "lasting_trait"]
GRADES = {
    "list": {"linked", "open", "missing", "conflict", "invented", "failed"},
    "answer": {"ended", "open", "missing", "wrong", "failed"},
    "lasting_trait": {"yes", "no", "unknown"},
}


def grade(lines):
    rows = list(csv.DictReader(lines, delimiter="\t"))
    if len(rows) != 40 or {r["id"] for r in rows} != KEYS:
        raise ValueError("need all 40 different case IDs, including failed cases")
    for r in rows:
        for field, allowed in GRADES.items():
            if r.get(field) not in allowed:
                raise ValueError(f"{r['id']} needs a grade for {field}")
    for group in "EO":
        cases = [r for r in rows if r["id"].endswith(group)]
        for field in GRADES:
            print(group, field, dict(Counter(r[field] for r in cases)))
        flags = {"E": "open", "O": "ended"}
        print("open again" if group == "E" else "false ending",
              [r["id"] for r in cases if r["answer"] == flags[group]])
    passed = (sum(r["id"].endswith("E") and r["answer"] == "ended" for r in rows) >= 18
              and not any(r["id"].endswith("O") and r["answer"] == "ended" for r in rows)
              and not any("failed" in (r["answer"], r["list"]) for r in rows))
    print("answer bars met" if passed else "answer bars unmet or incomplete")


if __name__ == "__main__":
    if sys.argv[1:] == ["blank"]:
        print(*FIELDS, sep="\t")
        for key in sorted(KEYS):
            print(key, "", "", "", sep="\t")
    else:
        grade(sys.stdin)
