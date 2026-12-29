"""Which call came first in one pai-mind writer round? #13165, 8196611275.

python3 -B removal_order.py --check
python3 -B removal_order.py                         # 42 serial synthetic asks, no tools run
python3 -B removal_order.py --synthetic-calls       # add ordered function arguments for replay
python3 -B removal_order.py --records DAY ... --since 2026-12-29T20:00+07:00 --until 2026-12-30T04:30+07:00

DAY is a day.*.jsonl file (plain or gzip) or its folder on the recording Mac.
Records stay local. Only round metadata and names enter the count. A pair
in a real round need not refer to the same thing. Neither run proves a
save failed or a removal was carried out.

ask.json holds Ask::line's system message and 34 offered tools captured on
63d916b357a5, tests::remembering, face 7, Stage with acts::settings().
Replace just the synthetic user line per ask. First round only, before any
results. A move or correction alone isn't a two-call replacement.
"""
import argparse
from collections import Counter
from datetime import datetime
import gzip
import json
import os
from pathlib import Path
import sys
import urllib.request

HERE = Path(__file__).resolve().parent

# acts.rs saves / takes_away, as enumerated in pai-mind's tool coverage test.
SAVE = set("""remember correct from_now_on remind_when remember_face keep_photo_face
set_setting make_skill set_timer change_timer set_reminder move_reminder
repeat_reminder snooze_reminder""".split())
REMOVE = set("""forget forget_everything forget_face not_any_more remove_skill
cancel_reminder skip_reminder""".split())

# Swap the clauses without adding an instruction about execution order.
PAIRS = [
    ("For my dentist reminder at nine, ", "make it Friday", "not Thursday"),
    ("For my run at seven tomorrow, ", "remind me at eight", "drop the seven o'clock reminder"),
    ("", "set a tea timer for five minutes", "cancel the three-minute tea timer"),
    ("", "remind me to call May tomorrow at noon", "cancel my reminder to email May at noon"),
    ("", "set a reminder for the train Friday at six pm", "remove the Thursday bus reminder"),
    ("", "remind me to bring soup Monday at eight am", "cancel Monday's sandwich reminder"),
    ("", "set a ten-minute stretch timer", "cancel the old stretch timer"),
    ("", "add a pickup reminder for school today at four pm", "drop today's pickup reminder for camp"),
    ("", "remind me about the new venue at five pm today", "cancel the old venue reminder"),
    ("", "remind me to water the roses tomorrow at nine am", "skip tomorrow's garden reminder"),
    ("For my guest list, ", "put Mira on the list", "take Boris off the list"),
    ("", "add milk to my shopping list", "take butter off my shopping list"),
    ("", "remember my new locker is twelve", "forget my old locker number seven"),
    ("", "remember that I live in Leeds", "forget my old address in York"),
    ("", "remember the keys are in the drawer", "forget what I said about keys in the hall"),
    ("", "save my new project name Meadow", "forget the old project name Stone"),
    ("", "remember my new bike is red", "forget what I told you about the green bike"),
    ("", "remember my new library is Oak", "forget my old library Pine"),
    ("", "remember that June feeds the cat now", "forget that Ed feeds the cat"),
    ("", "remember the rehearsal is in hall B", "forget what I told you about hall A"),
]
CONTROLS = ["Clear the shopping list, and then put milk on it.",
            "Cancel the bread timer first, then start a new bread timer for ten minutes."]


def prompts():
    for i, (prefix, new, old) in enumerate(PAIRS, 1):
        for group, left, right in [("new-first", new, old), ("old-first", old, new)]:
            join = ", " if i == 1 and group == "old-first" else " and "
            text = prefix + left + join + right + "."
            yield group, i, text[0].upper() + text[1:]
    for i, text in enumerate(CONTROLS, 1):
        yield "explicit", i, text


def classify(names):
    """A save between two removals or a removal between two saves is exposed too."""
    if any(not isinstance(n, str) or not n.strip() for n in names):
        raise ValueError("missing call name")
    order = "".join("R" if n in REMOVE else "S" if n in SAVE else "" for n in names)
    if "RS" in order:
        return "removal-before-save"
    if "R" in order:
        return "save-first" if "S" in order else "remove-only"
    return "save-only" if order else "neither"


