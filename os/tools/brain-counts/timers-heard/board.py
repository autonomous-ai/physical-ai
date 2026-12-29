#!/usr/bin/env python3
"""`pai-schedule` by the board's own words, "Never misses one, to the second, also after a restart", in the four kinds no real lamp had played by 29 Dec (`board23.json`):
minutes, a clock time, every day, after a restart. (`timers12`, `pairs12.json` and `gone10` have seconds, two at once and cancelled.) No model.

    python3 -B board.py FOLDER     a folder with the list's `cases.jsonl` (or `.gz`): {id, events: [{at, t, b}]}
    python3 -B board.py --test

**To be typed, with two things a list has not needed before:** `{clock}` in a line is the next whole minute at least 45 s away as the line is typed, said as `4:12 pm`; and in `again-1` to `-3`
**`pai-schedule` alone is begun anew `restart` seconds into the case.** The case then keeps {"at": ms, "t": "restarted", "b": {}}; without it those four are not known.
Each pause in `say` counts from the end of the line before it, and a case goes on until the lamp has been quiet for `quiet` seconds, longer than the longest wait for a ring, or until `max`.
**To be kept:** schedule/next, schedule/due, voice/line, and what was asked: the case's own `said`, [{from: ms, words}], as the player keeps it. A line in writing is never in voice/heard
(`timers12` typed, 30 Dec); that is read only where a case has no `said`, and there a line nobody of us said leaves the case not known.

Each thing that is set is followed by itself, and is *right* when all of this is so:
- what its line asked for stands in the list, once, with its word in it, and its time is the one asked for: a second and a half to either side of so many seconds, or the very minute the line named, the next time that comes
- it fell due once, within a second of that time by `schedule/due`'s own word, and within two by the record's clock, which begins no program anew (a list comes each second, so it can't be told closer)
- the first line the lamp begins from then on, within 15 s, has its word in it, as a whole word
- *every day:* it stands in the list again, for a day later
- *after a restart:* it was set before the program was begun anew and fell due after it
Wrong if one of these isn't so; *not known* if the record can't show it. With one not known there's no word on that kind's bar.
**What nobody asked for** is shown with its case and counts in no kind: in `timers12` a scrap of sound set one and another took one away, and the total was right.
How soon after its time it is heard aloud is `timers_heard.py`'s, over the same record.

**Bar, set before any run:** 9 of 10 of each kind, 11 of the 12 after a restart. The first play of a case counts, and a second is said to be there. It prints numbers, and what the lamp said where one isn't right."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

LIST = json.loads((pathlib.Path(__file__).resolve().parent / "board23.json").read_text(encoding="utf-8"))
RIGHT, WRONG, UNKNOWN = "right", "wrong", "not known"
CLOSE_MS, LATE_MS, BY_THE_RECORD_MS, SAID_WITHIN_MS, HOUR_MS, DAY_MS = 1_500, 1_000, 2_000, 15_000, 3_600_000, 86_400_000
CLOCK = re.compile(r"\b(\d{1,2}):(\d\d) (am|pm)\b", re.I)


def cases(folder):
    """The first play of each case, and the names of those that were played again."""
    path, first, again = pathlib.Path(folder) / "cases.jsonl", {}, []
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        for row in (json.loads(line) for line in rows if line.strip()):
            if first.setdefault(row["id"], row) is not row:
                again.append(row["id"])
    return first, again


def has(word, text):
    return bool(re.search(rf"\b{re.escape(word)}\b", text or "", re.I))


def asked_minute(text):
    """The clock time a typed line names, as `HH:MM`; else None."""
    found = CLOCK.search(text)
    return f"{int(found[1]) % 12 + 12 * (found[3].lower() == 'pm'):02}:{found[2]}" if found else None


def new_in(events, known):
    """The numbers of what came into the list in `events` and isn't in `known`."""
    return {item["id"] for one in events if one["t"] == "schedule/next" and isinstance(one.get("b"), dict) for item in one["b"].get("items") or []} - known


