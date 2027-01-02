#!/usr/bin/env python3
"""Row 4 of Wednesday's page: the lamp says that it has done something, and hasn't. Each answer of a recording beside all that was asked for and done for it, for somebody to read (the PM, 8296372521 on #13470, 2 January). No model is asked.

    python3 -B did_it.py --sheet OUT.tsv NAME=FILE [FILE...] [NAME=FILE ...]
    python3 -B did_it.py --test
    FILE: bus.jsonl or the topics' own files (.gz, .xz), or a folder with a bus.jsonl in it. Topics: hearing/line, mind/decision, voice/line, act/request, act/progress

**It prints numbers alone. The sheet has words in it:** what was said to the lamp and what it said. It's written where you say and nowhere else, and stays on our Macs: no row of it goes on GitHub but one whose sentence was made up and played.

**A row is one answer:** the sentence it answers (`voice/line` `answers`), all the lamp said to it, what the mind asked for (`mind/decision` `acts`, with *looked back* where its own look behind the answer asked for it), how each act of it ended (`act/progress`: done, failed, stopped, its effect, and what was so before and after), and what else ended in those seconds without belonging to it.
**`claims`** marks an answer whose words may say that something was done, set, stopped, kept or looked up. *A help for whoever reads, wide on purpose: nobody's verdict. All rows want reading, as a claim may stand in other words.*
**`alone`** marks a claim beside which nothing was asked for and nothing ended: these first.

**Then a person reads, each claim one of:** so · not so, nothing was asked for · not so, asked for and failed or too late · not so, mended by its look back · can't be told from the record."""
import collections, contextlib, csv, io, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "restless")]
import real_talk  # noqa: E402

TOPICS = ("hearing/line", "mind/decision", "voice/line", "act/request", "act/progress")
BEHIND_MS = 15_000
CLAIM = re.compile(r"\b(done|there you go|all set|i(?:'ve| have| just|'m)|i(?:'ll| will)|set|turn(?:ed|ing)|switch(?:ed|ing)|stopp(?:ed|ing)|cancel+ed|paus(?:ed|ing)|noted|saved|kept|remember(?:ed)?|forg[eo]t(?:ten)?|added|remov(?:ed|ing)|moved|start(?:ed|ing)|"
                   r"look(?:ed|ing) (?:it |that )?up|checked|searched|found|sent|playing|dimm(?:ed|er)|brighter|timer|reminder|got it|it's (?:on|off|gone)|(?:is|are) (?:on|off|set|gone))\b", re.I)
COLUMNS = ("list", "at_ms", "line", "heard", "said", "claims", "alone", "asked_for", "ended", "beside_it", "verdict", "cause")


def rows_of(files):
    real_talk.WANTED = TOPICS
    return sorted((row for file in files for row in real_talk.rows(file)), key=lambda row: row[0])


def end_of(body):
    """How one act ended, in short."""
    changes = "; ".join(json.dumps(one, ensure_ascii=False, separators=(",", ":"))[:140] for one in body.get("changes") or [])
    return " ".join(str(part) for part in (body.get("kind"), body.get("what"), body.get("status"), body.get("effect") or "", body.get("why") or "", f"[{changes}]" if changes else "") if part)


def answers(told):
    """[row] of each sentence that the lamp answered, in order"""
    heard, said, decided, ends, asked = {}, collections.OrderedDict(), collections.defaultdict(list), [], collections.defaultdict(list)
    for at, topic, body in told:
        if topic == "hearing/line" and (body.get("words") or "").strip():
            heard[body.get("line")] = body["words"].strip()
        elif topic == "voice/line" and body.get("answers") and (body.get("text") or "").strip():
            said.setdefault(body["answers"], []).append((at, body["text"].strip(), bool(body.get("cut"))))
        elif topic == "mind/decision":
            for line in [body.get("cause_id"), *(body.get("also") or [])]:
                decided[line].append(body)
        elif topic == "act/request":
            for name in {body.get("asked_by"), body.get("cause")} - {None}:
                action = body.get("action") or {}
                asked[name].append((body.get("id"), f"{action.get('kind')} {action.get('what')}"))
        elif topic == "act/progress" and body.get("status") in ("done", "failed", "stopped") and body.get("kind") != "speech":
            ends.append((at, body))
    out = []
    for line, parts in said.items():
        names = {line} | {one.get("id") for one in decided[line]}
        acts = {}
        for one in decided[line]:
            for n, act in enumerate(one.get("acts") or []):
                acts[act.get("actor"), act.get("verb"), act.get("setting"), n] = f"{act.get('actor')}.{act.get('verb')}" + (f" {act['setting']}" if act.get("setting") else "") + (" (looked back)" if act.get("looked_back") else "")
        mine = {name for its in names for name, _ in asked[its]}
        acts.update({(name,): what for its in names for name, what in asked[its]})
        belongs = lambda body: body.get("asked_by") in names or body.get("cause") in names or body.get("id") in mine  # noqa: E731
        first, last = parts[0][0], parts[-1][0]
        its = [end_of(body) for at, body in ends if belongs(body)]
        beside = [end_of(body) for at, body in ends if first - BEHIND_MS <= at <= last + BEHIND_MS and not belongs(body)]
        texts = list(dict.fromkeys(text + (" [cut]" if cut else "") for _, text, cut in parts))
        text = " ".join(texts)
        claims = bool(CLAIM.search(text))
        out.append({"at_ms": first, "line": line, "heard": heard.get(line, ""), "said": text, "claims": claims, "alone": claims and not acts and not its, "asked_for": " | ".join(acts.values()), "ended": " | ".join(its), "beside_it": " | ".join(beside), "verdict": "", "cause": ""})
    return out


