#!/usr/bin/env python3
"""A call among others: why was nobody asked any more whose the words are? What the bus has of it.

  fell_silent.py RUN...      RUN: a day's bus, sorted, or a folder with bus.jsonl[.gz]

`pai-hear` asks anew with every message of the better reader (`hearing/line` with `since_name`), as long as its last question was answered and a word stands at the name or behind it. On 29 December
nobody was asked for the last 9.7 s of a line, with no reading broken off (broke_off.py). Of every such line, at its last question:

- `not answered`     no `call/pause` came for it: the ear waits for that answer
- `words fell`       at some question before, the words from the name on were fewer than at the question before that: the reader takes words back
- `named again`      the name was surely heard once more in that line, behind the first time: then the ear asks about that call
- `none of these`

Lines last asked 3 s and more before their end stand beside the others: a cause has to be more often in the first. Counts and times, no words. Python 3.12."""
import base64, gzip, json, os, statistics, sys

TOPICS = ("hearing/line", "hearing/turn", "call/pause", "name/heard")
SURE, SILENT_MS = 0.9, 3_000


def rows(run):
    path = run if os.path.isfile(run) else next(os.path.join(run, name) for name in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(os.path.join(run, name)))
    with (gzip.open(path, "rt", errors="replace") if path.endswith(".gz") else open(path, errors="replace")) as stream:
        for text in stream:
            if not any(topic in text for topic in TOPICS):
                continue
            try:
                row = json.loads(text)
                head = row.get("header") or {}
                topic, at = head.get("topic", row.get("t")), head.get("at_unix_ms", row.get("at", row.get("at_unix_ms")))
                body = row.get("b", row.get("payload"))
                if body is None and row.get("payload_b64"):
                    body = json.loads(base64.b64decode(row["payload_b64"]))
            except ValueError:
                continue
            if topic in TOPICS and at is not None and isinstance(body, dict):
                yield at, topic, body


def lines_of(run):
    lines, names = {}, []
    for at, topic, body in rows(run):
        if topic == "name/heard":
            if (body.get("score") or 0) >= SURE:
                names.append((at - (body.get("ago_ms") or 0), body.get("hearing") or at))
            continue
        one = lines.setdefault(body.get("line"), dict(began=at, asked=[], answered=set(), over=None))
        if topic == "hearing/line" and body.get("since_name") and body.get("name_in_line"):
            words = (body.get("words") or "").split()
            one["asked"].append((at, body.get("until_us"), len(words), len(words) - body["name_in_line"]["word"]))
        elif topic == "call/pause":
            one["answered"].add(body.get("until_us"))
        elif topic == "hearing/turn" and body.get("state") == "ended" or topic == "hearing/line" and body.get("final"):
            one["over"] = one["over"] or at
    return {name: one for name, one in lines.items() if one["asked"] and one["over"]}, names


def causes(one, names):
    last_at, until, *_ = one["asked"][-1]
    found = [] if until in one["answered"] else ["not answered"]
    behind = [count for *_, count in one["asked"]]
    if any(later < earlier for earlier, later in zip(behind, behind[1:])):
        found.append("words fell")
    if len({hearing for at, hearing in names if one["began"] <= at <= one["over"]}) > 1:
        found.append("named again")
    return found or ["none of these"]


def main(runs):
    every, sure = [], 0
    for run in runs:
        lines, names = lines_of(run)
        sure += len(names)
        every += [(one["over"] - one["asked"][-1][0], causes(one, names), one) for one in lines.values()]
    silent, soon = ([one for one in every if (one[0] >= SILENT_MS) == side] for side in (True, False))
    print(f"{len(every)} calls among others, {sum(len(one['asked']) for *_, one in every)} questions; {sure} sure hearings of the name in these records\n")
    print(f"| at its last question | last asked {SILENT_MS / 1000:g} s and more before the end | sooner |\n|---|---:|---:|")
    for cause in ("not answered", "words fell", "named again", "none of these"):
        print(f"| {cause} | {sum(cause in found for _, found, _ in silent)} of {len(silent)} | {sum(cause in found for _, found, _ in soon)} of {len(soon)} |")
    for name, of in (("3 s and more", silent), ("sooner", soon)):
        if of:
            print(f"\n{name}: silent for {statistics.median(one[0] for one in of) / 1000:.1f} s in the middle, {max(one[0] for one in of) / 1000:.1f} at the most; words from the name on at the last question {statistics.median(one[2]['asked'][-1][3] for one in of):g} in the middle")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