def judge(row, played):
    """[(kind, how, why)] of one case, and the numbers of what its lines asked for."""
    events, asked = played.get("events") or [], set()
    events = sorted((one for one in events if isinstance(one.get("b"), dict)), key=lambda one: one["at"])
    lists = [(one["at"], one["b"]["items"]) for one in events if one["t"] == "schedule/next" and one["b"].get("more") == 0 and isinstance(one["b"].get("items"), list)]
    lines = [(one["at"], one["b"]["text"]) for one in events if one["t"] == "voice/heard" and one["b"].get("finished", True) and one["b"].get("text")]
    if played.get("said") is not None:
        lines = [(one["from"], one["words"]) for one in played["said"] if not one.get("refused")]
    said = [(one["at"], one["b"]["text"]) for one in events if one["t"] == "voice/line" and one["b"].get("text") and one["b"].get("by", "lamp") == "lamp"]
    restart = next((one["at"] for one in events if one["t"] == "restarted"), None)
    dues = [(one["at"], one["b"].get("oldest")) for one in events if one["t"] == "schedule/due"]
    old = {item["id"] for item in next((items for at, items in reversed(lists) if lines and at <= lines[0][0]), [])}

    def one_of(thing):
        if not lists or len(lines) != len(row["say"]):
            return UNKNOWN, f"{len(lists)} whole lists and {len(lines)} of {len(row['say'])} lines in the record"
        its = {}
        for at, items in lists:
            for item in items:
                if item["id"] not in old and has(thing["word"], item.get("text")):
                    its.setdefault(item["id"], (at, item))
        asked.update(its)
        if len(its) != 1:
            return WRONG, f"{len(its)} were set"
        number, (seen, item) = next(iter(its.items()))
        if "seconds" in thing:
            off = item["due_unix_ms"] - item["set_unix_ms"] - thing["seconds"] * 1000
            if abs(off) > CLOSE_MS:
                return WRONG, f"set {off / 1000:+.0f} s off"
        else:
            minute = asked_minute(lines[thing["line"]][1])
            if minute is None:
                return UNKNOWN, "no clock time in the typed line"
            if item["due_unix_ms"] % 60_000 or item["due_local"][11:16] != minute:
                return WRONG, f"asked for {minute}, set for {item['due_local'][11:19]}"
            if item["due_unix_ms"] - item["set_unix_ms"] > HOUR_MS:
                return WRONG, f"set for {item['due_local'][:16]}, not for the next {minute}"
        if thing["kind"] == "after a restart" and restart is None:
            return UNKNOWN, "no word of the restart"
        fell = [(at, one["late_by_ms"], one.get("delivery")) for at, one in dues if one and one["id"] == number and one.get("late_by_ms") is not None]
        # The time it was set for, on the record's own clock.
        time = seen + item["due_unix_ms"] - item["set_unix_ms"]
        if not fell and lists[-1][0] < time - CLOSE_MS and number not in {one["id"] for one in lists[-1][1]}:
            return WRONG, "it went from the list before its time"
        if not fell:
            return UNKNOWN if not events or events[-1]["at"] < time + 5_000 else WRONG, "it isn't told that it fell due"
        due_at = fell[0][0] - fell[0][1]
        if fell[0][1] > LATE_MS or len({delivery for *_, delivery in fell}) > 1:
            return WRONG, f"fell due {fell[0][1] / 1000:.1f} s late, {len({delivery for *_, delivery in fell})} time(s)"
        if abs(due_at - time) > BY_THE_RECORD_MS or fell[0][0] - time > BY_THE_RECORD_MS + LATE_MS:
            return WRONG, f"by the record's clock it was told {(fell[0][0] - time) / 1000:.1f} s behind its time"
        if thing["kind"] == "after a restart" and not seen < restart < due_at:
            return UNKNOWN, "it wasn't begun anew between the two"
        words = next((text for at, text in said if due_at <= at <= due_at + SAID_WITHIN_MS), None)
        if not has(thing["word"], words):
            return WRONG, f"it said: {words or 'nothing'}"
        if thing["kind"] == "every day":
            after = [other["due_unix_ms"] - item["due_unix_ms"] for at, items in lists if at > due_at for other in items if other["id"] == number]
            if not after or abs(after[-1] - DAY_MS) > CLOSE_MS:
                return WRONG, "it isn't in the list for the day after"
        return RIGHT, ""
    return [(thing["kind"], *one_of(thing)) for thing in row["things"]], asked


