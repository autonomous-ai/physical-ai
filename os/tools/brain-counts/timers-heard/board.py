#!/usr/bin/env python3
"""`pai-schedule` by the board's own words, "Never misses one, to the second, also after a restart", in the four kinds no real lamp had played by 29 Dec (`board23.json`):
minutes, a clock time, every day, after a restart. (`timers12`, `pairs12.json` and `gone10` have seconds, two at once and cancelled.) No model.

    python3 -B board.py FOLDER...     folders with the list's `cases.jsonl` (or `.gz`): {id, events: [{at, t, b}]}; one list may be played in parts
    python3 -B board.py --test

**To be typed, with two things a list has not needed before:** `{clock}` in a line is the next whole minute at least 45 s away as the line is typed, said as `4:12 pm`; and in `again-1` to `-3`
**`pai-schedule` alone is begun anew `restart` seconds into the case.** The record shows it by itself, as `schedule/due` numbers its messages from 1 on (`over_a_restart.py`); a {"at": ms, "t": "restarted", "b": {}} in the case goes before that. Without either those four are not known.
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

**`again7.json`** begins `pai-schedule` anew seven times more, with one timer of ninety seconds in each: a case is an occasion (the PM, 30 Dec, 8202193815), so a kind wants ten of them. The four timers of `again-1` stand for one restart.
**Bar, set before any run:** a kind has ten occasions, and in 9 of 10 all that was set is right. A case that wasn't played is said to be missing. The first play of a case counts, and a second is said to be there.
It prints numbers, and what the lamp said where one isn't right."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

from over_a_restart import FIRST_FEW, begun_anew

HERE = pathlib.Path(__file__).resolve().parent
LIST = [row for name in ("board23.json", "again7.json") for row in json.loads((HERE / name).read_text(encoding="utf-8"))]
RIGHT, WRONG, UNKNOWN = "right", "wrong", "not known"
ENOUGH = 10
CLOSE_MS, LATE_MS, BY_THE_RECORD_MS, SAID_WITHIN_MS, HOUR_MS, DAY_MS = 1_500, 1_000, 2_000, 15_000, 3_600_000, 86_400_000
CLOCK = re.compile(r"\b(\d{1,2}):(\d\d) (am|pm)\b", re.I)


def cases(folders):
    """The first play of each case, and the names of those that were played again."""
    first, again, plays = {}, [], []
    for folder in folders:
        path = pathlib.Path(folder) / "cases.jsonl"
        with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
            plays += [json.loads(line) for line in rows if line.strip()]
    # By the lamp's clock, whatever the order the folders are named in; one that doesn't say when it was comes first.
    for row in sorted(plays, key=lambda play: play.get("a") or min((one["at"] for one in play.get("events") or []), default=0)):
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
    # Only the sixteen soonest stand in it: behind such a list, when something was set can't be told.
    partly = [one["at"] for one in events if one["t"] == "schedule/next" and one["b"].get("more")]
    lines = [(one["at"], one["b"]["text"]) for one in events if one["t"] == "voice/heard" and one["b"].get("finished", True) and one["b"].get("text")]
    if played.get("said") is not None:
        lines = [(one["from"], one["words"]) for one in played["said"] if not one.get("refused")]
    # A reminder told in its own words, when the model has none in time, is signed by `pai-mind` as a skill's line (30 Dec, 6:33).
    said = [(one["at"], one["b"]["text"]) for one in events if one["t"] == "voice/line" and one["b"].get("text") and (one["b"].get("by", "lamp") == "lamp" or one["b"].get("own") == "reminder")]
    restart = next((one["at"] for one in events if one["t"] == "restarted"), None)
    if restart is None:
        # On the same memory, and with its first message there: else it's a change of memory or a gap in the record.
        restart = next((after["at"] for before, after in begun_anew(events) if after["b"]["stamp"]["sequence"] <= FIRST_FEW and after["b"].get("store_id") == before["b"].get("store_id")), None)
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
        if any(lines[thing["line"]][0] <= at < seen for at in partly):
            return UNKNOWN, "more than the list shows stood on the lamp"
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


def tell(*folders):
    (played, again), found, known, unmatched = cases(folders), {}, set(), []
    print("| | kind | |\n|---|---|---|")
    for row in LIST:
        if row["id"] not in played:
            continue
        one = played[row["id"]]
        hows, asked = judge(row, one)
        # Whatever stands in the list as its first line comes was there before it.
        first = min([line["from"] for line in one.get("said") or []] or [event["at"] for event in one.get("events") or [] if event["t"] == "voice/heard"], default=0)
        known |= new_in([event for event in one.get("events") or [] if event["at"] <= first], set())
        unmatched += [row["id"]] * len(new_in(one.get("events") or [], known | asked))
        known |= new_in(one.get("events") or [], set())
        for kind, how, why in hows:
            found.setdefault(kind, {}).setdefault(row["id"], []).append(how)
            print(f"| {row['id']} | {kind} | {how}{'' if how == RIGHT else ': ' + why} |")
    if again:
        print(f"\nPlayed again, and only the first play read: {', '.join(sorted(set(again)))}")
    if missing := [row["id"] for row in LIST if row["id"] not in played]:
        print(f"\nNot played: {', '.join(missing)}")
    print(f"\nSet, and not matched to any line of ours: {len(unmatched)}{' (' + ', '.join(unmatched) + ')' if unmatched else ''}")
    words = {"unmatched": len(unmatched)}
    for kind, by_case in found.items():
        hows = [how for one in by_case.values() for how in one]
        whole = sum(all(how == RIGHT for how in one) for one in by_case.values())
        unknown = hows.count(UNKNOWN)
        lost = sum(any(how not in (RIGHT, UNKNOWN) for how in one) for one in by_case.values())
        few = len(by_case) < ENOUGH
        # So many surely wrong that what isn't known can't change it any more.
        word = "missed" if not few and lost > 0.1 * len(by_case) else "no word on it" if unknown else f"too few, {ENOUGH} make a kind" if few else "held" if whole >= 0.9 * len(by_case) else "missed"
        words[kind] = (whole, len(by_case), word.split(",")[0])
        print(f"\n{kind}: all right in {whole} of {len(by_case)} cases, {hows.count(RIGHT)} of {len(hows)} things{f', {unknown} not known' if unknown else ''}. **{word}**")
    return words


def test():
    assert [asked_minute(text) for text in ("at 4:12 pm to", "at 12:05 am", "at 12:05 PM", "at four")] == ["16:12", "00:05", "12:05", None]

    def made(folder, never=(), late=(), mute=(), nameless=(), gone_tomorrow=(), off=(), twice=(), restarted=True, cut=(), behind=0, before_it=None, says="Now {}.", tomorrow=(), silent_first=(), typed=False, scrap=(), taken=(), only=None, pile=(), later=0, signed=None, numbered=False):
        rows, number = [], 100
        for n, row in enumerate(LIST):
            zero, its, things = (n + 1 + later) * 1_000_000, [], []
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
                if numbered:
                    fresh = s >= row.get("restart", 1_000)
                    its.append({"at": zero + s * 1000 - 5, "t": "schedule/due", "b": {"store_id": "b" if fresh and numbered == "other" else "a", "stamp": {"sequence": (s - row["restart"] + 1 if fresh else s + 500) + 40 * (fresh and numbered == "gap")}}})
                hidden = row["id"] in pile and s < 30
                its.append({"at": zero + s * 1000, "t": "schedule/next", "b": {"more": 1 if hidden else 0, "items": items[:1] if hidden else items}})
                for number_, thing, _, due in things:
                    if s == due + behind and row["id"] not in never:
                        lag = 3_000 if row["id"] in late else 20
                        its.append({"at": zero + s * 1000 + lag, "t": "schedule/due", "b": {"oldest": {"id": number_, "delivery": 1, "late_by_ms": lag}}})
                        its += [{"at": zero + s * 1000 + 100, "t": "voice/line", "b": {"text": before_it}}] * bool(before_it)
                        if row["id"] not in mute:
                            its.append({"at": zero + s * 1000 + 300, "t": "voice/line", "b": {"text": "Time!" if row["id"] in nameless else says.format(thing["word"])} | (signed or {})})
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
        rows = [one for one in rows if only is None or one["id"].startswith(only)]
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return folder
    assert len(LIST) == 30 and all(len(row["lines"]) == len(row["say"]) for row in LIST)
    kinds = ("a clock time", "minutes", "every day", "after a restart")
    good = {"unmatched": 0} | {kind: (10, 10, "held") for kind in kinds}
    nothing = {kind: (0, 10, "missed") for kind in kinds}
    with tempfile.TemporaryDirectory() as folder:
        clocks = lambda n, word: {"a clock time": (n, 10, word), "minutes": (n, 10, word)}
        for how, want in [({}, {}), ({"never": ("clock-01",)}, clocks(9, "held")), ({"late": ("daily-01", "daily-02")}, {"every day": (8, 10, "missed")}),
                          # The four timers of one restart are one occasion.
                          ({"mute": ("again-1",)}, {"after a restart": (9, 10, "held")}), ({"mute": ("again-1", "again-7")}, {"after a restart": (8, 10, "missed")}), ({"nameless": ("clock-02", "clock-03")}, clocks(8, "missed")),
                          ({"gone_tomorrow": ("daily-04",)}, {"every day": (9, 10, "held")}), ({"off": ("clock-05",)}, clocks(9, "held")),
                          ({"twice": ("daily-06",)}, {"every day": (9, 10, "held")}), ({"restarted": False}, {"after a restart": (0, 10, "no word on it")}),
                          # The new start by the program's own numbers alone; not on another memory, and not where its first message is missing.
                          ({"restarted": False, "numbered": True}, {}), ({"restarted": False, "numbered": "other"}, {"after a restart": (0, 10, "no word on it")}), ({"restarted": False, "numbered": "gap"}, {"after a restart": (0, 10, "no word on it")}),
                          # Mirror PM's five (8188419416), and the pile on the lamp (8199050963).
                          ({"silent_first": ("daily-01", "daily-02")}, {"every day": (8, 10, "missed")}), ({"behind": 10}, nothing), ({"before_it": "It is noon."}, nothing), ({"says": "Pre{}s."}, nothing),
                          ({"tomorrow": ("clock-01", "clock-02", "clock-03")}, clocks(7, "missed")), ({"pile": ("again-2",)}, {"after a restart": (9, 10, "no word on it")}),
                          # In writing no line is in voice/heard, and a scrap that sets one of its own changes no kind and is shown.
                          ({"typed": True}, {}), ({"typed": True, "never": ("clock-01",), "scrap": ("clock-01", "daily-02")}, clocks(9, "held") | {"unmatched": 2}),
                          ({"typed": True, "taken": ("daily-03",)}, {"every day": (9, 10, "held")}),
                          ({"cut": ("clock-07",)}, clocks(9, "no word on it")),
                          # In the reminder's own words, and a skill's line that is no reminder.
                          ({"signed": {"by": "skill", "own": "reminder"}}, {}), ({"signed": {"by": "skill"}}, nothing),
                          # Mirror PM's (8202800155): two surely lost are lost, whatever a third is.
                          ({"cut": ("clock-07",), "never": ("clock-01", "clock-02")}, clocks(7, "missed")), ({"cut": ("clock-07",), "never": ("clock-01",)}, clocks(8, "no word on it"))]:
            got = tell(made(folder, **how))
            assert got == good | want, (how, got)
        # Played in parts: what is missing is no fault, and fewer than ten are too few.
        with tempfile.TemporaryDirectory() as second:
            assert tell(made(folder, only="clock"), made(second, only="again")) == {"unmatched": 0} | {kind: good[kind] for kind in ("a clock time", "minutes", "after a restart")}
            assert tell(made(folder, only="again-1")) == {"unmatched": 0, "after a restart": (2, 2, "too few")}
        # The first play is the earlier one, in whichever order the two are named.
        with tempfile.TemporaryDirectory() as second:
            bad, clean = made(folder, only="again", mute=("again-1", "again-7")), made(second, only="again", later=100)
            assert tell(bad, clean) == tell(clean, bad) == {"unmatched": 0, "after a restart": (8, 10, "missed")}
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(*sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
