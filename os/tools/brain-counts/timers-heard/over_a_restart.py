#!/usr/bin/env python3
"""Does `schedule/due` still say the same once `pai-schedule` has been begun anew? One row of the topic's kind "begun anew", by what it says; whether each message arrives is `every_topic.py`'s. No model.

    python3 -B over_a_restart.py FOLDER_OR_FILE...     a play's folder with `bus.jsonl` ({at, t, b}), or files of `pai-bus record` ({header, payload_b64}); packed or not
    python3 -B over_a_restart.py --test

**A new start stands in the record by itself:** the program numbers its messages from 1 on (`stamp.sequence`), so a number that falls back to the first few is a new start. Nobody has to write down when.
Left out, and said how many: a new start on another memory (`store_id`), which is a change of memory; and one behind which the first message isn't in the record, a gap of the recorder's.

A new start is *right* when all of this is so:
- it was silent for no longer than the topic itself allows, 3 s: from then on its readers take it for gone
- its first message says `ready`, or one within those 3 s does
- `revision`, the count of what was changed, hasn't fallen
- what was due and not told yet is still due, by its number and delivery, or stands among the told
- nothing told is due again: no number and delivery that stood in `told`
- where `schedule/next` is in the record too: what stood in the list and wasn't due yet is in it again, for the same time. A list that showed only a part before (`more`) isn't held against anything
- that list, sent each second, is back within those 3 s, and whole: without it nobody knows what was lost
- what fell due while the program was down is due behind it, or stands among the told. `schedule/due` names only the oldest and counts the rest (`pending`): as many as it counts and doesn't name aren't called lost
**Shown beside it:** how many had something standing in the list or due. One with nothing set shows only that the program came back.
**Bar, set before it was run on any list:** ten new starts with something set, 9 of 10 right, none that lost something. It prints numbers and times, never a word."""
import base64
import gzip
import json
import pathlib
import sys
import tempfile
import time

LASTING_MS, FIRST_FEW = 3_000, 3
TOPICS = ("schedule/due", "schedule/next")


def events_of(name):
    """[{at, t, b}] of the two topics in a folder or a file, in the order of the lamp's clock."""
    path = pathlib.Path(name)
    if path.is_dir():
        path = next(one for one in (path / "bus.jsonl", path / "bus.jsonl.gz") if one.exists())
    out = []
    with (gzip.open if path.open("rb").read(2) == b"\x1f\x8b" else open)(path, "rt") as rows:
        try:
            for text in rows:
                if '"schedule/' not in text:
                    continue
                try:
                    row = json.loads(text)
                    head = row.get("header")
                    if head and "payload_b64" in row:
                        row = {"at": head["at_unix_ms"], "t": head["topic"], "b": json.loads(base64.b64decode(row["payload_b64"]))}
                except ValueError:
                    continue
                if row.get("t") in TOPICS and isinstance(row.get("b"), dict):
                    out.append(row)
        except EOFError:
            pass  # Packed while it was still being written: read up to there.
    return out


def begun_anew(events):
    """[(the last `schedule/due` before, the first behind)] of each new start of the program."""
    out, last = [], None
    for one in events:
        number = one["t"] == "schedule/due" and (one["b"].get("stamp") or {}).get("sequence")
        if not number:
            continue
        if last and number < last["b"]["stamp"]["sequence"]:
            out.append((last, one))
        last = one
    return out


def notices(body, *fields):
    found = [body.get(field) or [] for field in fields]
    return {(one["id"], one["delivery"]) for its in found for one in (its if isinstance(its, list) else [its])}