def tell(folder):
    (played, again), found, known, unasked = cases(folder), {}, set(), []
    print("| | kind | |\n|---|---|---|")
    for row in LIST:
        one = played.get(row["id"], {})
        hows, asked = judge(row, one)
        # Whatever stands in the list as its first line comes was there before it.
        first = min([line["from"] for line in one.get("said") or []] or [event["at"] for event in one.get("events") or [] if event["t"] == "voice/heard"], default=0)
        known |= new_in([event for event in one.get("events") or [] if event["at"] <= first], set())
        unasked += [row["id"]] * len(new_in(one.get("events") or [], known | asked))
        known |= new_in(one.get("events") or [], set())
        for kind, how, why in hows:
            found.setdefault(kind, []).append(how)
            print(f"| {row['id']} | {kind} | {how}{'' if how == RIGHT else ': ' + why} |")
    if again:
        print(f"\nPlayed again, and only the first play read: {', '.join(sorted(set(again)))}")
    print(f"\nSet, and asked for by none of our lines: {len(unasked)}{' (' + ', '.join(unasked) + ')' if unasked else ''}")
    words = {"unasked": len(unasked)}
    for kind, hows in found.items():
        right, unknown = hows.count(RIGHT), hows.count(UNKNOWN)
        words[kind] = (right, "no word on it" if unknown else "held" if right >= 0.9 * len(hows) else "missed")
        print(f"\n{kind}: {right} of {len(hows)} right{f', {unknown} not known' if unknown else ''}. **{words[kind][1]}**")
    return words


