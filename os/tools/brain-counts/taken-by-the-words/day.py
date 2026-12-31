#!/usr/bin/env python3
"""How many lines with no name in them did the lamp take for itself by their words, over a day among people?

    day.py {the sorted day of one date} 2026-12-29 08:02-14:53 15:22-17:49      half a minute, one pass; no model
    day.py {a folder of the bus, a file for each topic} 2026-12-31 13:30-14:30
    day.py --test

Reads `hearing/line`, `call/verdict` and `voice/line` alone. Prints numbers, never a word, a name or a line's id.

What it's for: a list of twenty can't see this fault. On 29 December, on build 9f9ff6e4af, a bare word or two was taken in 21 of 1,151 lines, 1.8 in 100, so twenty of them make not half a miss; a morning among people
makes some 1,100. **The bar for the days after (Builder 4, #13122, 29 December): at most 10 of some 1,100.** The last line says how likely as few would be if nothing had changed.

What counts: a line with words, not called by its name (by no verdict on it), whose last word of the lamp was over for 30 s and more as it ended. *Taken* is a verdict "for me" at any pause of it, also one taken back
later. *On a day with a second lamp in the room* (30 December, hear-m2 on #13165, 8204799019) all of it stands twice, with that lamp's lines and without, told by their words; the bar is for the table without. What it doesn't say: whether a line was meant for the lamp. On 29 December two readers found no bare word of this kind meant, and 5 of 8 longer lines; so for the longer ones somebody has to read."""
import base64
import collections
import datetime
import gzip
import json
import lzma
import math
import pathlib
import re
import sys
import tempfile

TOPICS = ('"hearing/line"', '"call/verdict"', '"voice/line"', '"act/progress"')
ICT = datetime.timezone(datetime.timedelta(hours=7))
BEFORE = (21, 1151)
LENGTHS = ("one or two words", "three to six", "seven and more")


# A second lamp's sentences for trouble: hear-m2's rule, and the words of Hear 2's `other_lamp.py`. For counts alone, never for a lamp.
ITS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
KEY = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def is_its(words):
    said = re.findall(r"[a-z']+", words.lower().replace("’", "'"))
    return bool(said) and sum(word in ITS for word in said) / len(said) >= 0.75 and bool(KEY & set(said))


def read(lines):
    """How long each line heard is, its verdicts, when each word of the lamp was over, and which lines a second lamp said."""
    heard, verdicts, said, over, answered, its = {}, {}, {}, {}, set(), {}
    for text in lines:
        if not any(topic in text[:80] for topic in TOPICS):
            continue
        row = json.loads(text)
        topic, at, of = row["t"], row["at"], row["b"]
        if topic == "hearing/line" and of.get("words"):
            heard[of["line"]] = len(re.findall(r"[\w'-]+", of["words"]))
            its[of["line"]] = is_its(of["words"])
        elif topic == "call/verdict" and of.get("line"):  # one that calls it by hand has none
            ended = at - (row["at_us"] - (of.get("ended_us") or row["at_us"])) / 1000
            verdicts.setdefault(of["line"], []).append((at, ended, of))
        elif topic == "voice/line" and of.get("by") == "lamp":
            said[of["ask"]] = at
            if of.get("answers"):
                answered.add(of["answers"])
        elif topic == "act/progress" and of.get("what") == "say" and of.get("status") in ("done", "stopped"):
            over[of["id"]] = at
    return heard, verdicts, sorted(over.get(ask, at) for ask, at in said.items()), answered, {line for line, is_one in its.items() if is_one}


def opened(path):
    packed = {".gz": gzip.open, ".xz": lzma.open}.get(pathlib.Path(path).suffix, open)
    return packed(path, "rt", encoding="utf-8")


def rows_of(path):
    """The rows as `read` takes them, of a day in one file or of a folder with a file for each topic, `hearing_line.jsonl.gz`."""
    if not pathlib.Path(path).is_dir():
        with opened(path) as file:
            yield from file
        return
    rows = []
    for topic in (topic.strip('"') for topic in TOPICS):
        found = sorted(pathlib.Path(path).glob(topic.replace("/", "_") + ".jsonl*"))
        if not found:
            sys.exit(f"{path}: no {topic}, so no count")
        with opened(found[0]) as file:
            for row in map(json.loads, file):
                head = row["header"]
                body = row["payload"] if "payload" in row else json.loads(base64.b64decode(row["payload_b64"]))
                rows.append((head["at_unix_ms"], {"t": topic, "at": head["at_unix_ms"], "at_us": head["at_us"], "b": body}))
    yield from (json.dumps(row) for _, row in sorted(rows, key=lambda one: one[0]))


def table(record, date, begins, ends, without=frozenset()):
    """(soon or late, how long) → [lines, taken, taken back in the end, answered aloud]"""
    heard, verdicts, over, answered, _ = record
    count = collections.defaultdict(lambda: [0, 0, 0, 0])
    for line, its in verdicts.items():
        last, ended, end = its[-1]
        clock = datetime.datetime.fromtimestamp(last / 1000, ICT)
        if line not in heard or line in without or clock.date().isoformat() != date or not begins <= clock.strftime("%H:%M") < ends:
            continue
        why = {one["called"].get("why") for _, _, one in its}
        if "name" in why:
            continue
        before = [at for at in over if at <= ended][-1:]
        late = not before or ended - before[0] >= 30_000
        long = LENGTHS[0 if heard[line] <= 2 else 1 if heard[line] <= 6 else 2]
        taken = "for_me" in why
        for at, one in enumerate((True, taken, taken and not end["called"].get("open"), taken and line in answered)):
            count[late, long][at] += one
    return count


