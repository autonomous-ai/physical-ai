#!/usr/bin/env python3
"""A timer that falls due while `pai-schedule` is down (`down10.json`): is it told once the program is back, once and whole, and how soon? No model.

    python3 -B while_down.py FOLDER...     folders with `cases.jsonl` and `bus.jsonl`, packed or not
    python3 -B while_down.py --test

**To be played typed, on a test memory, with one thing no list has needed before:** `kill` seconds after the case's only line `pai-schedule` ALONE is ended as by a fault,
`systemctl kill --signal=SIGKILL pai-schedule`, and nobody starts it: systemd does, after 5 s (`Restart=on-failure`, `RestartSec=5s`). The timer is for a minute and set one to three seconds behind the line, so it falls due in between.
**To be kept:** the topics of `timers_heard.py`, and schedule/next.

When it was down stands in the record by itself (`over_a_restart.py`). A case is
- *right:* told once, to its end, and its first sound is there within 3 s of the program's first message behind it;
- *wrong:* told later, twice, not at all, or set more than once;
- *not known:* none was set (by the second fall `pai-health` says that the program keeps falling, and the talk may tell them so: neither lost nor late, shown apart), it didn't fall due while the program was down, or the start of its sound isn't in the record. **It counts in no share then, and wants playing again.**
**Bar, set before any run:** ten that fell due while it was down, 9 of 10 right, none lost, none told twice. It prints numbers and case names, never a word."""
import collections
import json
import pathlib
import statistics
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import board
import by_the_bar
import over_a_restart
import timers_heard

LIST = {row["id"]: row for row in json.loads((HERE / "down10.json").read_text(encoding="utf-8"))}
SOON_S = 3
NONE_SET = "none was set"


def judge(row, case, events, told):
    """(how, seconds from its time until the program was back, from then until it was heard, why)."""
    word = row["things"][0]["word"]
    lists = [(one["at"], one["b"].get("items") or []) for one in events if one["t"] == "schedule/next"]
    old = {item["id"] for at, items in lists if at <= case["said"][0]["from"] for item in items}
    mine = {str(item["id"]) for _, items in lists for item in items if item["id"] not in old and board.has(word, item.get("text"))}
    if not mine:
        return board.UNKNOWN, None, None, NONE_SET
    if len(mine) != 1:
        return board.WRONG, None, None, f"{len(mine)} were set"
    its = [one for one in told if one["key"][1] in mine]
    starts = [pair for pair in over_a_restart.begun_anew(events) if pair[0]["b"]["store_id"] == pair[1]["b"]["store_id"]]
    if len(starts) != 1:
        return board.UNKNOWN, None, None, f"{len(starts)} new starts in it"
    down, back = (one["b"]["stamp"]["at_us"] for one in starts[0])
    if starts[0][1]["b"]["stamp"]["sequence"] > over_a_restart.FIRST_FEW:
        return board.UNKNOWN, None, None, "its first message isn't in the record"
    if not its:
        # By the list alone: its time, as the record's clock has it.
        at, item = next((at, item) for at, items in lists for item in items if str(item["id"]) in mine)
        due = (at - starts[0][0]["at"]) * 1000 + down + (item["due_unix_ms"] - item["set_unix_ms"]) * 1000
        if not down < due < back:
            return board.UNKNOWN, None, None, "it didn't fall due while the program was down"
        return board.WRONG, (back - due) / 1e6, None, "LOST: never due and never told"
    due = its[0]["due"]
    if not down < due < back:
        return board.UNKNOWN, None, None, "it didn't fall due while the program was down"
    late = (back - due) / 1e6
    times = sum(one["told"] for one in its)
    if len(its) > 1 or times > 1:
        return board.WRONG, late, None, "TWICE"
    one = its[0]
    if not times:
        return board.WRONG, late, None, "LOST: due, and not told to its end"
    if one["heard"] is None:
        return board.UNKNOWN, late, None, one["why"]
    behind = (one["heard"] - back) / 1e6
    return board.RIGHT if behind <= SOON_S else board.WRONG, late, behind, "" if behind <= SOON_S else "told too late"


