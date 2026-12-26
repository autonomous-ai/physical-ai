"""What the two legs noted, side by side, as Markdown."""
import json
from pathlib import Path
import sys


def load(out, leg):
    try:
        return json.loads((out / f"{leg}-notes.json").read_text())
    except (OSError, ValueError):
        return {}


def state(row):
    if row is None:
        return "–"
    said = row.get("ActiveState", "?")
    if said == "active":
        again = row.get("NRestarts", "0")
        return "up" + (f", {again} restarts" if again not in ("0", "") else "") + (" (7)" if row.get("trial") else "")
    if row.get("ConditionResult") == "no":
        return "not due"
    return f"{said}, {row.get('Result', '?')} {row.get('ExecMainStatus', '')}".strip()


def main(out):
    switch, product = load(out, "switch"), load(out, "product")
    columns = [("before", switch.get("started")), ("switched", switch.get("on it")), ("back", switch.get("back")),
               ("7 as product", product.get("started"))]
    print("| Unit | " + " | ".join(n for n, _ in columns) + " |\n|---|" + "---|" * len(columns))
    every = sorted({u for _, c in columns if c for u in c["units"]})
    for unit in every:
        print(f"| `{unit}` | " + " | ".join(state(c["units"].get(unit)) if c else "no notes" for _, c in columns) + " |")
    print("\n## Steps\n")
    for leg, notes in (("switch", switch), ("product", product)):
        for name, step in notes.items():
            if "exit" in step:
                print(f"- {leg}, {name}: exit {step['exit']} in {step['seconds']} s")
    print("\n## The alarms the lamp knows of\n")
    for name, was in switch.items():
        if "known" in was:
            items = was["known"].get("items")
            knows = ", ".join(str(i.get("text", "?")) + (" (rings)" if i.get("state") == "pending" else "")
                              + ("" if was["looks"].get(str(i["id"])) == 6 else f" ({was['looks'].get(str(i['id']))} of 6 looks)") for i in items) or "none" if isinstance(items, list) else str(was["known"])
            print(f"- {name.removeprefix('alarms, ')}: {knows}" + (f"; refused: {was['refused']}" if was["refused"] else ""),
                  "; in its folder:", ", ".join(was["files"]))
    print("\n## The old voice\n")
    for name, c in columns:
        print(f"- {name}: {'; '.join(c['old_voice']) or 'nowhere' if c else 'no notes'}")
    if columns[1][1] and columns[3][1]:
        a, b = set(columns[1][1]["topics"]), set(columns[3][1]["topics"])
        print("\n## Topics\n\n- with 7 as product, not after the switch:", ", ".join(sorted(b - a)) or "none")
        print("- after the switch, not with 7 as product:", ", ".join(sorted(a - b)) or "none")
    if columns[0][1] and columns[2][1]:
        a, b = columns[0][1]["tree"], columns[2][1]["tree"]
        print("\n## What the way back leaves on the disk\n")
        for path in sorted(set(a) | set(b)):
            if a.get(path) != b.get(path):
                print(f"- `{path}`: {a.get(path, 'not there')} → {b.get(path, 'gone')}")
    print("\n## Why a unit is down (its last lines)\n")
    for name, c in columns:
        for unit, row in (c["units"].items() if c else ()):
            if row.get("ActiveState") != "active" and row.get("ConditionResult") != "no" and row.get("last"):
                print(f"- {name}, `{unit}`: " + " / ".join(line[:220] for line in row["last"][-2:]))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
