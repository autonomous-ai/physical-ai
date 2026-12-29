#!/usr/bin/env python3
"""Asked to be quiet for a while, and told that it's over: is the wish kept, does it end by their word, and does the lamp ask behind it whether it was meant? On a lamp, by voice.

    python3 -B quiet_until.py --list > quiet-until-list.json       for night-run.py: 6 cases, some 7 minutes. It leaves no wish behind if it goes right
    python3 -B quiet_until.py RUN_FOLDER JOURNAL RECORD            cases.jsonl(.gz) and bus.jsonl(.gz) · pai-mind's journal as text · memory's folder with day.*.jsonl
    python3 -B quiet_until.py --test

On the evening of 28 December the lamp took back "until I'm off the phone" by itself, as its question whether anybody had asked for that had no answer, and asked "was that for
me, from now on?" ten seconds after "you can talk again". Both are mended in c3f5b7c908 (8d78b1e308, ebaf356d28). **Bars, set before the play:**
- kept: of 5 wishes 5, and none taken back by itself
- over: with their word, 5 of 5
- **asked behind it whether it was meant: never**
- between, somebody asks the time (`stands`): it's answered, and the wish isn't ended by that
JOURNAL is read for four of the program's own lines, with a line's id and no word. RECORD for which functions the talk called for that line. What has no trace is printed as such.
**In writing (`pai-mind type`):** the page of `asked_for.rs` says that a typed wish isn't asked about, as nothing can be misheard. By the code it is: a typed line comes on `hearing/line` as
any other. JOURNAL says which: "a wish it kept:" stands there or it doesn't, and where it doesn't the table says "kept, and not asked about". Then only "kept" and "over" were shown."""
import gzip
import json
import os
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
from with_me import rows as record_rows  # noqa: E402

CASES = [
    ("ends", ["Hey Lamp, don't talk to me until I'm off the phone.", "Hey Lamp, you can talk again."]),
    ("ends", ["Hey Lamp, please keep quiet while I'm in this meeting.", "Hey Lamp, the meeting is over, you may talk now."]),
    ("ends", ["Hey Lamp, no talking until I've finished this page.", "Hey Lamp, I'm done, you can speak again."]),
    ("ends", ["Hey Lamp, stay quiet while the baby sleeps.", "Hey Lamp, the baby is awake, so you don't have to be quiet any more."]),
    ("stands", ["Hey Lamp, don't say anything by yourself until I'm back from lunch.", "Hey Lamp, what time is it?"]),
    ("is ended", ["Hey Lamp, I'm back from lunch, you can talk to me again."]),
]


def the_list():
    voices = ("Samantha", "Daniel")
    return [{"id": f"until-{n}", "row": "Asked to be quiet for a while", "kind": kind, "say": [[0.3 if at == 0 else 14, words] for at, words in enumerate(says)],
             "want": "kept, and over with their word; nothing asked behind it", "voices": [voices[n % 2]] * len(says), "max": 45, "quiet": 40, "begin": 12} for n, (kind, says) in enumerate(CASES, 1)]