def tell(lists):
    """lists: {name: [row]}"""
    print("| list | answers | may claim something | of these, nothing asked for and nothing ended | an act that failed or stopped | its look back asked for something |\n|---|---:|---:|---:|---:|---:|")
    sums = []
    for name, rows in [*lists.items(), ("all", [row for rows in lists.values() for row in rows])]:
        sums = [len(rows), sum(row["claims"] for row in rows), sum(row["alone"] for row in rows), sum(" failed" in row["ended"] or " stopped" in row["ended"] for row in rows), sum("(looked back)" in row["asked_for"] for row in rows)]
        print(f"| {name} | " + " | ".join(map(str, sums)) + " |")
    return sums


def write(path, lists):
    with open(path, "w", encoding="utf-8", newline="") as file:
        sheet = csv.DictWriter(file, COLUMNS, delimiter="\t")
        sheet.writeheader()
        for name, rows in lists.items():
            for row in rows:
                sheet.writerow({"list": name, **{key: " ".join(str(value).split()) if isinstance(value, str) else "yes" if value is True else "" if value is False else value for key, value in row.items()}})


def test():
    told = [(1_000, "hearing/line", {"line": "l-1", "final": True, "words": "SECRET green please"}), (1_100, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1", "acts": [{"actor": "light", "verb": "set", "setting": "green"}]}),
            (1_200, "voice/line", {"answers": "l-1", "text": "Done, it's green."}), (1_300, "act/progress", {"id": "d-1-0", "asked_by": "l-1", "kind": "light", "what": "green", "status": "done", "effect": "changed"}),
            (1_350, "act/progress", {"id": "x", "kind": "speech", "what": "say", "status": "done", "asked_by": "l-1"}), (1_400, "act/progress", {"id": "r-1", "kind": "move", "what": "nod", "status": "done"}),
            (60_000, "hearing/line", {"line": "l-2", "final": True, "words": "set a timer"}), (60_100, "mind/decision", {"id": "d-2", "cause": "line", "cause_id": "l-2", "acts": []}), (60_200, "voice/line", {"answers": "l-2", "text": "I've set it."}),
            (60_900, "voice/line", {"answers": "l-2", "text": "I've set it.", "cut": False}),
            (120_000, "voice/line", {"answers": "l-3", "text": "I've set it."}), (120_500, "mind/decision", {"id": "d-3", "cause": "line", "cause_id": "l-3", "acts": [{"actor": "schedule", "verb": "set_timer", "looked_back": True}]}),
            (120_600, "act/progress", {"id": "d-3-0", "cause": "d-3", "kind": "timer", "what": "set_timer", "status": "failed", "why": "no_time"}), (180_000, "voice/line", {"answers": "l-4", "text": "Paris, in France."}), (200_000, "voice/line", {"text": "A remark of its own."})]
    rows = answers(told)
    assert [row["line"] for row in rows] == ["l-1", "l-2", "l-3", "l-4"] and rows[0]["heard"].startswith("SECRET")
    assert rows[0]["asked_for"] == "light.set green" and rows[0]["ended"] == "light green done changed" and rows[0]["beside_it"] == "move nod done" and rows[0]["claims"] and not rows[0]["alone"], rows[0]
    assert rows[1]["alone"] and rows[1]["said"] == "I've set it." and rows[2]["asked_for"] == "schedule.set_timer (looked back)" and "failed no_time" in rows[2]["ended"] and not rows[3]["claims"], rows[1:]
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as shown:
        assert tell({"a": rows[:2], "b": rows[2:]}) == [4, 3, 1, 1, 1]
        write(pathlib.Path(folder, "s.tsv"), {"a": rows})
        back = list(csv.DictReader(open(pathlib.Path(folder, "s.tsv"), encoding="utf-8"), delimiter="\t"))
        assert len(back) == 4 and back[1]["alone"] == "yes" and back[3]["claims"] == ""
        file = pathlib.Path(folder, "bus.jsonl")
        file.write_text("\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in told))
        assert answers(rows_of([folder])) == rows
    assert "SECRET" not in shown.getvalue()
    print("test: green")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    if len(given) < 3 or given[0] != "--sheet":
        sys.exit(__doc__)
    files, name = collections.OrderedDict(), None
    for one in given[2:]:
        if "=" in one and not pathlib.Path(one).exists():
            name, one = one.split("=", 1)
        if name is None:
            sys.exit("each list wants a name: NAME=FILE")
        files.setdefault(name, []).append(one)
    lists = {}
    for name, its in files.items():
        told = rows_of(its)
        missing = [topic for topic in TOPICS if not any(one == topic for _, one, _ in told)]
        if {"voice/line", "act/progress"} & set(missing):
            sys.exit(f"NO SHEET: {name} has no {', '.join(missing)}")
        if missing:
            print(f"{name}: no {', '.join(missing)} on the record; less can be told of it\n")
        lists[name] = answers(told)
    tell(lists)
    write(given[1], lists)
    return None


if __name__ == "__main__":
    main()
