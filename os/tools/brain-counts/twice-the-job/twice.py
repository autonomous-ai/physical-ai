#!/usr/bin/env python3
"""How often does the lamp begin work of its own that somebody has just handed to its agent?

    python3 -B -I twice.py --test
    python3 -B -I twice.py FOLDER_OR_BUS_JSONL ...

On 29 December a person's job went to the agent as work 338, and 14.8 s later the thinking began work 339, with nobody asking, and its result was the same (#13102). It has been
reported once, and its first mend went for a wrong cause. This says from `tasks/progress` and `robot/outcome` alone how often the case comes at all, and how it stood with the
person's work as the lamp's own began. No model, no word of anybody: numbers, kinds and seconds.

Own work: no `cause`, so no line of a person's in it. Beside: a person's work at the same place was under way as it began, or had ended less than a minute before.
- `by the question`: its ask has `-fits-` in it, "does a skill fit now?" picked it. `by a step`: a thought of its own wrote it
- `skill, skill` · `plain, skill`: the person's work and the lamp's own, whether each has a skill's name; `the same skill` if it is the same one

**Bar, set before any run, 1 January, 13:00:** of 20 works of its own and more, 2 and more that began beside a person's: then there is something to mend, and the larger row says
where. Fewer, and nobody builds on one case. Under 20 of its own it says nothing."""
import collections
import gzip
import json
import os
import sys

MINUTE = 60_000


def lines(path):
    if os.path.isdir(path):
        for name in ("bus.jsonl", "bus.jsonl.gz"):
            if os.path.exists(os.path.join(path, name)):
                path = os.path.join(path, name)
                break
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as file:
        for line in file:
            if '"tasks/progress"' in line[:200]:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue


def works(rows):
    """Each work by its store and number: (began, ended or None, body as it was first told as begun)."""
    seen = {}
    for row in rows:
        body, at = row["b"], row["at"]
        store = body.get("store_id")
        for work in body.get("tasks") or []:
            key = (store, work.get("id"))
            if work.get("status") == "started" and work.get("waits_for") != "turn":
                seen.setdefault(key, [at, None, work])
            elif key in seen and work.get("status") != "started" and seen[key][1] is None:
                seen[key][1] = at
    return sorted(seen.values(), key=lambda one: one[0])


def beside(all_works):
    """(how many of its own, the ones beside a person's: (by what, kinds, still under way, seconds since theirs began))."""
    own, found = [one for one in all_works if not one[2].get("cause")], []
    for began, _, work in own:
        theirs = [one for one in all_works if one[2].get("cause") and one[0] <= began and (one[1] is None or began - one[1] < MINUTE) and one[2].get("on") == work.get("on")]
        if not theirs:
            continue
        at, ended, other = theirs[-1]
        kinds = "the same skill" if other.get("skill") and other.get("skill") == work.get("skill") else ", ".join("skill" if one.get("skill") else "plain" for one in (other, work))
        by = "by the question" if "-fits-" in (work.get("ask") or "") else "by a step"
        found.append((by, kinds, "under way" if ended is None or ended > began else "just over", (began - at) / 1000))
    return len(own), found


def test():
    def told(at, *tasks):
        return {"at": at, "t": "tasks/progress", "b": {"store_id": "s", "tasks": list(tasks)}}

    def work(number, status, **more):
        return {"id": number, "status": status, **more}

    person = {"cause": "line-4", "ask": "line-4-1"}
    rows = [
        told(1_000, work(1, "started", **person)),
        # 14.8 s later, by a step, while theirs is under way.
        told(15_800, work(1, "started", **person), work(2, "started", ask="950-0", skill="look-for-things")),
        told(20_000, work(1, "done", **person), work(2, "done", ask="950-0", skill="look-for-things")),
        # Half a minute behind its end, by the question; then long after it; and one that only waits its turn has not begun.
        told(50_000, work(3, "started", ask="951-fits-0", skill="calendar")),
        told(200_000, work(3, "done", ask="951-fits-0", skill="calendar"), work(4, "started", ask="952-0", skill="mail"), work(5, "started", waits_for="turn", ask="953-0")),
        # The same skill as theirs, and one somewhere else.
        told(300_000, work(6, "started", skill="mail", **person), work(7, "started", ask="954-0", skill="mail")),
        told(301_000, work(8, "started", ask="955-0", skill="mail", on="a computer")),
    ]
    count, found = beside(works(rows))
    assert count == 5, count
    assert found == [
        ("by a step", "plain, skill", "under way", 14.8),
        ("by the question", "plain, skill", "just over", 49.0),
        ("by a step", "the same skill", "under way", 0.0),
    ], found
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    total, all_found, people = 0, [], 0
    for path in sys.argv[1:]:
        each = works(lines(path))
        count, found = beside(each)
        total, people = total + count, people + len(each) - count
        all_found += found
    print(f"{len(sys.argv) - 1} recordings: {people} works people asked for, {total} of the lamp's own, {len(all_found)} of them beside a person's")
    print("| | theirs, its own | theirs was | how many | s behind theirs |\n|---|---|---|---:|---|")
    rows = collections.defaultdict(list)
    for by, kinds, stood, after in all_found:
        rows[by, kinds, stood].append(after)
    for key, after in sorted(rows.items(), key=lambda row: -len(row[1])):
        print(f"| {' | '.join(key)} | {len(after)} | {', '.join(f'{one:.1f}' for one in sorted(after)[:8])} |")
    print("NO VERDICT, under 20 of its own" if total < 20 else "THERE IS SOMETHING TO MEND" if len(all_found) >= 2 else "NOTHING TO BUILD ON")


if __name__ == "__main__":
    main()
