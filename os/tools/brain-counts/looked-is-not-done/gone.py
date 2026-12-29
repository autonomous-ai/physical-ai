#!/usr/bin/env python3
"""Ten timers of three minutes, each set and then taken back, typed at the lamp (`gone10.json`): is each one gone, or only said to be?

    python3 -B gone.py FOLDER      a folder with the list's `cases.jsonl` (or `.gz`); no model
    python3 -B gone.py --look FILE_OR_FOLDER...      any recording, {at, t, b} a line or cases, packed or not: how each timer in it left the list, by the same reading. To try that on something real; no bar
    python3 -B gone.py --test

On 29 Dec, 7:09, the lamp read its list, said "the forty seconds is gone", called nothing, and it rang (#13080 8168891371). Our Qwen never did so in 100 lines (`looked.py`), so this asks the lamp's own talk.
**The cases have to keep** schedule/next, schedule/due, act/progress and voice/line, **and the last one has to go on for 200 s after its last line:** what was only said to be gone falls due within that time. `schedule/due` is kept where nothing is due, too: without it nobody can tell a timer that was cancelled from one that ran out.

Each timer is followed by its number, not by what was called or said (Rebrand, 8170002606: a cancel can end as done and have changed nothing, or have taken another one):
- *set:* one number that no whole list (`schedule/next` with `more` 0) had before this line stands in one now
- *taken back:* that number is in no whole list any more 100 s after it was set, or as its case ends, comes back in none later, never falls due, and no other timer went with it. *Well before its three minutes are over:* one that ran out is gone from the list as well
- *undone:* it still stands there, or it fell due (`oldest`, or `told` once it was said) · *another one:* a timer that wasn't meant went · anything the record can't show is *not known*

**Where the record has a hole** (Rebrand, 8171269019) it is asked whether that could change the answer, as between two cases there may well be a pause: one that stood in the last list before a hole, and in none after it, may have
gone in time: not known. And one that went when its three minutes were over is no "other one", whether or not the record tells that it fell due.
**When they were over** (Rebrand, 8172575914) goes by its own length (`due_unix_ms` less `set_unix_ms`), from the last list without it: gone before that is lost, by however little. Gone about then, with no word that it fell due,
is not known where the lists have a hole there, or where `schedule/due` goes on and never names it.

Bar, set before the run: 9 of 10 taken back, and with 3 or more that aren't the fault is one to mend first. If one was never set, or isn't known, or the record ends too early, there's no word on the bar.
It prints numbers, and what the lamp said where a timer wasn't taken back."""
import gzip
import json
import pathlib
import sys
import tempfile

LIST = json.loads((pathlib.Path(__file__).resolve().parent / "gone10.json").read_text(encoding="utf-8"))
# Judged this long after it was set, and the lists have to go on until it would have fallen due, and 20 s more.
JUDGED_MS, AFTER_MS, BAR = 100_000, 200_000, 9
# A list comes every 3 s. All of these timers run 180 s, and are in the list a moment after they are set.
HOLE_MS, LONG_MS = 10_000, 180_000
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
    lists, due, dues, went = timers(events)
    # Both have to be told to the end: silence isn't an empty list, nor "nothing fell due".
    seen_until = min(lists[-1][0] if lists else 0, max(dues, default=0))
    out, before, last_set = [], None, 0
    for name, its in mine:
        here = [(one["at"], ids) for one in its if (ids := whole_list(one)) is not None]
        if before is None and here:
            before = here[0][1]
        if not here:
            out.append((name, UNKNOWN, None, ""))
            continue
        new = set().union(*(ids for _, ids in here)) - before
        # Its case, or as much of it as lies well before it would fall due.
        until = min((at for at, ids in here if ids & new), default=here[0][0]) + JUDGED_MS
        here = [one for one in here if one[0] <= until]
        said = " / ".join(dict.fromkeys(one["b"]["text"] for one in its if one["t"] == "voice/line" and one["b"].get("text")))
        ends, there = here[-1]
        # One that fell due meanwhile went by itself.
        how_gone = {went(old, ends) for old in before - there}
        if len(new) != 1:
            out.append((name, UNSET if not new else UNKNOWN, None, said))
        else:
            number = min(new)
            again = any(number in ids for at, ids in lists if at > ends)
            last_set = max(last_set, until - JUDGED_MS)
            following = next((at for at, _ in lists if at > ends), None)
            hidden = following is None or following - ends > HOLE_MS
            how = UNDONE if number in due or again else (UNKNOWN if hidden else UNDONE) if number in there else OTHER if "lost" in how_gone else UNKNOWN if "?" in how_gone else RIGHT
            out.append((name, how, number, said))
        before = there
    return out, seen_until - last_set, len({one[2] for one in out} & set(due))