def tell(*folders):
    first, unset = {}, 0
    for folder in folders:
        found = list(by_the_bar.bus(folder))
        told = timers_heard.tellings([row for row in found if row[1] in timers_heard.TOPICS])
        every = over_a_restart.events_of(folder)
        for case in (json.loads(text) for text in by_the_bar.lines(folder, "cases.jsonl") if text.strip()):
            if case["id"] in LIST and case["id"] not in first:      # The first play counts, but for one that isn't known.
                got = judge(LIST[case["id"]], case, [one for one in every if case["a"] <= one["at"] <= case["z"]], told)
                if got[0] != board.UNKNOWN:
                    first[case["id"]] = got
                else:
                    print(f"{case['id']} | not known | {got[3]}")
                    unset += got[3] == NONE_SET
    show = lambda value: "–" if value is None else f"{value:.2f} s"
    print("| case | | its time until the program was back | from then until heard | why |\n|---|---|---:|---:|---|")
    for name, (how, late, behind, why) in sorted(first.items(), key=lambda one: int(one[0].split("-")[1])):
        print(f"| {name} | {how} | {show(late)} | {show(behind)} | {why or '–'} |")
    count = collections.Counter(how for how, *_ in first.values())
    bad = sum(why.startswith(("LOST", "TWICE")) for *_, why in first.values())
    right, all_of = count[board.RIGHT], len(first)
    # What can't be reached any more is missed, however many are still to come.
    word = "missed" if bad or all_of - right > 1 else "too few" if all_of < 10 else "held"
    middle = statistics.median([behind for _, _, behind, _ in first.values() if behind is not None] or [0])
    print(f"**Due while the program was down:** {right} of {all_of} right, {bad} lost or told twice: {word}. In the middle {middle:.2f} s from its return until heard. In {unset} more none was set")
    return right, all_of, bad, word


def test():
    assert len(LIST) == 10 and len({row["things"][0]["word"] for row in LIST.values()}) == 10
    us, wall = 1_000_000, 1_800_000_000_000

    def made(folder, ids=10, lost=(), unset=(), silent_due=(), twice=(), slow=(), early=(), cut=()):
        found, cases = [], []
        add = lambda at, t, b: found.append({"at": round(at * 1000), "t": t, "b": b})
        for n in range(1, ids + 1):
            name, zero = f"down-{n}", 1000 * n
            due = zero + (55 if name in early else 62)
            down, back = zero + 59, zero + 65.4
            for tenth in range(0, 100):
                at = zero + tenth
                if down < at < back:
                    continue
                stamp = {"sequence": tenth + 300 if at <= down else tenth - 65, "at_us": round((at + (.4 if at > down else 0)) * us)}
                body = {"store_id": "ab" * 16, "stamp": stamp, "revision": n, "ready": True}
                if at > back - 1 and at < back + 5 and name not in silent_due and name not in early and name not in unset:
                    body["oldest"] = {"id": 100 + n, "delivery": 1, "late_by_ms": round((stamp["at_us"] / us - due) * 1000)}
                if name in early and due <= at < due + 3:
                    body["oldest"] = {"id": 100 + n, "delivery": 1, "late_by_ms": 20}
                add(stamp["at_us"] / us, "schedule/due", body)
                add(at + .41, "schedule/next", {"more": 0, "items": [{"id": 100 + n, "text": LIST[name]["things"][0]["word"], "set_unix_ms": wall, "due_unix_ms": wall + 60_000}] if 2 <= tenth and at < due and name not in unset else []})
            if name not in lost and name not in silent_due and name not in unset:
                for go in range(1 + (name in twice)):
                    heard = back + 1 + 4 * (name in slow) + 6 * go
                    call, line = f"due-abababab-{100 + n}-1-{go}", f"d-{n}-{go}"
                    add(heard, "act/progress", {"id": call, "kind": "speech", "status": "started", "at_us": round(heard * us)})
                    add(heard, "mind/decision", {"id": line, "cause_id": call, "says": [line]})
                    for k in range(10 * (name in cut), 50):
                        add(heard + k / 50, "speaker/played", {"of": line, "from": k * 480, "to": k * 480 + 480, "start_us": round((heard + k / 50) * us), "end_us": round((heard + k / 50 + .02) * us), "level": .5})
                    add(heard + 1, "act/progress", {"id": call, "kind": "speech", "status": "done", "at_us": round((heard + 1) * us)})
            cases.append({"id": name, "a": zero * 1000, "z": (zero + 100) * 1000, "said": [{"from": round((zero + .3) * 1000), "words": LIST[name]["say"][0][1]}]})
        pathlib.Path(folder, "bus.jsonl").write_text("\n".join(map(json.dumps, sorted(found, key=lambda one: one["at"]))))
        pathlib.Path(folder, "cases.jsonl").write_text("\n".join(map(json.dumps, cases)))
        return folder

    for how, want in (({}, (10, 10, 0, "held")), ({"ids": 9}, (9, 9, 0, "too few")), ({"slow": ("down-2",)}, (9, 10, 0, "held")), ({"slow": ("down-2", "down-3")}, (8, 10, 0, "missed")),
                      ({"lost": ("down-4",)}, (9, 10, 1, "missed")), ({"silent_due": ("down-4",)}, (9, 10, 1, "missed")), ({"twice": ("down-5",)}, (9, 10, 1, "missed")),
                      ({"early": ("down-6",)}, (9, 9, 0, "too few")), ({"cut": ("down-7",)}, (9, 9, 0, "too few")), ({"unset": ("down-8",)}, (9, 9, 0, "too few"))):
        with tempfile.TemporaryDirectory() as folder:
            got = tell(made(folder, **how))
            assert got == want, (how, got, want)
    # One that wasn't known is taken from its second play.
    with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two:
        assert tell(made(one, early=("down-6",)), made(two)) == (10, 10, 0, "held")
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(*sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