def as_few(taken, lines):
    """How likely `taken` or fewer of `lines` are, if the rate were that of 29 December: both counts are uncertain, so the
    share of all taken that falls on this side is asked."""
    both, share = taken + BEFORE[0], lines / (lines + BEFORE[1])
    return sum(math.comb(both, n) * share**n * (1 - share) ** (both - n) for n in range(taken + 1))


def show(record, date, stretches, without=frozenset()):
    whole = collections.defaultdict(lambda: [0, 0, 0, 0])
    for stretch in stretches:
        begins, ends = stretch.split("-")
        count = table(record, date, begins, ends, without)
        print(f"{date}, {begins} to {ends}")
        for late in (True, False):
            print(f"  {'30 s and more' if late else 'within 30 s'} after its last word")
            for long in LENGTHS:
                lines, taken, back, aloud = count[late, long]
                print(f"    {long:17} taken {taken:3} of {lines:5}, {100 * taken / max(lines, 1):4.1f} in 100 · taken back in the end {back} · answered aloud {aloud}")
                whole[late, long] = [a + b for a, b in zip(whole[late, long], count[late, long])]
    lines, taken, _, _ = whole[True, LENGTHS[0]]
    if not lines:
        print("NO LINE in these stretches: another date, or a record without these topics?")
        return
    print(f"ALL STRETCHES, a bare word or two, 30 s and more after its last word: taken {taken} of {lines}. On 29 December, 8:02 to 14:53: {BEFORE[0]} of {BEFORE[1]}. As few or fewer by chance alone: {100 * as_few(taken, lines):.0f} in 100.")


def test():
    def row(topic, at, **of):
        return json.dumps({"t": topic, "at": at, "at_us": at * 1000, "b": of})

    noon = int(datetime.datetime(2026, 12, 29, 12, 0, tzinfo=ICT).timestamp() * 1000)
    rows = [row("voice/line", noon, by="lamp", ask="a", text="x", answers="l0"), row("act/progress", noon + 2000, id="a", what="say", status="done")]

    def line(name, after, words, *verdicts):
        rows.append(row("hearing/line", noon + after, line=name, words=words))
        for why, is_open in verdicts:
            rows.append(row("call/verdict", noon + after, line=name, called={"open": is_open, "why": why}, ended_us=(noon + after) * 1000))

    line("l1", 20_000, "one two", ("for_me", True))  # soon
    line("l2", 40_000, "one", ("for_me", True), (None, False))  # late, taken back
    line("l3", 50_000, "one two three", (None, False))
    line("l4", 60_000, "one", ("name", True))  # called: not counted
    line("l5", 32_000, "one", (None, False))  # 30 s to the millisecond: late
    rows.append(row("hearing/line", noon + 70_000, line="l6", words="nobody was asked"))
    rows.append(row("call/verdict", noon + 80_000, called={"open": True}, kind="touch"))
    line("l7", 200_000, "Sorry, ask me again", ("for_me", True))  # a second lamp's
    whole = read(rows)
    assert whole[4] == {"l7"} and table(whole, "2026-12-29", "11:00", "13:00")[True, LENGTHS[1]] == [2, 1, 0, 0]
    assert not is_its("Can you ask Tom about the keys?") and not is_its("just now") and is_its("My thoughts are slow just now.")
    count = table(whole, "2026-12-29", "11:00", "13:00", whole[4])
    assert count[False, LENGTHS[0]] == [1, 1, 0, 0] and count[True, LENGTHS[0]] == [2, 1, 1, 0] and count[True, LENGTHS[1]] == [1, 0, 0, 0], dict(count)
    assert not table(read(rows), "2026-12-30", "11:00", "13:00") and not table(read(rows), "2026-12-29", "12:30", "13:00")
    assert 0.5 < as_few(21, 1151) < 0.6 and as_few(10, 1151) < 0.04 < as_few(12, 1151)
    with tempfile.TemporaryDirectory() as folder:
        files = {topic.strip('"').replace("/", "_"): [] for topic in TOPICS}
        for one in map(json.loads, rows):
            row = {"header": {"at_unix_ms": one["at"], "at_us": one["at_us"]}, "payload_b64": base64.b64encode(json.dumps(one["b"]).encode()).decode()}
            files[one["t"].replace("/", "_")].append(json.dumps(row))
        for (name, lines), pack in zip(files.items(), (gzip.compress, lzma.compress, bytes, gzip.compress)):
            end = {gzip.compress: ".gz", lzma.compress: ".xz", bytes: ""}[pack]
            (pathlib.Path(folder) / f"{name}.jsonl{end}").write_bytes(pack("\n".join(lines).encode()))
        assert table(read(rows_of(folder)), "2026-12-29", "11:00", "13:00") == table(whole, "2026-12-29", "11:00", "13:00")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 4:
        sys.exit(__doc__)
    else:
        path, day, *times = sys.argv[1:]
        whole_day = read(rows_of(path))
        if whole_day[4]:
            print("== WITH A SECOND LAMP'S LINES, for comparison")
        show(whole_day, day, times)
        if whole_day[4]:
            print("== WITHOUT THEM: the bar is for this one")
            show(whole_day, day, times, whole_day[4])
