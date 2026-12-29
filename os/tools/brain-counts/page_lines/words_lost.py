#!/usr/bin/env python3
"""An answer was spoken to its end, and the world never had its words. Where were they lost: did the voice tell them, and did the world take them?

    words_lost.py --day 2026-12-29 --from 10:44 --to 12:16 {BUS with world/state whole}
    words_lost.py --test

Each talk that ended whole with letters heard (`act/progress`: speech, done, `heard` over nought) is followed by its ask: a line on `voice/line` under that ask from its start to 10 s behind its end, and an entry with `said` under it in `world/state`.
**No word, no name and no id is printed:** of a line only whether it has text, how many bytes, and the names of the fields that are set."""
import argparse
import collections
import datetime
import pathlib

import page_lines
import world_true

TOPICS = ("act/progress", "voice/line", "memory/forgot", "memory/forgot_one")
AFTER, KNOWN = 10_000, ("text", "ask")


def told(line):
    """What sort of line it is, in fixed words and its fields' names."""
    fields = [name for name, value in sorted(line.items()) if value not in (None, False, "") and name not in KNOWN]
    codes = [f"{name} {line[name]}" if name in ("by", "source", "own", "scope") and isinstance(line[name], str) else name for name in fields]
    return ("with text" if (line.get("text") or "").strip() else "no text", ", ".join(codes))


def follow(said, states):
    ends = {body["id"]: (at, body) for at, body in reversed(said["act/progress"]) if body.get("kind") == "speech" and body.get("what") == "talk" and body.get("status") == "done" and (body.get("heard") or 0) > 0}
    starts = {}
    for at, body in said["act/progress"]:
        if body.get("status") == "started" and body.get("id") in ends:
            starts.setdefault(body["id"], at)
    lines = collections.defaultdict(list)
    for at, line in said["voice/line"]:
        if line.get("ask") in ends and at <= ends[line["ask"]][0] + AFTER:
            lines[line["ask"]].append((at, line))
    had, first, last, forgets = {}, None, None, [None]
    for at, state in states:
        first, last = first or at, at
        happened = state.get("happened") or {}
        if happened.get("forgot_us") != forgets[-1]:
            forgets.append(happened.get("forgot_us"))
        for one in happened.get("entries") or []:
            if one.get("said") and one.get("ref") in ends:
                had.setdefault(one["ref"], at)
    table, rows = collections.Counter(), []
    for ask, (at, body) in sorted(ends.items(), key=lambda one: one[1][0]):
        if first is None or at < first or at + AFTER > last:
            continue
        line = lines.get(ask)
        sort = told(line[-1][1]) if line else ("never told", "")
        table[sort[0], sort[1], ask in had] += 1
        if ask not in had:
            began = starts.get(ask)
            others = sum(other != ask and starts.get(other, there) < at and there > (began or at) for other, (there, _) in ends.items())
            size = len((line[-1][1].get("text") or "").encode()) if line else 0
            rows.append(f"| {datetime.datetime.fromtimestamp(at / 1000, page_lines.ZONE):%H:%M:%S} | {'?' if began is None else f'{(at - began) / 1000:.1f}'} | {body['heard']} | {', '.join(sort[:1])}{f', {len(line)} times, {size} bytes, {(line[-1][0] - at) / 1000:+.2f} s' if line else ''} | {'yes' if body.get('cause') else 'no'} | {others} | {', '.join(sorted(name for name in body if name not in ('id', 'cause', 'at_us', 'what', 'kind', 'status')))} |")
    return table, rows, len(forgets) - 2


def show(table, rows, forgets):
    print("| its line on `voice/line` | what is set in it | the world had its words | talks |\n|---|---|---|---:|")
    print("\n".join(f"| {text} | {fields} | {'yes' if had else '**never**'} | {n} |" for (text, fields, had), n in sorted(table.items(), key=lambda one: (one[0][2], -one[1]))))
    print(f"\nThe world's mark of a forget moved {max(0, forgets)} times in that time.")
    if rows:
        print("\n| ended | it lasted, s | letters heard | its line, and when from its end | it had a cause | others under way beside it | fields of its end |\n|---|---:|---:|---|---|---:|---|")
        print("\n".join(rows[:60]))


def test():
    t = 1_767_000_000_000
    end = lambda n, **more: {"id": f"d-{n}", "cause": "l-1", "kind": "speech", "what": "talk", "status": "done", "heard": 9, **more}
    said = collections.defaultdict(list, {"act/progress": [(t, end(1, status="started")), (t + 5_000, end(1)), (t + 6_000, end(2)), (t + 7_000, end(3)), (t + 8_000, end(4, heard=0))],
                                          "voice/line": [(t + 4_999, {"ask": "d-1", "text": "x", "by": "lamp", "answers": "l-1"}), (t + 6_001, {"ask": "d-2", "text": "secret", "by": "lamp", "private_read": True})]})
    states = [(t + n * 500, {"happened": {"forgot_us": 1, "entries": [{"ref": "d-1", "said": {"text": "x"}}] if n >= 10 else []}}) for n in range(60)]
    table, rows, forgets = follow(said, states)
    assert table == {("with text", "answers, by lamp", True): 1, ("with text", "by lamp, private_read", False): 1, ("never told", "", False): 1} and forgets == 0, table
    assert len(rows) == 2 and "6 bytes, +0.00 s" in rows[0] and "secret" not in "".join(rows) and "d-" not in "".join(rows) and "never told" in rows[1], rows
    show(table, rows, forgets)
    print("ok")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("bus", nargs="?", type=pathlib.Path)
    ask.add_argument("--day", default="2026-12-29")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--test", action="store_true")
    asked = ask.parse_args()
    if asked.test or not asked.bus:
        return test()
    at = lambda clock: int(datetime.datetime.fromisoformat(f"{asked.day}T{clock}:00").replace(tzinfo=page_lines.ZONE).timestamp() * 1000)
    since, until = at(asked.since), at(asked.until)
    said = collections.defaultdict(list)
    for topic, when, body in world_true.read([asked.bus], since, until, TOPICS):
        said[topic].append((when, body))
    for rows in said.values():
        rows.sort(key=lambda one: one[0])
    show(*follow(said, ((when, body) for _, when, body in world_true.read([asked.bus], since, until, (world_true.WORLD,)))))


if __name__ == "__main__":
    main()
