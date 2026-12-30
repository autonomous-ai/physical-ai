"""On the saved complaints24 play only. No model, speech or identifiers in the report.

python3 -IB pace_offer.py --pace PLAY --day DAY... [--journal JOURNAL...]
The day records are those of print 3721. JOURNAL is optional plain or gzipped
pai-mind journal text for that play. Without it a missing look stays unexplained.
"""
import argparse
from collections import defaultdict
import gzip
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pace_and_desk import load_bus, rows, selection

# Exact protocol labels in bdf4432363 mind/src/undone.rs. Never search user speech.
NOTHING = "What you have done with this so far: nothing. Your words have set, changed and ended nothing:"
THESE = "What you have done with this so far is what you called above:"
END = "If there is nothing to do, answer: nothing."


def offer(words):
    names, tools = words.get("tools"), words.get("offered")
    known = isinstance(names, list)
    setting = "yes" if known and "set_setting" in names else "no" if known else "?"
    if isinstance(tools, str):
        try:
            tools = json.loads(tools)
        except ValueError:
            tools = None
    pace = "?"
    if isinstance(tools, list):
        funcs = [t.get("function", t) for t in tools if isinstance(t, dict)]
        matches = [f for f in funcs if f.get("name") == "set_setting"]
        if len(matches) == 1:
            enum = matches[0].get("parameters", {}).get("properties", {}).get("name", {}).get("enum")
            if isinstance(enum, list):
                pace = "yes" if "speech_speed" in enum else "no"
    # An unresolved part can still be compared for equality with the control.
    part = tools.get("part") if isinstance(tools, dict) else None
    return setting, pace, part


def journal_notes(files, selected):
    notes = defaultdict(list)
    for path in files:
        with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as source:
            for line in source:
                m = re.search(r"pai-mind: line (\S+?): (they count on the answer|the look back): (.*)", line)
                if not m or m[1] not in selected:
                    continue
                value = m[3].strip()
                if m[2] == "they count on the answer":
                    mark = "counted-on=" + (value if value in ("yes", "no", "not known") else "incomplete")
                elif value.startswith("none, "):
                    mark = "look-skipped"
                elif value == "nothing left to do":
                    mark = "look-no-call"
                elif value.startswith("called "):
                    mark = "look-called"
                else:
                    mark = "look-unfinished"
                notes[m[1]].append(mark)
    return notes


def read(selected, day, notes):
    asks, answers, blocked = defaultdict(dict), defaultdict(dict), set()
    for row in day:
        if row.get("by") not in ("mind", "talker") or row.get("what") not in ("asked", "answered"):
            continue
        f, w = row.get("facts") or row, row.get("words") or row
        key, n = f.get("cause_id"), f.get("round")
        if key not in selected or f.get("cause") != "line":
            continue
        target = asks[key] if row["what"] == "asked" else answers[key]
        if (not isinstance(n, int) or n in target or not isinstance(w, dict)
                or row.get("withheld") or f.get("withheld") or w.get("withheld")):
            blocked.add(key)
            continue
        target[n] = w

    control = next(k for k, (code, _) in selected.items() if code == "10")
    def pace_call(w):
        return any(c.get("name") == "set_setting" and (c.get("args") or {}).get("name") == "speech_speed"
                   for c in w.get("calls") or [] if isinstance(c.get("args"), dict))

    called = control not in blocked and pace_call(answers[control].get(1, {}))
    reference = offer(asks[control].get(1, {}))[2] if called else None
    for key, (code, _) in selected.items():
        if key in blocked or 1 not in asks[key]:
            yield code+" unavailable or ambiguous"
            continue
        setting, pace, part = offer(asks[key][1])
        same = ("yes" if part == reference else "no") if reference and part else "?"
        looks = []
        for n, w in sorted(asks[key].items()):
            msgs = w.get("messages") or []
            if n < 2 or not msgs or msgs[-1].get("role") != "user":
                continue
            text = msgs[-1].get("content")
            if not isinstance(text, str) or not text.endswith(END):
                continue
            if text.startswith((NOTHING, THESE)):
                looks.append(f"R{n}:" + ("nothing-done" if text.startswith(NOTHING) else "already-called"))
        rounds = sorted(asks[key])
        if rounds != list(range(1, len(rounds)+1)) or asks[key].keys() != answers[key].keys():
            looks.append("incomplete")
        calls = [f"R{n}" for n in sorted(answers[key]) if pace_call(answers[key][n])]
        yield (f"{code} R1 set_setting={setting} explicit-pace={pace} same-tool-part-as-10={same} "
               f"pace-call={','.join(calls) or '-'} look={','.join(looks) or 'not-recorded'} "
               f"journal={','.join(notes.get(key, [])) or '?'}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pace", type=Path, required=True)
    parser.add_argument("--day", type=Path, nargs="+", required=True)
    parser.add_argument("--journal", type=Path, nargs="+", default=[])
    args = parser.parse_args()
    selected = selection(load_bus(args.pace), 24, {i: f"{i:02}" for i in (3, 4, 10, 18, 19)})
    files = sorted({p for d in args.day for p in (d.glob("day.*.jsonl*") if d.is_dir() else [d])
                    if p.name.endswith((".jsonl", ".jsonl.gz"))})
    for text in read(selected, (r for p in files for r in rows(p)), journal_notes(args.journal, selected)):
        print(text)
