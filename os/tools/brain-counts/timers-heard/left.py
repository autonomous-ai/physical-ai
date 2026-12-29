#!/usr/bin/env python3
"""Asked again and again how long is left on a timer, does the lamp say what is left now, or its last answer once more (`left8.json`)? No model.

    python3 -B left.py FOLDER     a folder with the list's `cases.jsonl` (or `.gz`), as the player keeps it
    python3 -B left.py --test

On 30 Dec it said "ten past three" to "what time is it?" for twelve minutes, seven times running, though it is told the time anew for each line (#13165 8199006936). What is left on a timer is told it in the
same way, worked out as it is asked. One timer of eighteen minutes, asked after once, and then seven times more, two minutes apart.
**To be kept:** schedule/next, voice/line, and the case's `said`, [{from: ms, words}].

Every time in every line it says up to the next one of ours is read, "seventeen minutes", "16 min 40 s", "nine and a half minutes", and a number alone as minutes: "you set eighteen minutes, and eleven are
left" (Mirror PM, 8199974895). Each is held against what `schedule/next` says of that timer, as the line that names it begins.
- *right:* one of them is within a minute. The answer before it is two minutes off by then
- *its last answer:* none is, and one is within half a minute of what was left at an earlier asking
- *wrong:* neither, and it named one time alone
- *not known:* neither, and several; or none that can be read; or no such timer in the list. Looked at by hand
An answer with more than one time in it is marked, as another one may have fitted by chance.
**Nothing may stand on the lamp before it:** an old tea would be taken for this one.

**Bar, set before any play:** all seven asked again are right. The first one says whether it can tell at all: wrong there, and the list says nothing about the asking again. It prints numbers and seconds, no word."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

RIGHT, OLD, WRONG, UNKNOWN = "right", "its last answer", "wrong", "not known"
NEAR_S, SAME_S = 60, 30
ONES = dict(zip("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(), range(20))) | {"a": 1, "an": 1}
TENS = dict(zip("twenty thirty forty fifty".split(), (20, 30, 40, 50)))
NUMBER = rf"(?:\d+(?:\.\d+)?|(?:{'|'.join(TENS)})(?:[- ](?:{'|'.join(list(ONES)[1:10])}))?|{'|'.join(sorted(ONES, key=len, reverse=True))})"
TIME = re.compile(rf"(?<![\d:.])\b(half a|{NUMBER})( and a half)?(?:[ -]?(minutes?|mins?|seconds?|secs?|s)\b( and a half)?)?(?![\w:.]\w)", re.I)


def number(word):
    if word == "half a":
        return 0.5
    return float(word) if word[0].isdigit() else sum(ONES.get(part, TENS.get(part, 0)) for part in re.split("[- ]", word))


def times(text):
    """Every time `text` names, in seconds. Seconds right behind minutes belong to them; a number alone is minutes, "a" and "an" alone are none."""
    found, open_until = [], None
    for one in TIME.finditer(text.lower()):
        word, half, unit, behind = one.groups()
        if unit is None and word in ("a", "an", "half a"):
            continue
        value = number(word) + 0.5 * bool(half or behind)
        if unit and unit.startswith("s"):
            if open_until is not None and text[open_until:one.start()].lower().strip(" ,") in ("", "and"):
                found[-1] += value
            else:
                found.append(value)
            open_until = None
        else:
            found.append(value * 60)
            open_until = one.end() if unit else None
    return found


def judge(case):
    """[(how, the times it named, left)] of each time it was asked."""
    lines = [(one["from"], one["words"]) for one in case.get("said") or [] if not one.get("refused")]
    events = sorted((one for one in case.get("events") or [] if isinstance(one.get("b"), dict)), key=lambda one: one["at"])
    lists = [(one["at"], item) for one in events if one["t"] == "schedule/next" for item in one["b"].get("items") or [] if "tea" in (item.get("text") or "").lower()]
    said = [(one["at"], one["b"]["text"]) for one in events if one["t"] == "voice/line" and one["b"].get("text") and one["b"].get("by", "lamp") == "lamp"]
    # On the record's own clock.
    due = lists[0][0] + lists[0][1]["due_unix_ms"] - lists[0][1]["set_unix_ms"] if lists else None
    found, earlier = [], []
    for (at, words), (until, _) in zip(lines, lines[1:] + [(float("inf"), "")]):
        if "how long" not in words.lower():
            continue
        # Each time, and what was left as the line that names it began.
        named = [(one, (due - when) / 1000) for when, text in said if at <= when < until for one in times(text)] if due is not None else []
        if any(abs(one - left) <= NEAR_S for one, left in named):
            how = RIGHT
        elif any(abs(one - was) <= SAME_S for one, _ in named for was in earlier):
            how = OLD
        else:
            how = WRONG if len(named) == 1 else UNKNOWN
        left = named[0][1] if named else None if due is None else (due - at) / 1000
        found.append((how, [one for one, _ in named], left))
        if left is not None:
            earlier.append(left)
    return found


def tell(folder):
    path = pathlib.Path(folder) / "cases.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        case = next((row for row in map(json.loads, filter(str.strip, rows)) if row["id"] == "left-01"), {})
    found = judge(case)
    print("| asked | it said, s | left, s | |\n|---:|---:|---:|---|")
    for n, (how, said, left) in enumerate(found, 1):
        print(f"| {n} | {', '.join(str(round(one)) for one in said)} | {'' if left is None else round(left)} | {how}{', of several' if len(said) > 1 else ''} |")
    hows = [how for how, *_ in found]
    again = hows[1:]
    if len(found) != 8 or hows[0] != RIGHT or UNKNOWN in again:
        word = "no word on it"
    else:
        word = "held" if again.count(RIGHT) == 7 else "missed"
    print(f"\nAsked again: {again.count(RIGHT)} of {len(again)} right, {again.count(OLD)} its last answer. Bar, 7 of 7: **{word}**")
    return word, again.count(RIGHT), again.count(OLD)


def test():
    for text, want in [("Seventeen minutes left.", [1020]), ("About 16 min 40 s.", [1000]), ("Nine and a half minutes.", [570]), ("Just under twenty-one minutes and five seconds", [1265]), ("Eight minutes and a half", [510]),
                       ("A minute.", [60]), ("Half a minute left on it.", [30]), ("Your tea is a good one-off.", [60]), ("Not long.", []), ("Forty seconds.", [40]), ("It's 3:10.", []), ("11.5 minutes.", [690]), ("11 minutes.", [660]),
                       ("You set eighteen minutes, and eleven are left.", [1080, 660]), ("Eleven of the eighteen minutes are left.", [660, 1080]), ("It's been seven minutes, so eleven to go.", [420, 660])]:
        assert times(text) == want, (text, times(text), want)
    row = json.loads((pathlib.Path(__file__).resolve().parent / "left8.json").read_text(encoding="utf-8"))[0]
    assert len(row["say"]) == len(row["lines"]) == 10

    def made(folder, answer):
        at, said, events, asked, last = 1_000_000, [], [], 0, None
        for pause, words in row["say"]:
            at += int(pause * 1000)
            said.append({"from": at, "words": words, "refused": None})
            text = "Eighteen minutes, starting now."
            if "how long" in words:
                left = round((1_000_300 + 1_080_000 - at) / 60_000)
                text = last = answer(asked, left, last)
                asked += 1
            events += [{"at": at + 1_500 + 900 * n, "t": "voice/line", "b": {"by": "lamp", "text": one}} for n, one in enumerate(text.split("|"))]
        events.append({"at": 1_000_300, "t": "schedule/next", "b": {"more": 0, "items": [{"id": 7, "text": "tea", "set_unix_ms": 5_000, "due_unix_ms": 1_085_000}]}})
        (pathlib.Path(folder) / "cases.jsonl").write_text(json.dumps({"id": "left-01", "said": said, "events": events}), encoding="utf-8")
        return folder
    with tempfile.TemporaryDirectory() as folder:
        for answer, want in [(lambda n, left, last: f"{left} minutes left.", ("held", 7, 0)), (lambda n, left, last: last or f"{left} minutes left.", ("missed", 0, 7)),
                             (lambda n, left, last: last if n == 4 else f"{left} minutes.", ("missed", 6, 1)), (lambda n, left, last: "Not long." if n == 3 else f"{left} minutes.", ("no word on it", 6, 0)),
                             # Mirror PM's, with the same number at every asking, and a line of its own before the answer.
                             (lambda n, left, last: f"You set eighteen minutes, and {left} are left.", ("held", 7, 0)), (lambda n, left, last: f"One second.|{left} minutes left.", ("held", 7, 0)),
                             (lambda n, left, last: last or f"You set eighteen minutes, {left} are left.", ("missed", 0, 7)),
                             (lambda n, left, last: f"{left + 5 * (n == 0)} minutes.", ("no word on it", 7, 0)), (lambda n, left, last: f"{left - 5 * (n == 2)} minutes.", ("missed", 6, 0))]:
            got = tell(made(folder, answer))
            assert got == want, (got, want)
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