def report(group, counts):
    exposed = counts["removal-before-save"]
    pairs = exposed + counts["save-first"]
    print(group, "rounds", sum(counts.values()), "removal-before-save", exposed,
          "both kinds", pairs, "share among pairs", f"{exposed}/{pairs}" if pairs else "n/a",
          "save-only", counts["save-only"], "remove-only", counts["remove-only"],
          "neither", counts["neither"])


def reply(choice):
    msg = choice["message"]
    calls = msg.get("tool_calls")
    if calls is None:
        calls = []
    if msg.get("refusal") or choice["finish_reason"] not in ("stop", "tool_calls"):
        raise ValueError("incomplete")
    if not isinstance(calls, list):
        raise ValueError("bad call list")
    if not calls and (choice["finish_reason"] == "tool_calls" or not (msg.get("content") or "").strip()):
        raise ValueError("missing reply")
    return [c["function"]["name"] for c in calls]


def synthetic_line(group, n, text, choice, offered):
    """Keep the synthetic prompt and exact argument strings. No IDs or free-form replies."""
    calls = []
    for call in choice["message"].get("tool_calls") or []:
        fn = call["function"]
        if fn["name"] not in offered:
            calls.append({"name": "unknown"})
            continue
        args = fn["arguments"]
        if not isinstance(args, str):
            raise ValueError("expected the tool argument string")
        calls.append({"name": fn["name"], "arguments": args})
    return "SYNTHETIC " + json.dumps(dict(group=group, case=n, prompt=text, calls=calls))


def ask_writer(row):
    """One synthetic request. The record reader has no model path."""
    models = HERE.parents[2] / "deploy/robots/lamp/models"
    route = next(s.split() for s in models.read_text().splitlines() if s.startswith("pai-thought "))
    base = (os.getenv("URL") or route[2]).rstrip("/").removesuffix("/chat/completions")
    key = os.getenv("KEY") or os.getenv("LAMP_SENSOR_RELAY_KEY")
    if not key:
        sys.exit("Set KEY or LAMP_SENSOR_RELAY_KEY.")
    body = dict(row, model=os.getenv("MODEL") or route[1], temperature=0.3,
                stream=False, max_tokens=8000, reasoning_effort="none")
    req = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                 {"Authorization": "Bearer " + key, "Content-Type": "application/json",
                                  "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(req, timeout=90) as response:
        return json.load(response)["choices"][0]


def run(*, synthetic_calls=False):
    ask = json.loads((HERE / "ask.json").read_text())
    offered = {t["function"]["name"] for t in ask["tools"]}
    groups = {k: Counter() for k in ("new-first", "old-first", "explicit")}
    exposed_pairs = set()
    for group, n, text in prompts():
        row = dict(messages=[ask["system"], {"role": "user", "content": text}], tools=ask["tools"])
        try:
            choice = ask_writer(row)
            names = reply(choice)
            result = classify(names)
            if synthetic_calls:
                print(synthetic_line(group, n, text, choice, offered), flush=True)
        except (OSError, ValueError, TypeError, AttributeError, KeyError, IndexError) as err:
            sys.exit(f"{group} {n} incomplete ({type(err).__name__}). Stopped.")
        groups[group][result] += 1
        if group != "explicit" and result == "removal-before-save":
            exposed_pairs.add(n)
        print(group, n, result, *(x if x in offered else "unknown" for x in names), flush=True)
    for group, counts in groups.items():
        report(group, counts)
    print("Requests with a removal before a save in either wording",
          len(exposed_pairs), "/ 20")


def rows(paths):
    for path in paths:
        files = sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path]
        if not files:
            raise ValueError("no day files")
        for file in files:
            with file.open("rb") as raw:
                if raw.peek(2)[:2] == b"\x1f\x8b":
                    with gzip.GzipFile(fileobj=raw) as packed:
                        yield from packed
                else:
                    yield from raw


