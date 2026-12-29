#!/usr/bin/env python3
"""Which lines did the sound of the lamp's name call by itself, awake? By line ids alone, no word of anybody's.

sure_lines.py played RUN... : real calls, "Hey Lamp, ..." played to it, whose sound was sure (0.9). A row for each: `run`, `id` of the case, `said`, `line`, `score`, `written`.
sure_lines.py people DAY.bus.jsonl[.gz] : among people, lines that stood as a call by the sound ("name"). A row for each: `line`, `at`, `score`, `written`, `answered`.

`written`: "lamp" stands in some reading of the line, early or last. What the readers wrote is looked at here and never printed.
Writes JSON lines to stdout, and the sums to stderr."""
import bisect, datetime, gzip, json, os, re, sys

SURE = 0.9  # NameHeard::ITS_NAME
CALL = re.compile(r"\W*hey,? lamp\b", re.I)
NAME = re.compile(r"\blamp(ed|s)?\b", re.I)
TOPICS = ("hearing/line", "name/heard", "call/verdict", "voice/saying")


def opened(path):
    if not os.path.exists(path) and os.path.exists(path + ".gz"):
        path += ".gz"
    return gzip.open(path, "rt") if path.endswith(".gz") else open(path)


def lines_of(events):
    """Each line: when it was first told, all that was read of it, and how it was settled."""
    lines = {}
    for at, topic, body in events:
        if topic == "hearing/line":
            line = lines.setdefault(body["line"], dict(at=at, words=[], settled=None, end=at))
            line["words"].append(body.get("words") or "")
            line["end"] = at
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            line = lines[body["line"]]
            line["settled"] = line["settled"] or (at, body["called"].get("open"), body["called"].get("why"))
    return lines


def played(runs):
    for run in runs:
        for row in opened(os.path.join(run, "cases.jsonl")):
            case = json.loads(row)
            events = [(e["at"], e["t"], e["b"]) for e in case.get("events", []) if e["t"] in TOPICS and e.get("b")]
            lines = lines_of(events)
            for n, said in enumerate(case.get("said", [])):
                if not CALL.match(re.sub(r"\[\[.*?\]\]", "", said["words"])):
                    continue
                sounds = [(b.get("score") or 0, at) for at, t, b in events if t == "name/heard" and said["from"] - 300 < at < said["from"] + 3500]
                score, heard = max(sounds, default=(0, 0))
                if score < SURE:
                    continue
                near = {k: x for k, x in lines.items() if x["at"] < said["to"] + 1500 and x["end"] > said["from"]}
                # The line in which the name was heard; with none open at the sound, the next to begin.
                line = min(near, key=lambda k: (not near[k]["at"] - 1500 <= heard <= near[k]["end"], -len(" ".join(near[k]["words"])), near[k]["at"]), default=None)
                yield dict(run=os.path.basename(run.rstrip("/")), id=case["id"], said=n, line=line, score=round(score, 3), written=bool(line and NAME.search(" ".join(near[line]["words"]))))


def people(path):
    events = []
    for row in opened(path):
        if any(topic in row[:200] for topic in TOPICS):
            e = json.loads(row)
            if e.get("t") in TOPICS and e.get("b"):
                events.append((e["at"], e["t"], e["b"]))
    lines, said = lines_of(events), sorted(at for at, t, b in events if t == "voice/saying" and b.get("words"))
    names = [(at, b.get("score") or 0) for at, t, b in events if t == "name/heard"]
    for key, line in lines.items():
        if line["settled"] and line["settled"][1] and line["settled"][2] == "name":
            at = line["settled"][0]
            after = bisect.bisect(said, at - 500)
            score = max((s for t, s in names if line["at"] - 2500 < t < at + 200), default=0)
            yield dict(line=key, at=datetime.datetime.fromtimestamp(line["at"] / 1000).strftime("%H:%M:%S"), score=round(score, 3), written=bool(NAME.search(" ".join(line["words"]))),
                       answered=after < len(said) and said[after] < at + 9000)


if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[1] not in ("played", "people"):
        sys.exit(__doc__)
    rows = list(played(sys.argv[2:]) if sys.argv[1] == "played" else people(sys.argv[2]))
    for row in rows:
        print(json.dumps(row))
    print(f"{len(rows)} rows, the name written in {sum(r['written'] for r in rows)}, without a line {sum(not r['line'] for r in rows)}" + (f", answered {sum(r['answered'] for r in rows)}" if sys.argv[1] == "people" else ""), file=sys.stderr)
