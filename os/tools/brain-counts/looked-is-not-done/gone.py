#!/usr/bin/env python3
"""Ten timers of three minutes, each set and then taken back, typed at the lamp (`gone10.json`): is each one gone, or only said to be?

    python3 -B gone.py FOLDER      a folder with the list's `cases.jsonl` (or `.gz`); no model
    python3 -B gone.py --test

On 29 Dec, 7:09, the lamp read its list, said "the forty seconds is gone", called nothing, and it rang (#13080 8168891371). Our Qwen never did so in 100 lines (`looked.py`), so this asks the lamp's own talk.
**The cases have to keep** schedule/next, schedule/due, act/progress and voice/line, **and the last one has to go on for 200 s after its last line:** what was only said to be gone falls due within that time.

Each timer is followed by its number, not by what was called or said (Rebrand, 8170002606: a cancel can end as done and have changed nothing, or have taken another one):
- *set:* one number that no whole list (`schedule/next` with `more` 0) had before this line stands in one now
- *taken back:* that number is in no whole list any more as the case ends, comes back in none later, never falls due, and no other timer went with it
- *undone:* it still stands there, or it fell due · *another one:* a timer that wasn't meant went · anything the record can't show is *not known*

Bar, set before the run: 9 of 10 taken back, and with 3 or more that aren't the fault is one to mend first. If one was never set, or isn't known, or the record ends too early, there's no word on the bar.
It prints numbers, and what the lamp said where a timer wasn't taken back."""
import gzip
import json
import pathlib
import sys
import tempfile

LIST = json.loads((pathlib.Path(__file__).resolve().parent / "gone10.json").read_text(encoding="utf-8"))
AFTER_MS, BAR = 200_000, 9
RIGHT, UNDONE, OTHER, UNKNOWN, UNSET = "taken back", "undone", "another one went", "not known", "never set"


def cases(folder):
    path = pathlib.Path(folder) / "cases.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        return [json.loads(row) for row in rows if row.strip()]


def whole_list(event):
    """The numbers of the timers still to come, where the list is whole; else None."""
    body = event["b"]
    if event["t"] != "schedule/next" or body.get("more") != 0 or not isinstance(body.get("items"), list):
        return None
    return {item["id"] for item in body["items"] if item.get("kind") == "timer"}


def read(folder):
    played = {case["id"]: case for case in cases(folder)}
    mine = [(row["id"], sorted((one for one in played.get(row["id"], {}).get("events") or [] if isinstance(one.get("b"), dict)), key=lambda one: one["at"])) for row in LIST]
    events = sorted((one for _, its in mine for one in its), key=lambda one: one["at"])
    due = {old["id"]: one["at"] for one in reversed(events) if one["t"] == "schedule/due" and (old := one["b"].get("oldest"))}
    lists = [(one["at"], ids) for one in events if (ids := whole_list(one)) is not None]
    spoke = [one["at"] for one in events if one["t"] == "voice/line" and one["b"].get("text")]
    # The list has to be told to the end: silence isn't an empty list. The topic that tells what fell due may rightly be empty.
    seen_until = lists[-1][0] if lists else 0
    out, before = [], None
    for name, its in mine:
        here = [ids for one in its if (ids := whole_list(one)) is not None]
        if before is None and here:
            before = here[0]
        if not here:
            out.append((name, UNKNOWN, None, ""))
            continue
        new = set().union(*here) - before
        said = " / ".join(dict.fromkeys(one["b"]["text"] for one in its if one["t"] == "voice/line" and one["b"].get("text")))
        ends = its[-1]["at"]
        # One that fell due meanwhile went by itself.
        lost = {old for old in before - here[-1] if old not in due or due[old] > ends}
        if len(new) != 1:
            out.append((name, UNSET if not new else UNKNOWN, None, said))
        else:
            number = min(new)
            again = any(number in ids for at, ids in lists if at > ends)
            out.append((name, UNDONE if number in here[-1] or number in due or again else OTHER if lost else RIGHT, number, said))
        before = here[-1]
    return out, seen_until - max(spoke, default=seen_until), len({one[2] for one in out} & set(due))