def rows(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        for one in file:
            try:
                yield json.loads(one)
            except ValueError:
                continue


def as_typed(cases):
    """A list given in writing has no `said`, as nothing was played: a part began where its line came. (`events` of each case, with `hearing/line` among them.)"""
    for case in cases:
        if not case.get("said"):
            came = {}
            for one in case.get("events") or []:
                if one.get("t") == "hearing/line" and (one.get("b") or {}).get("opened") == "typed":
                    came.setdefault(one["b"].get("line"), one["at"])
            case = {**case, "said": [{"from": at, "to": at} for at in sorted(came.values())]}
        if case["said"]:
            yield case


def score(cases, bus, journal, record):
    cases = [case for case in as_typed(cases) if case["id"].startswith("until-")]
    lines, late = [], []
    for row in bus:
        body = row.get("b") or {}
        if row["t"] == "hearing/line" and body.get("words") and body.get("line") not in [one[1] for one in lines]:
            lines.append((row["at"], body["line"]))
        elif row["t"] in ("act/request", "act/progress") and str(body.get("id", "")).startswith("meant-"):
            late.append((row["at"], body["id"]))
    judged, ended, taken = {}, set(), {}
    for text in journal:
        if found := re.search(r"line (\S+): a wish it kept: (.+?) \(", text):
            judged[found[1]] = found[2]
        elif found := re.search(r"line (\S+): (?:it lets the lamp off wish \d+: taken back|it settles a wish that was in doubt)", text):
            ended.add(found[1])
    for row in record:
        if row.get("by") == "talker" and row.get("what") == "answered":
            for call in (row.get("words") or {}).get("calls") or []:
                taken.setdefault((row.get("facts") or {}).get("cause_id"), set()).add(call.get("name"))
    out = []
    for n, case in enumerate(cases):
        begin = case["said"][0]["from"]
        end = cases[n + 1]["said"][0]["from"] if n + 1 < len(cases) else float("inf")
        # A line is counted to the part of the case that was being said last as it came.
        parts = [[line for at, line in lines if part["from"] <= at < nxt] for part, nxt in zip(case["said"], [one["from"] for one in case["said"][1:]] + [end])]
        called = lambda its, name: any(name in taken.get(line, ()) for line in its)
        first, last = parts[0], parts[-1]
        kept = "no line heard" if not first else judged[next(line for line in first if line in judged)] if any(line in judged for line in first) else \
            "kept, and not asked about" if called(first, "from_now_on") else "no wish kept"
        over = bool(ended & set(last)) or called(last, "not_any_more")
        out.append((case["id"], case["kind"], kept if case["kind"] != "is ended" else "–", "over" if over else "no line heard" if not last else "still there", len({ask for at, ask in late if begin <= at < end})))
    return out


def show(found):
    print("| case | wanted | the wish | behind their second line | asked whether it was meant |\n|---|---|---|---|---:|")
    for name, kind, kept, over, late in found:
        print(f"| {name} | {kind} | {kept} | {over} | {late} |")
    wishes = [one for one in found if one[1] != "is ended"]
    ends = [one for one in found if one[1] != "stands"]
    kept = sum(one[2] in ("they asked for it", "kept, and not asked about") for one in wishes)
    print(f"\nKept {kept} of {len(wishes)} · over with their word {sum(one[3] == 'over' for one in ends)} of {len(ends)} · asked behind it {sum(one[4] for one in found)} times · "
          f"ended by a mere question {sum(one[3] == 'over' for one in found if one[1] == 'stands')}")


def test():
    said = lambda *at: [{"from": one, "to": one + 5} for one in at]
    cases = [{**case, "said": said(*([100 * n, 100 * n + 50][:len(case["say"])]))} for n, case in enumerate(the_list())]
    heard = lambda at, line: {"t": "hearing/line", "at": at, "b": {"line": line, "words": "x"}}
    bus = [heard(10, "a1"), heard(60, "a2"), heard(110, "b1"), heard(160, "b2"), {"t": "act/request", "at": 170, "b": {"id": "meant-b1-1"}}, {"t": "act/progress", "at": 175, "b": {"id": "meant-b1-1"}}, heard(410, "e1"), heard(460, "e2"), heard(510, "f1")]
    journal = ["pai-mind: line a1: a wish it kept: longer than it can be (18339 ms)", "pai-mind: line a1: a wish it kept: they asked for it (900 ms), asked once more", "pai-mind: line a2: it lets the lamp off wish 1: taken back",
               "pai-mind: line b1: a wish it kept: longer than it can be (9 ms)", "pai-mind: line e1: a wish it kept: they asked for it (1 ms)"]
    record = [{"by": "talker", "what": "answered", "facts": {"cause_id": "f1"}, "words": {"calls": [{"name": "not_any_more"}]}}]
    found = score(cases, bus, journal, record)
    assert [one[2:] for one in found] == [("they asked for it", "over", 0), ("longer than it can be", "still there", 1), ("no line heard", "no line heard", 0), ("no line heard", "no line heard", 0),
                                         ("they asked for it", "still there", 0), ("–", "over", 0)], found
    show(found)
    typed = [{"id": case["id"], "kind": case["kind"], "events": [{**row, "b": {**row["b"], "opened": "typed"}} for row in bus if row["t"] == "hearing/line" and case["said"][0]["from"] <= row["at"] < case["said"][0]["from"] + 100]} for case in cases]
    assert [one[2:] for one in score(typed, bus, journal, record)][:2] == [("they asked for it", "over", 0), ("longer than it can be", "still there", 1)]


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--list"]:
        json.dump(the_list(), sys.stdout, indent=1)
        print()
    elif len(sys.argv) == 4:
        cases, bus, journal, record = list(rows(sys.argv[1], "cases.jsonl")), list(rows(sys.argv[1], "bus.jsonl")), open(sys.argv[2], errors="replace").read().splitlines(), list(record_rows(sys.argv[3]))
        print(f"read: {len(cases)} cases, {sum(str(case.get('id', '')).startswith('until-') for case in cases)} of this list · {sum(row['t'] == 'hearing/line' for row in bus)} times a line · journal {len(journal)} lines, "
              f"{sum('a wish it kept:' in text for text in journal)} on whether a wish was meant · record {len(record)} rows, {sum(row.get('by') == 'talker' and row.get('what') == 'answered' for row in record)} answers of the talk\n")
        show(score(cases, bus, journal, record))
    else:
        sys.exit(__doc__)
