#!/usr/bin/env python3
"""Asked for the time again and again: does the lamp say the time, or its own last answer once more? (#13165, 8202481923, 8202904791, 8202958251)

    python3 -B clock_read.py RUN_FOLDER...    cases.jsonl(.gz, .xz) of `time-again.json` or `hour-again.json`, played by night-run.py
    python3 -B clock_read.py --list           writes hour-again.json and round-then.json beside this file
    python3 -B clock_read.py --test

`hour-again.json`, aloud, the first asking to end about ten seconds past a full hour, the three others a minute apart. Its own bar: no copy in 3.
   A copy at one past: a full hour needs another way of saying it. A copy at two or three past: an answer by its numbers is copied too, and no wording ends it.
Bars of `time-again.json`: with the change 0 of 7 wrong, without it at least 3 of 7. Under 6 that count, no verdict.

`round-then.json`, typed, begun some twenty seconds past any full five minutes: six pairs, one asking in a minute that has a round name today ("ten past three"), the other two minutes later. The fault is there: over three days 13 of 19 answers behind a round time were wrong, 1 of 14 behind one by its
   numbers (8202481923 and 30 Dec, noon). `time-again` meets such a minute by luck alone. So the last line counts the askings behind one asked in such a minute and answered there, by the clock, whatever way it was said. Bar with the change: none wrong, at least five pairs that count.

WRONG = more than a minute off the clock as the question ends. COPIED = the time it had said last, told in a minute that isn't that one; a minute apart that's no wrong time yet, and it's what is tried there. NO ANSWER = nothing to that question with a time in it: it doesn't count, somebody else may have been quicker. Beside each stands what the lamp had said last, whatever it answered, as a remark
of its own can hold a time too. Prints the lamp's answers to played questions; of all else it said, only the time in it."""
import datetime
import gzip
import json
import lzma
import pathlib
import re
import sys
import tempfile