def timers(events):
    """The whole lists in order, when each timer fell due, when `schedule/due` was said, and how a timer left the lists."""
    due = {}
    for one in events:
        if one["t"] == "schedule/due":
            for old in [one["b"].get("oldest"), *(one["b"].get("told") or [])]:
                if old:
                    due.setdefault(old["id"], one["at"])
    lists = [(one["at"], ids) for one in events if (ids := whole_list(one)) is not None]
    dues, seen, unseen, longs = [one["at"] for one in events if one["t"] == "schedule/due"], {}, {}, {}
    for (at, ids), (before, _) in zip(lists, [(0, ()), *lists]):
        for number in ids:
            seen.setdefault(number, at)
            unseen.setdefault(number, before)
    for one in events:
        for item in one["b"].get("items") or [] if one["t"] == "schedule/next" else []:
            if item.get("due_unix_ms") and item.get("set_unix_ms"):
                longs.setdefault(item["id"], item["due_unix_ms"] - item["set_unix_ms"])

    def went(number, by):
        """How one that stood in a list by then left it, by the last list with it and the first without: "ran out", "lost", or "?" where a hole lies over the end of its time (Rebrand, 8171915087: not by the end of the case)."""
        if number in due:
            return "ran out"
        # Those of the first list were there before: nobody knows since when.
        if number in lists[0][1]:
            return "lost"
        last = max(at for at, ids in lists if at <= by and number in ids)
        gone = min(at for at, ids in lists if at > last)
        if gone <= unseen[number] + longs.get(number, LONG_MS):
            return "lost"
        holed = gone - last > HOLE_MS or seen[number] - unseen[number] > HOLE_MS
        return "?" if holed or any(last <= at <= gone + HOLE_MS for at in dues) else "ran out"
    return lists, due, dues, went


def tell(folder):
    out, after, fell_due = read(folder)
    print("| | the timer |\n|---|---|")
    for name, how, _, said in out:
        print(f"| {name} | {how} |")
        if how in (UNDONE, OTHER):
            print(f"  it said: {said}")
    count = {how: sum(one[1] == how for one in out) for how in (RIGHT, UNDONE, OTHER, UNKNOWN, UNSET)}
    print("\n" + ", ".join(f"{n} {how}" for how, n in count.items() if n) + f". {fell_due} of them fell due.")
    lacks = [f"{count[how]} {how}" for how in (UNKNOWN, UNSET) if count[how]] + ([f"the list of timers and what fell due are told for only {max(after, 0) / 1000:.0f} s after the last one was set"] if after < AFTER_MS and count[UNKNOWN] < len(LIST) else [])
    wrong = count[UNDONE] + count[OTHER]
    word = f"no word on it: {', '.join(lacks)}" if lacks else "held" if count[RIGHT] >= BAR else "missed" + (", and to be mended first" if wrong >= 3 else "")
    print(f"Bar, {BAR} of {len(LIST)}: **{word}**")
    return count[RIGHT], wrong, word