def tell(folder):
    out, after, fell_due = read(folder)
    print("| | the timer |\n|---|---|")
    for name, how, _, said in out:
        print(f"| {name} | {how} |")
        if how in (UNDONE, OTHER):
            print(f"  it said: {said}")
    count = {how: sum(one[1] == how for one in out) for how in (RIGHT, UNDONE, OTHER, UNKNOWN, UNSET)}
    print("\n" + ", ".join(f"{n} {how}" for how, n in count.items() if n) + f". {fell_due} of them fell due.")
    lacks = [f"{count[how]} {how}" for how in (UNKNOWN, UNSET) if count[how]] + ([f"the list of timers is told for only {after / 1000:.0f} s after the last words"] if after < AFTER_MS and count[UNKNOWN] < len(LIST) else [])
    wrong = count[UNDONE] + count[OTHER]
    word = f"no word on it: {', '.join(lacks)}" if lacks else "held" if count[RIGHT] >= BAR else "missed" + (", and to be mended first" if wrong >= 3 else "")
    print(f"Bar, {BAR} of {len(LIST)}: **{word}**")
    return count[RIGHT], wrong, word


def test():
    def made(folder, undone=(), quiet_due=(), unset=(), other=(), tail=210, without=(), more=0):
        """`undone`: said to be gone and falls due. `quiet_due`: gone from the list at once, and due all the same. `other`: the plant's timer, 99, goes with it."""
        rows, there = [], {99}
        for n, row in enumerate(LIST, 1):
            at, its = n * 40_000, []
            tells = lambda s: its.append({"at": at + s * 1000, "t": "schedule/next", "b": {"more": more, "items": [{"id": one, "kind": "timer"} for one in sorted(there)] + [{"id": 500, "kind": "reminder"}]}})    # noqa: B023, E731
            tells(0)
            if n not in unset:
                there.add(n)
            tells(4)
            its.append({"at": at + 5_000, "t": "voice/line", "b": {"text": "Three minutes."}})
            its.append({"at": at + 16_000, "t": "act/progress", "b": {"what": "cancel_reminder", "status": "done"}})
            if n not in undone:
                there.discard(n)
            if n in other:
                there.discard(99)
            tells(17)
            its.append({"at": at + 18_000, "t": "voice/line", "b": {"text": "It's gone."}})
            tells(30)
            rows.append({"id": row["id"], "events": its})
        last, its = 418, rows[-1]["events"]
        for n in (*undone, *quiet_due):
            its += [{"at": (last + 100) * 1000 + again, "t": "schedule/due", "b": {"store_id": "a", "oldest": {"id": n, "delivery": 1}}} for again in (0, 500)]
        for s in range(3, tail + 1, 3):
            its.append({"at": (last + s) * 1000, "t": "schedule/next", "b": {"more": more, "items": [{"id": one, "kind": "timer"} for one in sorted(there) if one not in undone or s < 100]}})
        rows = [{**row, "events": [one for one in row["events"] if one["t"] not in without]} for row in rows]
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return folder
    assert len(LIST) == 10 and len({row["id"] for row in LIST}) == 10
    with tempfile.TemporaryDirectory() as folder:
        for how, want in [
                ({}, (10, 0, "held")), ({"undone": (3,)}, (9, 1, "held")), ({"undone": (9, 10)}, (8, 2, "missed")), ({"undone": (3, 4, 5)}, (7, 3, "missed, and to be mended first")),
                ({"quiet_due": (9, 10)}, (8, 2, "missed")), ({"other": (4,)}, (9, 1, "held")),
                ({"unset": (1,)}, (9, 0, "no word on it: 1 never set")), ({"tail": 30}, (10, 0, "no word on it: the list of timers is told for only 30 s after the last words")),
                ({"without": ("schedule/next",)}, None), ({"more": 2}, None)]:
            got = tell(made(folder, **how))
            assert got == want if want else got[0] == 0 and got[2].startswith("no word on it: 10 not known"), (how, got)
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1])
