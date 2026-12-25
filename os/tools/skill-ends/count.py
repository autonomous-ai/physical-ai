#!/usr/bin/env python3
"""Each skill in a recording of the bus: was it begun, did it play, did it end, was the end told.

    python3.12 os/tools/skill-ends/count.py RECORDING.jsonl [--words]

It prints ids, names and times. `--words` adds what was heard, so its output then stays on the machine.
"""

import argparse
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "brain-v3-acceptance"))
import check  # noqa: E402  (its reader of a recording)

S = 1_000_000
OVER = ("done", "failed", "stopped")


def lines_called(messages):
    """The words of each line that was for the lamp, by its id: as `call/verdict` judged it, or the voice knew by itself."""
    words, called = {}, set()
    for m in messages:
        p = m.payload
        if m.topic == "hearing/line" and p.get("final"):
            words[p["line"]] = p.get("words")
        if m.topic in ("hearing/line", "call/verdict") and (p.get("called") or {}).get("open"):
            called.add(p["line"])
    return {line: words.get(line) for line in words if line in called}


def whose(messages, found):
    """Each act's work: by its number where one is told, else the one work under way as `pai-act` gave the agent its turn.

    The part that makes a move doesn't know the work, and the agent's own ask is private, so that turn is all a
    recording has. With two works under way it can't be told, and the act is nobody's.
    """
    numbers = {number: work for (_, number), work in found.items()}
    of = {}
    for m in messages:
        p = m.payload
        if m.topic in ("act/request", "act/progress") and p.get("task") in numbers:
            of[p["id"]] = numbers[p["task"]]
        elif m.topic == "act/turns" and p.get("from") == "agent" and p["id"] not in of:
            begun = [work for work in found.values() if work["began_us"] <= m.at_us]
            under_way = [work for work in begun if work["end_us"] is None or work["end_us"] >= m.at_us]
            if not under_way and begun:
                under_way = [max(begun, key=lambda work: work["end_us"])]
            of[p["id"]] = under_way[0] if len(under_way) == 1 else None
    return of


def works(messages):
    """The skills `pai-tasks` ran, and how many of its agents' acts can't be told whose they are."""
    found = {}
    for m in messages:
        if m.topic != "tasks/progress":
            continue
        for task in m.payload.get("tasks", ()):
            work = found.setdefault((m.payload.get("store_id"), task["id"]), {
                "by": "pai-tasks", "skill": task.get("skill"), "line": task.get("cause"), "asked_us": task["line_us"],
                "began_us": m.at_us, "end": None, "end_us": None, "acts": {}, "late": 0})
            if task["status"] in OVER and work["end"] is None:
                work["end"], work["end_us"] = task["status"], m.at_us
    of = whose(messages, found)
    stops = [m.at_us for m in messages if m.topic == check.STOPS]
    for m in messages:
        if m.topic != "act/progress":
            continue
        p = m.payload
        work = of.get(p["id"])
        if work is None:
            continue
        act = work["acts"].setdefault(p["id"], {"kind": p["kind"], "what": p["what"], "began_us": None, "end": None})
        if p["status"] == "started" and act["began_us"] is None:
            act["began_us"] = p["at_us"]
            over = [at for at in (*stops, work["end_us"]) if at is not None and at >= work["began_us"]]
            work["late"] += bool(over) and p["at_us"] > min(over)
        elif p["status"] in OVER:
            act["end"] = p["status"]
    return [work for work in found.values() if work["skill"]], sum(work is None for work in of.values())


def runs(messages):
    """The skills `pai-skills` ran: from what set one off to its end. A run the policy refused is none."""
    found, running = [], {}
    for m in messages:
        if m.topic != "skills/events":
            continue
        skill, stage = m.payload["skill"], m.payload["stage"]
        if stage == "answered" and m.payload.get("allowed") is False:
            run = running.pop(skill, None)
            if run:
                run["end"], run["end_us"] = "refused", m.at_us
        elif stage == "done":
            run = running.pop(skill, None)
            if run:
                run["end"], run["end_us"] = "done", m.at_us
        elif skill not in running:
            running[skill] = {"by": "pai-skills", "skill": skill, "line": None, "asked_us": m.at_us,
                              "began_us": m.at_us, "end": None, "end_us": None, "acts": {}, "late": 0}
            found.append(running[skill])
    return found


def told(messages, run):
    """The lamp's first own words after the run was over: how long after, or None."""
    if run["end_us"] is None:
        return None
    for m in messages:
        if m.topic == "voice/line" and m.at_us >= run["end_us"] and m.payload.get("by") != "computer":
            return (m.at_us - run["end_us"]) / S
    return None


def seconds(us):
    return "-" if us is None else f"{us / S:.1f}"


def table(messages, words=False):
    lines = lines_called(messages)
    rows = []
    skills, unsure = works(messages)
    for run in sorted(skills + runs(messages), key=lambda run: run["began_us"]):
        asked = run["asked_us"]
        acts = run["acts"].values()
        firsts = [act["began_us"] for act in acts if act["began_us"] is not None]
        moves = [act for act in acts if act["kind"] == "move"]
        spoke = any(act["kind"] == "speech" and act["end"] == "done" for act in acts)
        after = told(messages, run)
        rows.append({
            "skill": run["skill"], "by": run["by"], "line": run["line"],
            "words": lines.get(run["line"]) if words else None,
            "to_begin": run["began_us"] - asked,
            "to_first": min(firsts) - asked if firsts else None,
            "moves": sum(act["end"] == "done" for act in moves), "moves_asked": len(moves),
            "different": len({act["what"] for act in moves if act["end"] == "done"}),
            "end": run["end"] or "no end", "lasted": None if run["end_us"] is None else run["end_us"] - run["began_us"],
            "spoke": spoke, "after": after, "late": run["late"]})
    return rows, unsure


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("recording")
    args.add_argument("--words", action="store_true", help="what was heard too; keep that output on the machine")
    args = args.parse_args()
    messages = check.read(args.recording)
    if not messages:
        sys.exit("nothing could be read in that recording")
    rows, unsure = table(messages, args.words)
    print("| Skill | Run by | Line | s to its start | s to its first act | Moves done / asked | Different ones | End |"
          " s it lasted | Spoke in it | s to the next words | Acts begun after its end or a stop |")
    print("|---|---|---|---:|---:|---:|---:|---|---:|---|---:|---:|")
    for row in rows:
        after = "-" if row["after"] is None else f"{row['after']:.1f}"
        # What `pai-skills` moves isn't told as the run's own, so there it says nothing rather than none.
        own = row["by"] == "pai-tasks"
        print(f"| {row['skill']} | {row['by']} | {row['line'] or '-'} | {seconds(row['to_begin'])} | {seconds(row['to_first'])} |"
              f" {str(row['moves']) + ' / ' + str(row['moves_asked']) if own else '-'} | {row['different'] if own else '-'} |"
              f" {row['end']} | {seconds(row['lasted'])} | {('yes' if row['spoke'] else 'no') if own else '-'} | {after} |"
              f" {row['late'] if own else '-'} |")
        if row["words"]:
            print(f"    heard: {row['words']}")
    called = lines_called(messages)
    print(f"\n{len(rows)} runs, {sum(row['end'] == 'done' for row in rows)} done;"
          f" {len(called)} lines for the lamp, {len(set(called) - {row['line'] for row in rows})} of them started no skill of `pai-tasks`."
          + (f" {unsure} acts of an agent can't be told whose they are." if unsure else ""))


if __name__ == "__main__":
    main()