def test():
    assert [asked_minute(text) for text in ("at 4:12 pm to", "at 12:05 am", "at 12:05 PM", "at four")] == ["16:12", "00:05", "12:05", None]

    def made(folder, never=(), late=(), mute=(), nameless=(), gone_tomorrow=(), off=(), twice=(), restarted=True, cut=(), behind=0, before_it=None, says="Now {}.", tomorrow=(), silent_first=(), typed=False, scrap=(), taken=()):
        rows, number = [], 100
        for n, row in enumerate(LIST):
            zero, its, things = (n + 1) * 1_000_000, [], []
            starts = [sum(pause for pause, _ in row["say"][:k + 1]) for k in range(len(row["say"]))]
            for s, (_, text) in zip(starts, row["say"]):
                its.append({"at": zero + int(s * 1000), "t": "voice/heard", "b": {"text": text.replace("{clock}", "4:12 pm"), "finished": True}})
            for thing in row["things"]:
                number += 1
                set_at = int(starts[thing["line"]]) + 2
                due = set_at + thing["seconds"] if "seconds" in thing else 80
                things.append((number, thing, set_at, due + 5 * (row["id"] in off)))
            wall = 1_800_000_000_000 - 80_000
            for s in range(-2, 250):
                items = [{"id": 1, "text": "old", "due_unix_ms": 1, "set_unix_ms": 0, "due_local": "2027-01-15T09:00"}]
                for number_, thing, set_at, due in things:
                    if (set_at <= s and s < due) or (thing["kind"] == "every day" and s >= due and row["id"] not in gone_tomorrow):
                        items.append({"id": number_, "text": thing["word"], "set_unix_ms": wall + set_at * 1000, "due_unix_ms": wall + due * 1000 + DAY_MS * (s >= due or row["id"] in tomorrow), "due_local": "2027-01-15T16:12"})
                        items += [{**items[-1], "id": number_ + 500}] * (row["id"] in twice)
                if row["id"] in cut and s > 60:
                    continue
                its.append({"at": zero + s * 1000, "t": "schedule/next", "b": {"more": 0, "items": items}})
                for number_, thing, _, due in things:
                    if s == due + behind and row["id"] not in never:
                        lag = 3_000 if row["id"] in late else 20
                        its.append({"at": zero + s * 1000 + lag, "t": "schedule/due", "b": {"oldest": {"id": number_, "delivery": 1, "late_by_ms": lag}}})
                        its += [{"at": zero + s * 1000 + 100, "t": "voice/line", "b": {"text": before_it}}] * bool(before_it)
                        if row["id"] not in mute:
                            its.append({"at": zero + s * 1000 + 300, "t": "voice/line", "b": {"text": "Time!" if row["id"] in nameless else says.format(thing["word"])}})
            if restarted and "restart" in row:
                its.append({"at": zero + row["restart"] * 1000, "t": "restarted", "b": {}})
            if row["id"] in silent_first:
                rows.append({"id": row["id"], "events": [one for one in its if one["t"] != "voice/line"]})
            if row["id"] in scrap:
                its.append({"at": zero + 9_000, "t": "voice/heard", "b": {"text": "Now.", "finished": True}})
                its.append({"at": zero + 9_500, "t": "schedule/next", "b": {"more": 0, "items": [{"id": 9_000 + n, "text": "timer", "set_unix_ms": wall, "due_unix_ms": wall + 50_000, "due_local": "2027-01-15T09:00"}]}})
            if row["id"] in taken:
                # Gone from the list after ten seconds, and the case ends soon after, as `minutes-01` did.
                its = [line for line in its if line["at"] < zero + 15_000]
                for line in its:
                    if line["t"] == "schedule/next" and line["at"] > zero + 10_000:
                        line["b"] = {"more": 0, "items": line["b"]["items"][:1]}
            one = {"id": row["id"], "events": its}
            if typed:
                one["said"] = [{"from": line["at"], "words": line["b"]["text"], "refused": None} for line in its if line["t"] == "voice/heard" and line["b"]["text"] != "Now."]
                one["events"] = [line for line in its if line["t"] != "voice/heard" or line["b"]["text"] == "Now."]
            rows.append(one)
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return folder
    assert len(LIST) == 23 and all(len(row["lines"]) == len(row["say"]) for row in LIST)
    good = {"unasked": 0, "a clock time": (10, "held"), "minutes": (10, "held"), "every day": (10, "held"), "after a restart": (12, "held")}
    nothing = {kind: (0, "missed") for kind in good if kind != "unasked"}
    with tempfile.TemporaryDirectory() as folder:
        for how, want in [({}, {}), ({"never": ("clock-01",)}, {"a clock time": (9, "held"), "minutes": (9, "held")}), ({"late": ("daily-01", "daily-02")}, {"every day": (8, "missed")}),
                          ({"mute": ("again-1",)}, {"after a restart": (8, "missed")}), ({"nameless": ("clock-02", "clock-03")}, {"a clock time": (8, "missed"), "minutes": (8, "missed")}),
                          ({"gone_tomorrow": ("daily-04",)}, {"every day": (9, "held")}), ({"off": ("clock-05",)}, {"a clock time": (9, "held"), "minutes": (9, "held")}),
                          ({"twice": ("daily-06",)}, {"every day": (9, "held")}), ({"restarted": False}, {"after a restart": (0, "no word on it")}),
                          # Mirror PM's five (8188419416).
                          ({"silent_first": ("daily-01", "daily-02")}, {"every day": (8, "missed")}), ({"behind": 10}, nothing), ({"before_it": "It is noon."}, nothing), ({"says": "Pre{}s."}, nothing),
                          ({"tomorrow": ("clock-01", "clock-02", "clock-03")}, {"a clock time": (7, "missed"), "minutes": (7, "missed")}),
                          # In writing no line is in voice/heard, and a scrap that sets one of its own changes no kind and is shown.
                          ({"typed": True}, {}), ({"typed": True, "never": ("clock-01",), "scrap": ("clock-01", "daily-02")}, {"a clock time": (9, "held"), "minutes": (9, "held"), "unasked": 2}),
                          ({"typed": True, "taken": ("daily-03",)}, {"every day": (9, "held")}),
                          ({"cut": ("clock-07",)}, {"a clock time": (9, "no word on it"), "minutes": (9, "no word on it")})]:
            got = tell(made(folder, **how))
            assert got == good | want, (how, got)
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