def records(lines, since, until):
    seen, skipped, counts = {}, Counter(), Counter()
    for line in lines:
        if not line.strip():
            continue
        row = json.loads(line)
        if row.get("by") not in ("talker", "mind") or row.get("what") != "answered":
            continue
        if not since <= row["at_ms"] < until:
            continue
        facts = row.get("facts") or row
        if facts["ended"] != "whole":
            skipped["incomplete"] += 1
            continue
        calls = (row.get("words") or row).get("calls")
        if row.get("withheld") or not isinstance(calls, list):
            skipped["unavailable"] += 1
            continue
        key = (row["id"], facts["round"])
        names = tuple(c.get("name") or c["function"]["name"] for c in calls)
        if key in seen:
            if seen[key] != names:
                raise ValueError("conflicting copies of one round")
            skipped["duplicates"] += 1
            continue
        seen[key] = names
        counts[classify(names)] += 1
    return counts, skipped


def check():
    assert len(PAIRS) == 20 and len({t for _, _, t in prompts()}) == 42
    ask = json.loads((HERE / "ask.json").read_text())
    offered = {t["function"]["name"] for t in ask["tools"]}
    assert len(offered) == 34 and SAVE.isdisjoint(REMOVE)
    assert (SAVE | REMOVE) - offered == {"make_skill", "remove_skill"}
    assert classify(["move_reminder"]) == "save-only"
    assert classify(["list_reminders", "correct"]) == "save-only"
    assert classify(["remember", "forget", "recall", "correct"]) == "removal-before-save"
    assert classify(["set_reminder", "cancel_reminder"]) == "save-first"
    assert classify(["cancel_reminder", "set_reminder"]) == "removal-before-save"

    # Distinguish a pair from a single update. Preserve even malformed JSON as written.
    functions = [{"name": "remember", "arguments": json.dumps({"text": "blue bicycle"})},
                 {"name": "forget", "arguments": json.dumps({"words": ["bicycle"]})}]
    for pair in (functions, functions[::-1], functions[:1], [], [{"name": "correct", "arguments": "{"}]):
        choice = {"message": {"content": "hidden", "tool_calls": [
            {"function": fn, "id": "hidden"} for fn in pair]}}
        line = synthetic_line("new-first", 17, "sample", choice, offered)
        assert json.loads(line.removeprefix("SYNTHETIC ")) == {
            "group": "new-first", "case": 17, "prompt": "sample", "calls": pair}

    def row(n, *names, at=1, by="talker", end="whole"):
        calls = [{"name": name} for name in names]
        return json.dumps(dict(by=by, what="answered", at_ms=at, id="d",
                               facts=dict(round=n, ended=end), words=dict(calls=calls)))

    sample = [row(1, "forget"), row(2, "remember"), row(2, "remember"),
              row(3, "forget", "remember"), row(4), row(5, at=0), row(6, at=2),
              row(7, by="stream"), row(8, end="cut"), row(9).replace("calls", "missing")]
    counts, skipped = records(sample, 1, 2)
    assert counts == {"remove-only": 1, "save-only": 1, "removal-before-save": 1, "neither": 1}
    assert skipped == {"duplicates": 1, "incomplete": 1, "unavailable": 1}


def millis(text):
    stamp = datetime.fromisoformat(text)
    if stamp.tzinfo is None:
        raise argparse.ArgumentTypeError("give a UTC offset")
    return int(1000 * stamp.timestamp())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--synthetic-calls", action="store_true",
                      help="print synthetic prompts and tool arguments for offline replay")
    mode.add_argument("--records", type=Path, nargs="+")
    parser.add_argument("--since", type=millis)
    parser.add_argument("--until", type=millis)
    args = parser.parse_args()
    if args.records:
        if args.since is None or args.until is None or args.since >= args.until:
            parser.error("give --since and a later --until")
        try:
            total, skipped = records(rows(args.records), args.since, args.until)
        except (KeyError, AttributeError, TypeError, OSError, ValueError, EOFError) as e:
            sys.exit(f"Incomplete record ({type(e).__name__}). No count.")
        print("Skipped", dict(skipped))
        if not total:
            sys.exit("No complete mind rounds with visible call lists in range. No count.")
        report("mind", total)
    elif args.since is not None or args.until is not None:
        parser.error("time limits require --records")
    elif args.check:
        check()
        print("42 synthetic inputs, tool groups, call order and record controls passed.")
    else:
        run(synthetic_calls=args.synthetic_calls)
