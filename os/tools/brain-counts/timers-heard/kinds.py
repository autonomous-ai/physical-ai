#!/usr/bin/env python3
"""Three kinds of `pai-schedule` that no real lamp had played by 29 Dec (`kinds20.json`): a reminder with what it is for, how long is left, and a timer that is moved.

    python3 -B kinds.py FOLDER     a folder with the list's `cases.jsonl` (or `.gz`), as `gone.py` reads it; no model
    python3 -B kinds.py --test

**The cases have to keep** schedule/next, schedule/due, voice/line and voice/heard, and go on until 25 s after it was told. How long after its time it is HEARD is `timers_heard.py`'s, over the same recording.

- *a reminder:* one new thing in the list, set for a minute (a second and a half to either side), it fell due once, and the lamp's first words behind that name what it is for
- *moved:* the time it is due went 30 s on (as much to either side), whether under its own number or another's, it fell due at the new time, never at the old one, and none is left over
- *how long is left:* the lamp's first words behind the question tell a time within 2 s of what was left at any moment between the question and those words. **Said in words this can't read, it's shown for a person and is not known**
Anything the record can't show is *not known*, and no case of a kind may be: else there's no word on its bar.

**Bar, set before any run:** 9 of 10 of each kind. It prints numbers, and what the lamp said where a case isn't right."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

LIST = json.loads((pathlib.Path(__file__).resolve().parent / "kinds20.json").read_text(encoding="utf-8"))
RIGHT, WRONG, UNKNOWN = "right", "wrong", "not known"
CLOSE_MS, LEFT_S, BAR, MINUTE_MS, MORE_MS = 1_500, 2.0, 9, 60_000, 30_000
SMALL = {w: n for n, w in enumerate("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split())}
TENS = {w: 10 * n for n, w in enumerate("twenty thirty forty fifty sixty".split(), 2)}


def seconds_in(text):
    """The first time told in it, in seconds: "forty-two seconds", "42 s", "a minute and five seconds"; else None."""
    words, total, now, found = re.findall(r"[a-z]+|\d+", text.lower()), 0, None, False
    for n, word in enumerate(words):
        if word.isdigit():
            now = int(word)
        elif word in TENS:
            now = TENS[word]
        elif word in SMALL:
            now = now + SMALL[word] if now in TENS.values() and words[n - 1] in TENS and SMALL[word] < 10 else SMALL[word]
        elif word in ("a", "an"):
            now = 1
        elif word in ("minute", "minutes", "min") and now is not None:
            total, now, found = total + 60 * now, None, True
        elif word in ("second", "seconds", "sec", "s") and now is not None:
            return total + now
        elif word not in ("and", "more", "or", "about"):
            now = None
            if found:
                return total
    return total if found else None


def cases(folder):
    path = pathlib.Path(folder) / "cases.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        return {row["id"]: row for row in (json.loads(line) for line in rows if line.strip())}


def judge(row, events):
    """{kind: (how, why)} of one case."""
    kinds = ["a reminder"] if row["kind"] == "a reminder" else ["how long is left", "moved"]
    events = sorted((one for one in events if isinstance(one.get("b"), dict)), key=lambda one: one["at"])
    lists = [(one["at"], {item["id"]: item for item in one["b"]["items"]}) for one in events if one["t"] == "schedule/next" and one["b"].get("more") == 0 and isinstance(one["b"].get("items"), list)]
    asked = [one["at"] for one in events if one["t"] == "voice/heard" and one["b"].get("finished", True) and one["b"].get("text")]
    said = [(one["at"], one["b"]["text"]) for one in events if one["t"] == "voice/line" and one["b"].get("text") and one["b"].get("by", "lamp") == "lamp"]
    if not lists or not asked:
        return {kind: (UNKNOWN, "no whole list, or no line heard, in the record") for kind in kinds}
    before = set(next((ids for at, ids in reversed(lists) if at <= asked[0]), lists[0][1]))
    mine = [(at, {n: item for n, item in ids.items() if n not in before}) for at, ids in lists if at > asked[0]]
    first = next((ids for _, ids in mine if ids), None)
    if not first:
        return {kind: (WRONG, "never set") for kind in kinds}
    if len(first) != 1:
        return {kind: (WRONG, f"{len(first)} were set") for kind in kinds}
    number, item = next(iter(first.items()))
    fell = {}
    for one in events:
        for due in [one["b"].get("oldest"), *(one["b"].get("told") or [])] if one["t"] == "schedule/due" else []:
            if due and due["id"] not in before:
                fell.setdefault(due["id"], one["at"])
    # The record's own clock against the wall the list goes by: a timer is set a moment before the first list with it.
    seen = next(at for at, ids in mine if ids)
    wall = lambda at: at - seen + item["set_unix_ms"]    # noqa: E731
    behind = lambda at: next((text for when, text in said if when >= at), None)    # noqa: E731
    length = item["due_unix_ms"] - item["set_unix_ms"]
    if kinds == ["a reminder"]:
        if abs(length - MINUTE_MS) > CLOSE_MS:
            return {"a reminder": (WRONG, f"set for {length / 1000:.0f} s")}
        if not fell:
            return {"a reminder": (UNKNOWN if lists[-1][0] < seen + MINUTE_MS + 5_000 else WRONG, "it isn't told that it fell due")}
        words = behind(min(fell.values()))
        ok = bool(words) and row["word"].lower() in words.lower() and len(fell) == 1
        return {"a reminder": (RIGHT if ok else WRONG, f"it said: {words}")}
    out = {}
    if len(asked) < 3:
        return {kind: (UNKNOWN, f"{len(asked)} of the 3 lines were heard") for kind in kinds}
    words = next(((at, text) for at, text in said if asked[1] <= at < asked[2]), None)
    if not words:
        out["how long is left"] = (WRONG, "it said nothing")
    else:
        told, most, least = seconds_in(words[1]), (item["due_unix_ms"] - wall(asked[1])) / 1000, (item["due_unix_ms"] - wall(words[0])) / 1000
        out["how long is left"] = (UNKNOWN if told is None else RIGHT if least - LEFT_S <= told <= most + LEFT_S else WRONG, f"{least:.0f} to {most:.0f} s were left, it said: {words[1]}")
    after = [ids for at, ids in mine if at >= asked[2] and ids]
    dues = [new["due_unix_ms"] - item["due_unix_ms"] for ids in after for new in ids.values()]
    if not any(abs(on - MORE_MS) <= CLOSE_MS for on in dues):
        out["moved"] = (WRONG, f"its time went {max(dues, default=0) / 1000:.0f} s on")
    elif lists[-1][0] < seen + MINUTE_MS + MORE_MS + 5_000:
        out["moved"] = (UNKNOWN, "the record ends before its new time")
    elif len(fell) != 1:
        out["moved"] = (WRONG, f"{len(fell)} fell due")
    elif min(fell.values()) < seen + MINUTE_MS + MORE_MS - 2 * CLOSE_MS - 2_000:
        out["moved"] = (WRONG, "it fell due at the old time")
    elif mine[-1][1]:
        out["moved"] = (WRONG, "one is left over")
    else:
        out["moved"] = (RIGHT, "")
    return out


def tell(folder):
    played, found = cases(folder), {}
    print("| | kind | |\n|---|---|---|")
    for row in LIST:
        for kind, (how, why) in judge(row, played.get(row["id"], {}).get("events") or []).items():
            found.setdefault(kind, []).append(how)
            print(f"| {row['id']} | {kind} | {how}{'' if how == RIGHT else ': ' + why} |")
    words = {}
    for kind, hows in found.items():
        right, unknown = hows.count(RIGHT), hows.count(UNKNOWN)
        words[kind] = (right, "no word on it" if unknown else "held" if right >= BAR else "missed")
        print(f"\n{kind}: {right} of {len(hows)} right{f', {unknown} not known' if unknown else ''}. Bar, {BAR} of 10: **{words[kind][1]}**")
    return words


def test():
    for text, want in [("Forty-two seconds.", 42), ("About 45 seconds left.", 45), ("A minute and five seconds.", 65), ("One minute.", 60), ("Just under a minute.", 60), ("Thirty-one more seconds.", 31), ("Soon.", None),
                       ("Your tea has forty seconds to go.", 40), ("1 minute 5 s", 65)]:
        assert seconds_in(text) == want, (text, seconds_in(text))

    def made(folder, undone=(), twice=(), says="{left} seconds.", wrong_word=(), cut=(), old=(), other_number=False, deaf=()):
        rows = []
        for n, row in enumerate(LIST, 1):
            at, its, moves = n * 1_000_000, [], row["kind"] != "a reminder"
            its += [{"at": at + int(s * 1000), "t": "voice/heard", "b": {"text": text, "finished": True}} for s, text in row["say"] if n not in deaf]
            for s in range(-3, 125):
                late = moves and s >= 32 and n not in undone
                end = 62 + 30 * late
                items = [{"id": 5, "due_unix_ms": 9_000_000}] + ([{"id": 6 + n + 100 * (other_number and late), "set_unix_ms": 2_000, "due_unix_ms": end * 1000}] if 2 <= s < end else [])
                if n not in cut or s < 40:
                    its.append({"at": at + s * 1000, "t": "schedule/next", "b": {"more": 0, "items": items}})
                    if s == (62 if n in old else end):
                        its.append({"at": at + s * 1000, "t": "schedule/due", "b": {"oldest": {"id": 6 + n + 100 * (other_number and late)}}})
                        its += [{"at": at + s * 1000 + 1, "t": "schedule/due", "b": {"told": [{"id": 900}]}}] * (n in twice)
                        its.append({"at": at + s * 1000 + 300, "t": "voice/line", "b": {"text": "Time!" if n in wrong_word else f"It's time: {row['word']}."}})
            if moves:
                its.append({"at": at + 17_000, "t": "voice/line", "b": {"text": says.format(left=62 - 17)}})
            rows.append({"id": row["id"], "events": its})
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        return folder
    assert len(LIST) == 20 and len({row["id"] for row in LIST}) == 20
    all_right = {"a reminder": (10, "held"), "how long is left": (10, "held"), "moved": (10, "held")}
    with tempfile.TemporaryDirectory() as folder:
        for how, want in [({}, {}), ({"other_number": True}, {}), ({"wrong_word": (1, 2)}, {"a reminder": (8, "missed")}), ({"twice": (3,)}, {"a reminder": (9, "held")}),
                          ({"undone": (11, 12)}, {"moved": (8, "missed")}), ({"old": (13, 14)}, {"moved": (8, "missed")}), ({"twice": (15,)}, {"moved": (9, "held")}),
                          ({"says": "Twenty seconds."}, {"how long is left": (0, "missed")}), ({"says": "Not long."}, {"how long is left": (0, "no word on it")}),
                          ({"cut": (16,)}, {"moved": (9, "no word on it")}), ({"cut": (4,)}, {"a reminder": (9, "no word on it")}),
                          ({"deaf": (5,)}, {"a reminder": (9, "no word on it")})]:
            got = tell(made(folder, **how))
            assert got == all_right | want, (how, got)
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