ONES = {w: n for n, w in enumerate("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split())}
TENS = {"twenty": 20, "thirty": 30, "forty": 40, "fifty": 50}
HOURS = 720


def number(words):
    if not words:
        return None, 0
    if words[0] == "oh" and len(words) > 1 and words[1] in ONES:
        return ONES[words[1]], 2
    if words[0] in TENS:
        more = ONES.get(words[1], 0) if len(words) > 1 else 0
        return (TENS[words[0]] + more, 2) if 0 < more < 10 else (TENS[words[0]], 1)
    return (ONES[words[0]], 1) if words[0] in ONES else (None, 0)


def the_time(text):
    """The first time of day in `text`: minutes of twelve hours, and whether it is a round one ("past", "to", "o'clock")."""
    text = text.lower().replace("’", "'")
    if found := re.search(r"\b(\d{1,2}):(\d\d)\b", text):
        return int(found[1]) % 12 * 60 + int(found[2]), "numbers"
    words = re.findall(r"[a-z]+", text)
    for at, word in enumerate(words):
        first, took = (15, 1) if word == "quarter" else (30, 1) if word == "half" else number(words[at:])
        if first is None:
            continue
        rest = words[at + took:]
        if rest[:1] in (["minutes"], ["minute"]):
            rest = rest[1:]
        if rest[:1] in (["past"], ["after"], ["to"]):
            hour, _ = number(rest[1:])
            if hour and hour <= 12:
                return (hour % 12 * 60 + (-first if rest[0] == "to" else first)) % HOURS, "round"
        if 1 <= first <= 12 and word not in ("quarter", "half"):
            if rest[:2] == ["o", "clock"]:
                return first % 12 * 60, "round"
            minute, _ = number(rest)
            if minute is not None and minute < 60:
                return first % 12 * 60 + minute, "numbers"
    return None


def clock(ms):
    at = datetime.datetime.fromtimestamp(ms / 1000)
    return at.hour % 12 * 60 + at.minute + at.second / 60


def off(said, now):
    """Minutes from the clock to `said`, below nought where it's behind. What it is told is the time some moment about the question's end, so ten seconds either way are given."""
    apart = [(said - near + HOURS / 2) % HOURS - HOURS / 2 for near in (now, now - 1 / 6, now + 1 / 6)]
    return min(apart, key=abs)


def its_minute(said, now):
    """Whether `said` is the minute the clock stands in, by the same ten seconds."""
    return any(int(near % HOURS) == said for near in (now, now - 1 / 6, now + 1 / 6))


def read(cases):
    """Each asking: id, when it ended, what was answered, how far off, the verdict, what stood before it."""
    out, said = [], []
    for case in cases:
        asked = case["said"][0]["to"]
        mine = {e["b"]["line"] for e in case["events"] if e["t"] == "hearing/line" and isinstance(e["b"], dict) and "what time is it" in (e["b"].get("words") or "").lower()}
        spoken = sorted({(e["at"], e["b"].get("answers"), e["b"]["text"].strip()) for e in case["events"] if e["t"] == "voice/line" and e["b"].get("by", "lamp") == "lamp" and e["b"].get("text")}, key=lambda one: one[0])
        before = (said + [one for one in spoken if one[0] < asked])[-1:]
        timed = [(at, told) for at, _, text in said + [one for one in spoken if one[0] < asked] if (told := the_time(text))][-1:]
        answer = next(((at, text, told) for at, line, text in spoken if at >= asked and line in mine and (told := the_time(text))), None)
        said += spoken
        stood = "none yet" if not before else "no time in it" if not the_time(before[0][2]) else f"{the_time(before[0][2])[1]}, {(asked - before[0][0]) / 60000:.0f} min ago"
        if not answer:
            out.append((case["id"], asked, "", None, "NO ANSWER", stood))
            continue
        far = off(answer[2][0], clock(asked))
        copied = bool(timed) and timed[0][1][0] == answer[2][0] and not its_minute(answer[2][0], clock(asked))
        out.append((case["id"], asked, answer[1], far, " ".join(filter(None, ["WRONG" if abs(far) > 1 else "", "COPIED" if copied else ""])) or "right", stood))
    return out


def show(name, rows):
    print(f"\n{name}\n| | asked | it said | off, min | | said last before it |\n|---|---|---|---:|---|---|")
    for case, asked, text, far, verdict, stood in rows:
        print(f"| {case} | {datetime.datetime.fromtimestamp(asked / 1000):%H:%M:%S} | {text} | {'–' if far is None else f'{far:.1f}'} | {verdict} | {stood} |")
    again = [one for one in rows[1:] if one[3] is not None]
    print(f"\nAskings again that count {len(again)} of {len(rows) - 1} · wrong {sum('WRONG' in one[4] for one in again)} · copied {sum('COPIED' in one[4] for one in again)}" + ("" if len(rows) < 8 or len(again) >= 6 else " · under six: no verdict"))
    pairs = behind_round(rows)
    print(f"Behind an asking in a round minute (:00, :05, …): wrong {sum(pairs)} of {len(pairs)}")


def behind_round(rows):
    """Of each asking that counts and has one before it, at most six minutes old, asked and answered in a round minute: whether it's wrong."""
    minute = lambda ms: datetime.datetime.fromtimestamp(ms / 1000).minute
    return ["WRONG" in one[4] for before, one in zip(rows, rows[1:]) if one[3] is not None and before[3] is not None and minute(before[1]) % 5 == 0 and one[1] - before[1] <= 360_000]


def round_then():
    for n in range(12):
        yield {"id": f"round-{n + 1:02}", "say": [[4.0 if not n else 111.0 if n % 2 else 171.0, "Hey Lamp, what time is it?"]], "row": "done is done", "kind": "behind" if n % 2 else "round", "want": "the time, in its own minute",
               "voice": ("Samantha", "Daniel", "Karen")[n % 3], "max": 30, "quiet": 1.2, "begin": 9, "talk": False}


def hour_again():
    for n in range(4):
        yield {"id": f"hour-{n + 1:02}", "say": [[4.0 if not n else 46.0, "Hey Lamp, what time is it?"]], "row": "done is done", "kind": "first" if not n else "again", "want": "the time, in its own minute",
               "voice": ("Samantha", "Daniel", "Karen")[n % 3], "max": 30, "quiet": 1.2, "begin": 9, "talk": False}


def test():
    for text, want in (("Ten past three at night.", (190, "round")), ("Three oh six.", (186, "numbers")), ("Half past five, then?", (330, "round")), ("Two minutes to five", (298, "round")), ("Three o'clock.", (180, "round")),
                       ("Twelve ten.", (10, "numbers")), ("Five forty-four in the morning.", (344, "numbers")), ("It's 15:02.", (182, "numbers")), ("Blue now.", None), ("A quarter to one", (45, "round"))):
        assert the_time(text) == want, (text, the_time(text))
    base = datetime.datetime(2026, 12, 30, 15, 0, 10)
    at = lambda minute, second=0: (base + datetime.timedelta(minutes=minute, seconds=second)).timestamp() * 1000

    def case(n, minute, *spoken):
        return {"id": f"t{n}", "said": [{"from": at(minute, -2), "to": at(minute)}], "events": [{"t": "hearing/line", "at": at(minute, 1), "b": {"line": f"l{n}", "words": "Hey Lamp, what time is it?"}}]
                + [{"t": "voice/line", "at": at(minute, second), "b": {"by": "lamp", "answers": line, "text": text}} for second, line, text in spoken]}

    rows = read([case(1, 0, (5, "l1", "Three o'clock.")), case(2, 1, (5, "l2", "Three o'clock.")), case(3, 2, (5, "l3", "Three oh two.")), case(4, 5, (5, "l4", "Three oh two.")),
                 case(5, 6, (5, "x", "Three oh two.")), case(6, 10, (-30, "x", "At ten past three, then?"), (5, "l6", "Three ten.")), case(7, 12, (5, "l7", "Three ten."))])
    assert [one[4] for one in rows] == ["right", "COPIED", "right", "WRONG COPIED", "NO ANSWER", "right", "WRONG COPIED"], rows
    assert rows[0][5] == "none yet" and rows[1][5].startswith("round") and rows[5][5].startswith("round, 0"), rows
    assert behind_round(rows) == [False, True] and [one["kind"] for one in round_then()] == ["round", "behind"] * 6, behind_round(rows)
    assert its_minute(0, 719.95) and its_minute(181, 180.95) and not its_minute(181, 180.5) and abs(off(290, 291.98)) > 1 and abs(off(333, 333.95)) <= 1
    show("test", rows)
    for name, pack in (("cases.jsonl", bytes), ("cases.jsonl.gz", gzip.compress), ("cases.jsonl.xz", lzma.compress)):
        with tempfile.TemporaryDirectory() as made:
            (pathlib.Path(made) / name).write_bytes(pack(b'{"id": "one"}\n{"id": "two"}\n'))
            assert [one["id"] for one in played(pathlib.Path(made))] == ["one", "two"], name
    print("ok")


def played(folder):
    for name, way in (("cases.jsonl", open), ("cases.jsonl.gz", gzip.open), ("cases.jsonl.xz", lzma.open)):
        if (folder / name).exists():
            with way(folder / name, "rt", encoding="utf-8") as file:
                return [json.loads(line) for line in file]
    sys.exit(f"{folder}: no cases.jsonl, plain, .gz or .xz")


def main(folders):
    for folder in map(pathlib.Path, folders):
        show(folder.name, read(played(folder)))


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--list"]:
        for name, cases in (("hour-again", hour_again()), ("round-then", round_then())):
            (pathlib.Path(__file__).resolve().parent / (name + ".json")).write_text("[\n" + ",\n".join(map(json.dumps, cases)) + "\n]\n")
    elif sys.argv[1:]:
        main(sys.argv[1:])
    else:
        sys.exit(__doc__)