def faults(events, before, after):
    """What isn't right at one new start, and whether anything was set."""
    was, now, out = before["b"], after["b"], []
    until = after["at"] + LASTING_MS
    behind = [one["b"] for one in events if one["t"] == "schedule/due" and after["at"] <= one["at"] <= until]
    if after["at"] - before["at"] > LASTING_MS:
        out.append(f"silent for {(after['at'] - before['at']) / 1000:.1f} s")
    if not any(one.get("ready") for one in behind):
        out.append("not ready")
    if now["revision"] < was["revision"]:
        out.append("LOST: an older state")
    due, told = notices(was, "oldest", "skill", "yours"), notices(was, "told")
    later = set().union(*(notices(one, "oldest", "skill", "yours", "told") for one in behind))
    if due - told - later:
        out.append(f"LOST: {len(due - told - later)} that was due")
    if told & notices(now, "oldest", "skill", "yours"):
        out.append("due again though told")
    lists = [one for one in events if one["t"] == "schedule/next" and isinstance(one["b"].get("items"), list)]
    old = next((one for one in reversed(lists) if one["at"] <= before["at"] + 500), None)
    new = next((one for one in lists if after["at"] <= one["at"] <= until), None)
    whole = old and not old["b"].get("more")
    held = whole and new and not new["b"].get("more")
    if whole and old["b"]["items"] and not held:
        out.append("no whole list behind it")
    if held:
        # By the new list's own hour: what fell due while the program was down is `schedule/due`'s to tell.
        known = {number for number, _ in later | told} | {one["id"] for one in new["b"]["items"]}
        silent = [one["id"] for one in old["b"]["items"] if one["due_unix_ms"] <= new["at"] and one["id"] not in known]
        # Those that waited unnamed before the start are none of these.
        waited = was["pending"] - bool(was.get("oldest"))
        unnamed = max(0, max(one["pending"] - bool(one.get("oldest")) for one in behind) - waited)
        if len(silent) > unnamed:
            out.append(f"LOST: {len(silent) - unnamed} that fell due while it was down")
        there = {one["id"]: one["due_unix_ms"] for one in new["b"]["items"]}
        gone = [one["id"] for one in old["b"]["items"] if one["due_unix_ms"] > new["at"] and there.get(one["id"]) != one["due_unix_ms"]]
        if gone:
            out.append(f"LOST: {len(gone)} from the list, or for another time")
    return out, bool(due or (old and old["b"]["items"])), bool(held)


def tell(names):
    # Files of one record may overlap or go on from each other.
    by = {(one["at"], one["t"], (one["b"].get("stamp") or {}).get("sequence")): one for name in names for one in events_of(name)}
    events = sorted(by.values(), key=lambda one: one["at"])
    other = gap = 0
    rows = []
    for before, after in begun_anew(events):
        if before["b"]["store_id"] != after["b"]["store_id"]:
            other += 1
        elif after["b"]["stamp"]["sequence"] > FIRST_FEW:
            gap += 1
        else:
            near = [one for one in events if before["at"] - 5_000 <= one["at"] <= after["at"] + LASTING_MS]
            rows.append((after["at"], after["at"] - before["at"], *faults(near, before, after)))
    for at, silent, wrong, something, held in rows:
        print(f"{time.strftime('%d %b %H:%M:%S', time.gmtime(at / 1000 + 25200))} | silent {silent / 1000:.2f} s | {'something set' if something else 'nothing set'} | "
              f"{'list held against the one before' if held else 'no list to hold'} | {'; '.join(wrong) or 'right'}")
    full = [wrong for *_, wrong, something, _ in rows if something]
    right, lost = sum(not wrong for wrong in full), sum("LOST" in " ".join(wrong) for wrong in full)
    word = "too few" if len(full) < 10 else "held" if right * 10 >= len(full) * 9 and not lost else "missed"
    print(f"**`schedule/due`, begun anew:** {right} of {len(full)} right with something set, {lost} that lost something: {word}. "
          f"With nothing set {sum(not wrong for *_, wrong, something, _ in rows if not something)} of {len(rows) - len(full)}. "
          f"Left out: {other} on another memory, {gap} whose first message isn't in the record")
    return right, len(full), lost, word, len(rows) - len(full), other, gap


