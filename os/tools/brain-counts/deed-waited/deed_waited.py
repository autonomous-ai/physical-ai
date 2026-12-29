#!/usr/bin/env python3
"""How long did a deed wait for "do they want the rest?" of an older answer? No model, no words printed.

    deed_waited.py --test | deed_waited.py LIST…      LIST: a played list's folder, with bus.jsonl and journal.txt, or LIST.journal beside it; each may be .gz

"Set a timer for three minutes" was understood after 0.9 s and set up to 3.9 s later (#13165, 8194265269). From the mind's own journal, `waits for LINE: … the rest N ms`, and from what
`mind/decision` says it did for that line. `sets` is what may go at once from `mood-2/a-deed-waits-for-no-old-story` on, `away` what takes something away and waits on.
The wait of a rest cut just now is in it too, and stays. A list in which no answer was cut before shows nothing: read `asked`."""
import collections
import gzip
import json
import os
import re
import sys
import tempfile

AWAY = {"forget", "not_any_more", "forget_everything", "stop_agent_task", "remove_skill", "forget_face", "skip_reminder", "cancel_reminder"}
FOR_A_MOMENT = {"move", "feel", "look", "act", "light", "stop", "run_skill", "list_reminders", "say", "glance", "recall", "web_search", "see"}
WAITS = re.compile(r"waits for (\S+): .*the rest (\d+) ms")


def lines(path):
    return gzip.open(path + ".gz", "rt", errors="replace") if os.path.exists(path + ".gz") else open(path, errors="replace")


def waited(folder):
    folder = folder.rstrip("/")
    inside = folder + "/journal.txt"
    journal = inside if os.path.exists(inside) or os.path.exists(inside + ".gz") else folder + ".journal"
    waits, did = {}, collections.defaultdict(set)
    with lines(journal) as told:
        for line in told:
            if found := WAITS.search(line):
                waits[found[1]] = max(waits.get(found[1], 0), int(found[2]))
    with lines(folder + "/bus.jsonl") as bus:
        for line in bus:
            if '"mind/decision"' not in line:
                continue
            try:
                decision = json.loads(line)["b"]
            except ValueError:
                continue
            did[decision.get("cause_id")].update(act["verb"] for act in decision.get("acts") or [])
    kinds = collections.defaultdict(list)
    for line, ms in waits.items():
        lasting = did[line] - FOR_A_MOMENT
        kinds["away" if lasting & AWAY else "sets" if lasting else "nothing"].append(ms)
    return kinds


def row(name, all_of):
    asked = sorted(ms for ms in all_of if ms > 0)
    middle = asked[len(asked) // 2] if asked else "-"
    return f"| {name} | {len(all_of)} | {len(asked)} | {middle} | {sum(ms > 1000 for ms in asked)} | {max(asked, default=0)} |"


def test():
    with tempfile.TemporaryDirectory() as at:
        with open(at + "/journal.txt", "w") as journal:
            for line, ms in (("a", 0), ("b", 2100), ("b", 0), ("c", 900), ("d", 1500)):
                journal.write(f"pai-mind: waits for {line}: the talk begun 0 ms, the rest {ms} ms, not to be heard 7 ms\n")
        with open(at + "/bus.jsonl", "w") as bus:
            for line, verbs in (("a", ["set_timer"]), ("b", []), ("b", ["set_timer", "move"]), ("c", ["set_timer", "cancel_reminder"]), ("d", ["move"])):
                bus.write(json.dumps({"t": "mind/decision", "b": {"cause_id": line, "acts": [{"verb": verb} for verb in verbs]}}) + "\n")
        assert waited(at) == {"sets": [0, 2100], "away": [900], "nothing": [1500]}
        assert row("sets", [0, 2100]) == "| sets | 2 | 1 | 2100 | 1 | 2100 |"
    print("the test holds")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    all_of = collections.defaultdict(list)
    print("| | answers | asked | middle, ms | over 1 s | longest |\n|---|---:|---:|---:|---:|---:|")
    for folder in sys.argv[1:]:
        kinds = waited(folder)
        for kind in kinds:
            all_of[kind] += kinds[kind]
        if any(kinds["sets"]):
            print(row(os.path.basename(folder.rstrip("/")) + ", sets", kinds["sets"]))
    for kind in ("sets", "away", "nothing"):
        print(row(f"**all, {kind}**", all_of[kind]))


if __name__ == "__main__":
    main()
