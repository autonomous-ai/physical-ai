#!/usr/bin/env python3
"""An answer was spoken to its end, and the world never had its words. Where were they lost: did the voice tell them, and did the world take them?

    words_lost.py --day 2026-12-29 --from 10:44 --to 12:16 {BUS with world/state whole}
    words_lost.py --test

Each speech that ended whole with letters heard (`act/progress`: done, `heard` over nought) is followed by its ask: a line on `voice/line` under that ask from its start to 10 s behind its end, and an entry with `said` under it in `world/state` in the same stretch. With a hole in the record nobody can say.
**No word, no name and no id is printed:** of a line only whether it has text, how many bytes, and the names of the fields that are set."""
import argparse
import collections
import datetime
import pathlib

import page_lines
import world_true

TOPICS = ("act/progress", "act/turns", "voice/line", "memory/forgot", "memory/forgot_one")
AFTER, KNOWN = 10_000, ("text", "ask")


def told(line):
    """What sort of line it is, in fixed words and its fields' names."""
    fields = [name for name, value in sorted(line.items()) if value not in (None, False, "") and name not in KNOWN]
    codes = [f"{name} {line[name]}" if name in ("by", "source", "own", "scope") and isinstance(line[name], str) else name for name in fields]
    return ("with text" if (line.get("text") or "").strip() else "no text", ", ".join(codes))


def follow(said, states):
    """The asks, the stretch and what counts as looked at all through are `SpeechWindow`'s: from `started` to 10 s behind the end, no hole over half a second. Nothing from outside it counts, neither a line nor an entry (Learn, 30 Dec)."""
    todo = world_true.cases(said)
    window = world_true.SpeechWindow(todo, said["act/progress"])
    ends = {body["id"]: body for _, body in said["act/progress"] if body.get("id") in window.ends and world_true.went(body)}
    lines, forgets = collections.defaultdict(list), [None]
    for at, line in said["voice/line"]:
        ask = line.get("ask")
        if ask in window.starts and window.starts[ask] <= at <= window.ends[ask] + window.AFTER:
            lines[ask].append((at, line))

    def marked():
        for at, state in states:
            mark = (state.get("happened") or {}).get("forgot_us")
            if mark != forgets[-1]:
                forgets.append(mark)
            yield at, state

    # Which ends are missed the score itself says, so that none it passed by a part or by its line's answer is among them.
    world_true.held(todo, marked(), window=window)
    lost = set(window.missed)
    table, rows = collections.Counter(), []
    for ask, at in sorted(window.ends.items(), key=lambda one: one[1]):
        window.missed = [ask]
        (_, found, _), = window.counts()
        had = "yes" if ask not in lost else {"never through 10 s": "never", "incomplete record": "can't say"}.get(found, "late or early")
        line, body, began = lines.get(ask), ends[ask], window.starts.get(ask)
        sort = told(line[-1][1]) if line else ("no start on record" if began is None else "never told", "")
        table[sort[0], sort[1], had] += 1
        if had == "yes":
            continue
        others = sum(other != ask and window.starts.get(other, there) < at and there > (began or at) for other, there in window.ends.items())
        size = len((line[-1][1].get("text") or "").encode()) if line else 0
        rows.append(f"| {had} | {datetime.datetime.fromtimestamp(at / 1000, page_lines.ZONE):%H:%M:%S} | {'?' if began is None else f'{(at - began) / 1000:.1f}'} | {body['heard']} | {sort[0]}{f', {len(line)} times, {size} bytes, {(line[-1][0] - at) / 1000:+.2f} s' if line else ''} | {sort[1] or '–'} | {'yes' if body.get('cause') else 'no'} | {others} | {', '.join(sorted(name for name in body if name not in ('id', 'cause', 'at_us', 'what', 'kind', 'status')))} |")
    return table, rows, len(forgets) - 2


def show(table, rows, forgets):
    print("| its line on `voice/line` | what is set in it | the world had its words | talks |\n|---|---|---|---:|")
    print("\n".join(f"| {text} | {fields} | {had} | {n} |" for (text, fields, had), n in sorted(table.items(), key=lambda one: (one[0][2], -one[1]))))
    print(f"\nThe world's mark of a forget moved {max(0, forgets)} times in that time.")
    if rows:
        print("\n| the world had them | ended | it lasted, s | letters heard | its line, and when from its end | what is set in it | it had a cause | others under way beside it | fields of its end |\n|---|---|---:|---:|---|---|---|---:|---|")
        print("\n".join(rows[:60]))


def test():
    t = 1_767_000_000_000
    end = lambda n, at, **more: (t + at, {"id": f"d-{n}", "cause": "l-1", "kind": "speech", "what": "talk", "status": "done", "heard": 9, **more})
    begun = lambda n, at: end(n, at, status="started")
    said = collections.defaultdict(list, {"act/progress": [begun(1, 1_000), end(1, 5_000), begun(2, 5_500), end(2, 6_000), begun(3, 6_500), end(3, 7_000), end(4, 8_000, heard=0), begun(5, 40_000), end(5, 42_000), begun(6, 60_000), end(6, 62_000), end(7, 63_000), begun(8, 70_000), (t + 70_500, {"id": "d-8-1", "cause": "d-8", "kind": "speech", "what": "say", "status": "started"}), end(8, 72_000)],
                                          "voice/line": [(t + 900, {"ask": "d-3", "text": "before it began"}), (t + 4_999, {"ask": "d-1", "text": "x", "by": "lamp", "answers": "l-1"}), (t + 6_001, {"ask": "d-2", "text": "secret", "by": "lamp", "private_read": True}), (t + 62_000, {"ask": "d-6", "text": "x"})]})
    has = lambda *asks: {"happened": {"forgot_us": 1, "entries": [{"ref": ask, "said": {"text": "x"}} for ask in asks]}}
    # d-5: a hole of a second in its stretch. d-6: its words stood there only before it began, and a sibling's meanwhile.
    states = [(t + n * 500, has(*["d-1"] * (n >= 10), *["d-6"] * (n < 100), *["d-9"] * (n > 100), *["d-8-1"] * (n >= 144))) for n in range(180) if n != 90]
    table, rows, forgets = follow(said, states)
    assert table == {("with text", "answers, by lamp", "yes"): 1, ("with text", "by lamp, private_read", "never"): 1, ("never told", "", "never"): 1, ("never told", "", "can't say"): 1, ("with text", "", "never"): 1, ("no start on record", "", "can't say"): 1, ("never told", "", "yes"): 1} and forgets == 0, table
    print_ = "".join(rows)
    assert len(rows) == 5 and "6 bytes, +0.00 s" in rows[0] and "secret" not in print_ and "d-" not in print_ and "never told" in rows[1], rows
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