def test():
    def due(at, sequence, pending):
        oldest = {"id": 1, "delivery": 1} if pending else None
        return {"at": at, "t": "schedule/due", "b": {"ready": True, "revision": 5, "pending": pending, "oldest": oldest, "stamp": {"sequence": sequence}}}

    def listed(at, items):
        return {"at": at, "t": "schedule/next", "b": {"items": items, "more": False}}
    for was, now, lost in ((2, 3, 0), (2, 2, 1), (1, 1, 1), (0, 0, 1)):
        events = [due(1000, 9, was), listed(1000, [{"id": 30, "due_unix_ms": 2000}]), due(3000, 1, now), listed(3100, [])]
        assert len(faults(events, events[0], events[2])[0]) == lost, "an older one that waits unnamed hides one that is lost"
    def made(folder, starts=10, silent=1_500, **change):
        """`starts` new starts 60 s apart, with one timer standing and one due that is told 5 s behind it; `change` alters what the new program says."""
        rows, number, at, zero = [], 0, 0, 1_800_000_000_000
        for n in range(starts + 1):
            number = change.get("first", 1) if n else 1
            for s in range(60):
                at = zero + n * 60_000 + s * 1000 + (silent - 1000 if n else 0)
                if at >= zero + (n + 1) * 60_000 - 1000:
                    break
                fresh = n and s < 10
                stays = {"id": 7, "due_unix_ms": zero + 10**8 + (change.get("moved", 0) if n else 0)}
                body = {"stamp": {"sequence": number}, "store_id": ("b" if n and change.get("other") else "a") * 32, "revision": 50 + n - (5 if fresh and change.get("older") else 0),
                        "ready": not (fresh and change.get("unready")), "told": [{"id": 3, "delivery": n + 1}] if s > 5 else [{"id": 3, "delivery": n}]}
                if s > 50 or fresh and s <= 5 and not change.get("forgets"):
                    body["oldest"] = {"id": 3, "delivery": n + 2 if s > 50 else n + 1}
                if fresh and change.get("again"):
                    body["oldest"] = {"id": 3, "delivery": n}
                # One that falls due while the program is down.
                falls = [{"id": 100 + n, "due_unix_ms": zero + (n + 1) * 60_000 - 200}] if change.get("falls") and s > 50 else []
                if fresh and s <= 5 and change.get("falls") == "told":
                    body["skill"] = {"id": 99 + n, "delivery": 1}
                if change.get("falls") in ("two", "one of two") and s > 50:
                    falls.append({"id": 200 + n, "due_unix_ms": zero + (n + 1) * 60_000 - 100})
                body["pending"] = int("oldest" in body) + (fresh and s <= 5 and {"two": 2, "one of two": 1}.get(change.get("falls")) or 0)
                behind = fresh and change.get("list")
                rows.append({"at": at, "t": "schedule/due", "b": body})
                if behind != "none":
                    rows.append({"at": at + 1, "t": "schedule/next", "b": {"more": int(behind == "part"), "items": [] if change.get("empties") and n or behind == "part" else [stays, *falls]}})
                number += 1
        pathlib.Path(folder, "bus.jsonl").write_text("\n".join(map(json.dumps, rows)))
        return folder

    def packed(folder):
        source = pathlib.Path(made(folder), "bus.jsonl")
        rows = [json.loads(text) for text in source.read_text().splitlines()]
        with gzip.open(pathlib.Path(folder, "raw.jsonl.gz"), "wt") as file:
            for one in rows:
                file.write(json.dumps({"header": {"at_unix_ms": one["at"], "topic": one["t"]}, "payload_b64": base64.b64encode(json.dumps(one["b"]).encode()).decode()}) + "\n")
        return str(pathlib.Path(folder, "raw.jsonl.gz"))

    for change, want in (({}, (10, 10, 0, "held", 0, 0, 0)), ({"starts": 9}, (9, 9, 0, "too few", 0, 0, 0)), ({"silent": 4_000}, (0, 10, 0, "missed", 0, 0, 0)),
                         ({"unready": True}, (0, 10, 0, "missed", 0, 0, 0)), ({"older": True}, (0, 10, 10, "missed", 0, 0, 0)), ({"forgets": True, "silent": 1_500}, None),
                         ({"again": True}, None), ({"moved": 60_000}, (9, 10, 1, "missed", 0, 0, 0)), ({"empties": True}, None), ({"first": 40}, (0, 0, 0, "too few", 0, 0, 10)),
                         ({"list": "none"}, (0, 10, 0, "missed", 0, 0, 0)), ({"list": "part"}, (0, 10, 0, "missed", 0, 0, 0)),
                         ({"falls": "told"}, (10, 10, 0, "held", 0, 0, 0)), ({"falls": "gone"}, (0, 10, 10, "missed", 0, 0, 0)),
                         ({"falls": "two"}, (10, 10, 0, "held", 0, 0, 0)), ({"falls": "one of two"}, (0, 10, 10, "missed", 0, 0, 0))):
        with tempfile.TemporaryDirectory() as folder:
            got = tell([made(folder, **change)])
            print(change, got)
            if want:
                assert got == want, (change, got, want)
            else:
                assert got[3] == "missed", (change, got)
    with tempfile.TemporaryDirectory() as folder:
        assert tell([made(folder, other=True)])[5] == 1
    with tempfile.TemporaryDirectory() as folder:
        raw = packed(folder)
        assert tell([raw]) == tell([folder]) == tell([raw, folder]) == (10, 10, 0, "held", 0, 0, 0)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1:])