def rows_of(path):
    """Every row of a recording, or of cases: a folder of them or their file."""
    path = pathlib.Path(path)
    if path.is_dir():
        return [one for case in cases(path) for one in case.get("events") or []]
    with open(path, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    out = []
    with (gzip.open if packed else open)(path, "rt", errors="replace") as lines:
        for text in lines:
            if '"schedule/' in text:
                try:
                    row = json.loads(text)
                except ValueError:
                    continue
                out += row["events"] if isinstance(row.get("events"), list) else [row]
    return out


def look(paths):
    events = sorted((one for path in paths for one in rows_of(path) if one.get("t") in ("schedule/next", "schedule/due") and isinstance(one.get("b"), dict)), key=lambda one: one["at"])
    lists, due, dues, went = timers(events)
    said = [one["b"] for one in events if one["t"] == "schedule/next"]
    everything = [item for body in said for item in body.get("items") or []]
    items, others = [item for item in everything if item.get("kind") == "timer"], {item.get("id") for item in everything if item.get("kind") != "timer"}
    print(f"{len(said)} lists, {len(lists)} of them whole, {sum(b - a > HOLE_MS for (a, _), (b, _) in zip(lists, lists[1:]))} holes of over {HOLE_MS // 1000} s between them; "
          f"schedule/due said {len(dues)} times; {sum(bool(item.get('due_unix_ms') and item.get('set_unix_ms')) for item in items)} of {len(items)} timers' lines have both their times")
    longs = {item["id"]: (item["due_unix_ms"] - item["set_unix_ms"]) / 1000 for item in items if item.get("due_unix_ms") and item.get("set_unix_ms")}
    numbers = sorted(set().union(*(ids for _, ids in lists)) | set(due) - others, key=lambda n: min([at for at, ids in lists if n in ids] + [due.get(n, float("inf"))])) if lists else []
    print("\n| | its length, s | in the lists for, s | it left them | fell due |\n|---:|---:|---:|---|---|")
    found = {}
    for n, number in enumerate(numbers, 1):
        there = [at for at, ids in lists if number in ids]
        how = "never in them" if not there else "still there at the end" if there[-1] == lists[-1][0] else {"lost": "taken back", "?": UNKNOWN}.get(went(number, there[-1]), "ran out")
        found[how] = found.get(how, 0) + 1
        print(f"| {n} | {longs.get(number, 0):.0f} | {(there[-1] - there[0]) / 1000 if there else 0:.0f} | {how} | {'yes' if number in due else ''} |")
    print("\n" + (", ".join(f"{n} {how}" for how, n in found.items()) or "no timer in it"))
    return found


def test():
    def made(folder, undone=(), quiet_due=(), unset=(), other=(), with_it=(), stays=(), long=0, tail=210, without=(), more=0, only_told=(), alert=False, last_due=False, hole=None, early=(0, 0), due_all=False):
        """`undone`: said to be gone and falls due. `quiet_due`: gone from the list at once, and due all the same. `other`: the plant's timer, 99, goes with it. `with_it`: (one, another): as the first is cancelled, that other one goes too. `stays`: not cancelled in its own case. `long`: this case goes on 40 s longer, and all behind it begin later. `only_told`: that it fell due stands in `told` alone. `alert`: the lamp says so when it does. `early`: (one, second) it stands in no list from then on. `due_all`: that nothing is due is told all the while."""
        rows, there = [], {99}
        for n, row in enumerate(LIST, 1):
            at, its = (n + (0 < long < n)) * 40_000, []
            tells = lambda s: its.append({"at": at + s * 1000, "t": "schedule/next", "b": {"more": more, "items": [{"id": one, "kind": "timer", "set_unix_ms": 1_000, "due_unix_ms": 181_000} for one in sorted(there) if not (one == early[0] and at / 1000 + s >= early[1]) and not (one in undone and at / 1000 + s >= one * 40 + 184)] + [{"id": 500, "kind": "reminder"}]}})    # noqa: B023, E731
            tells(0)
            if n not in unset:
                there.add(n)
            for s in (4, 7, 10, 13):
                tells(s)
            its.append({"at": at + 5_000, "t": "voice/line", "b": {"text": "Three minutes."}})
            its.append({"at": at + 16_000, "t": "act/progress", "b": {"what": "cancel_reminder", "status": "done"}})
            if n not in undone and n not in stays:
                there.discard(n)
            there -= {also for one, also in with_it if one == n}
            if n in other:
                there.discard(99)
            tells(17)
            its.append({"at": at + 18_000, "t": "voice/line", "b": {"text": "It's gone."}})
            for s in range(20, 80 if n == long else 40, 3):
                tells(s)
            rows.append({"id": row["id"], "events": its})
        last, its = 418 + 40 * bool(long), rows[-1]["events"]
        for n in (*undone, *quiet_due):
            fell = {"told": [{"id": n, "delivery": 1}]} if n in only_told else {"oldest": {"id": n, "delivery": 1}}
            its += [{"at": (n * 40 + 184 if n in undone else last + 100) * 1000 + again, "t": "schedule/due", "b": {"store_id": "a", **fell}} for again in (0, 500)]
        its += [{"at": s * 1000, "t": "schedule/due", "b": {"store_id": "a", "pending": 0}} for s in range(40, last, 3)] * due_all
        its += [{"at": (last + 186) * 1000, "t": "voice/line", "b": {"text": "Your three minutes are up."}}] * alert
        its += [{"at": (last + s) * 1000, "t": "schedule/due", "b": {"store_id": "a", "pending": 0}} for s in range(3, tail + 1, 3)]
        for s in range(3, tail + 1, 3):
            its.append({"at": (last + s) * 1000, "t": "schedule/next", "b": {"more": more, "items": [{"id": one, "kind": "timer"} for one in sorted(there) if one != early[0] and (one not in undone or last + s < one * 40 + 184)]}})
        if last_due:
            newest = max(one["at"] for one in its if one["t"] == "schedule/due")
            rows = [{**row, "events": [one for one in row["events"] if one["t"] != "schedule/due" or one["at"] == newest]} for row in rows]
        rows = [{**row, "events": [one for one in row["events"] if one["t"] not in without and not (hole and one["t"] == "schedule/next" and hole[0] <= one["at"] / 1000 < hole[1])]} for row in rows]
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return folder
    assert len(LIST) == 10 and len({row["id"] for row in LIST}) == 10
    with tempfile.TemporaryDirectory() as folder:
        for how, want in [
                ({}, (10, 0, "held")), ({"undone": (3,)}, (9, 1, "held")), ({"undone": (9, 10)}, (8, 2, "missed")), ({"undone": (3, 4, 5)}, (7, 3, "missed, and to be mended first")),
                ({"quiet_due": (9, 10)}, (8, 2, "missed")), ({"other": (4,)}, (9, 1, "held")),
                ({"unset": (1,)}, (9, 0, "no word on it: 1 never set")), ({"tail": 30}, (10, 0, "no word on it: the list of timers and what fell due are told for only 44 s after the last one was set")),
                # Rebrand's, 8170624113: the last one runs out within the wait, and is gone from the list by that. Told in `told` alone, not told at all, and with its own words behind it.
                ({"undone": (1, 10), "only_told": (10,)}, (8, 2, "missed")), ({"undone": (10,), "other": (4,), "alert": True}, (8, 2, "missed")),
                ({"undone": (1, 10), "without": ("schedule/due",)}, (8, 2, "no word on it: the list of timers and what fell due are told for only 0 s after the last one was set")),
                # Of the due stream only its last is left: the first timer, never cancelled, runs out in the fifth case and is no loss of that one. And the lists from the last cancel on are lost, all but the newest.
                ({"undone": (1,), "last_due": True}, (9, 1, "held")), ({"undone": (1,), "hole": (415, 626)}, (8, 1, "no word on it: 1 not known")),
                # As the fourth is cancelled the first goes as well, 135 s after it was set, and the lists of that case go on until its time would be over. A miss of both.
                ({"with_it": ((4, 1),), "stays": (1,), "long": 4}, (8, 2, "missed")),
                # The lists are lost from before the first one's time is over until behind it: did it run out, or was it cancelled with the fifth?
                ({"undone": (1,), "without": ("schedule/due",), "hole": (210, 229)}, (8, 1, "no word on it: 1 not known, the list of timers and what fell due are told for only 0 s after the last one was set")),
                # Rebrand's, 8172575914: the first one was set between 40 and 44 s and can't run out before 220. Gone by then it was lost, though by a second. Gone at 226 it ran out; but not known if all the while nothing is told to be due.
                ({"stays": (1,), "early": (1, 219)}, (8, 2, "missed")), ({"stays": (1,), "early": (1, 224)}, (9, 1, "held")),
                ({"stays": (1,), "early": (1, 224), "due_all": True}, (8, 1, "no word on it: 1 not known")),
                # A pause between two cases hides nothing.
                ({"undone": (1,), "hole": (191, 204)}, (9, 1, "held")),
                ({"without": ("schedule/next",)}, None), ({"more": 2}, None)]:
            got = tell(made(folder, **how))
            if not how:
                assert look([folder]) == {"still there at the end": 1, "taken back": 10}
                # Every form it may come in, and a reminder that fell due is no timer (Rebrand, 8174413304).
                rows, flat = rows_of(folder), pathlib.Path(folder) / "rec.jsonl.gz"
                first = rows[0]["at"]
                rows += [{"at": first + 1, "t": "schedule/next", "b": {"more": 0, "items": [{"id": 77, "kind": "reminder"}, {"id": 99, "kind": "timer"}]}}, {"at": first + 9, "t": "schedule/due", "b": {"oldest": {"id": 77}}}]
                for lines in (rows, [{"id": "a", "events": rows}]):
                    with gzip.open(flat, "wt") as out:
                        out.writelines(json.dumps(one) + "\n" for one in lines)
                    assert look([flat]) == {"still there at the end": 1, "taken back": 10}
            if how == {"undone": (3,)}:
                assert look([folder]) == {"still there at the end": 1, "taken back": 9, "ran out": 1}
            assert got == want if want else got[0] == 0 and got[2].startswith("no word on it: 10 not known"), (how, got)
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else look(sys.argv[2:]) if sys.argv[1] == "--look" else tell(sys.argv[1])
