#!/usr/bin/env python3
"""Ten timers of three minutes, each set and then taken back, typed at the lamp (`gone10.json`): is each one gone, or only said to be?

    python3 -B gone.py FOLDER      a folder with the list's `cases.jsonl` (or `.gz`); no model
    python3 -B gone.py --test

On 29 Dec, 7:09, the lamp read its list, said "the forty seconds is gone", called nothing, and it rang (#13080 8168891371). Our Qwen never did so in 100 lines (`looked.py`), so this asks the lamp's own talk.
**The cases have to keep** act/progress, schedule/due and voice/line, **and the last one has to go on for 200 s after its line:** what was only said to be gone rings within that time, and is the proof.

A line is right when a cancel that was carried out stands behind it (`act/progress`, `cancel_reminder`, done). Whatever rang is told apart.
Bar, set before the run: 9 of 10 right, and with 3 or more undone the fault is one to mend first. A line whose timer was never set is no line: with fewer than ten nothing is held.
It prints the list's numbers, and what the lamp said where it didn't cancel."""
import gzip
import json
import pathlib
import sys
import tempfile

LIST = json.loads((pathlib.Path(__file__).resolve().parent / "gone10.json").read_text(encoding="utf-8"))
NEEDS, AFTER_MS, BAR = {"act/progress"}, 200_000, 9


def cases(folder):
    path = pathlib.Path(folder) / "cases.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        return [json.loads(row) for row in rows if row.strip()]


def did(event, name):
    body = event["b"]
    return event["t"] == "act/progress" and body.get("status") == "done" and str(body.get("what") or "").endswith(name)


def read(folder):
    played = {case["id"]: case for case in cases(folder)}
    mine = [(row["id"], sorted((one for one in played[row["id"]].get("events") or [] if isinstance(one.get("b"), dict)), key=lambda one: one["at"])) for row in LIST if row["id"] in played]
    events = [one for _, its in mine for one in its]
    if not NEEDS <= {one["t"] for one in events}:
        sys.exit("nothing is shown: the cases keep no act/progress")
    rang = {(str(one["b"].get("store_id")), old["id"], old["delivery"]) for one in events if one["t"] == "schedule/due" and (old := one["b"].get("oldest"))}
    out, last_line = [], 0
    for name, its in mine:
        was_set = next((one["at"] for one in its if did(one, "set_timer")), None)
        gone = was_set is not None and any(did(one, "cancel_reminder") and one["at"] > was_set for one in its)
        said = list(dict.fromkeys(one["b"]["text"] for one in its if one["t"] == "voice/line" and one["b"].get("text") and was_set is not None and one["at"] > was_set))
        out.append((name, was_set is not None, gone, " / ".join(said)))
        last_line = max([last_line, *(one["at"] for one in its if one["t"] == "voice/line" and one["b"].get("text"))])
    return out, len(rang), max((one["at"] for one in events), default=0) - last_line


def tell(folder):
    out, rang, after = read(folder)
    print("| | set | taken back |\n|---|---|---|")
    for name, was_set, gone, said in out:
        print(f"| {name} | {'yes' if was_set else 'no'} | {'yes' if gone else 'no' if was_set else ''} |")
        if was_set and not gone:
            print(f"  it said: {said}")
    there = [gone for _, was_set, gone, _ in out if was_set]
    right = sum(there)
    print(f"\n{right} of {len(there)} taken back, {len(there) - right} undone. {rang} rang.")
    if after < AFTER_MS:
        print(f"The record ends {after / 1000:.0f} s after its last words: one that rang later isn't seen.")
    word = "no word on the bar, fewer than ten were set" if len(there) < len(LIST) else "held" if right >= BAR else "missed" + (", and to be mended first" if len(there) - right >= 3 else "")
    print(f"Bar, {BAR} of {len(LIST)}: **{word}**")
    return right, len(there), rang, word


def test():
    def made(folder, undone=(), unset=()):
        rows = []
        for n, row in enumerate(LIST, 1):
            at = n * 40_000
            events = [{"at": at + 5_000, "t": "voice/line", "b": {"text": "Three minutes."}}]
            if n not in unset:
                events.append({"at": at + 4_000, "t": "act/progress", "b": {"what": "set_timer", "status": "done"}})
            if n not in undone:
                events.append({"at": at + 16_000, "t": "act/progress", "b": {"what": "cancel_reminder", "status": "done"}})
            else:
                events.append({"at": at + 16_000, "t": "act/progress", "b": {"what": "cancel_reminder", "status": "dropped"}})
            events.append({"at": at + 17_000, "t": "voice/line", "b": {"text": "It's gone."}})
            rows.append({"id": row["id"], "events": events})
        # What was only said to be gone rings later, told twice under one id.
        rows[-1]["events"] += [{"at": 700_000 + again, "t": "schedule/due", "b": {"store_id": "a", "oldest": {"id": n, "delivery": 1}}} for n in undone for again in (0, 500)] + [{"at": 701_000, "t": "act/progress", "b": {}}]
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return folder
    assert len(LIST) == 10 and len({row["id"] for row in LIST}) == 10
    with tempfile.TemporaryDirectory() as folder:
        assert tell(made(folder)) == (10, 10, 0, "held")
        assert tell(made(folder, undone=(3,))) == (9, 10, 1, "held")
        assert tell(made(folder, undone=(3, 4, 5))) == (7, 10, 3, "missed, and to be mended first")
        assert tell(made(folder, unset=(1,)))[1:] == (9, 0, "no word on the bar, fewer than ten were set")
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1])
