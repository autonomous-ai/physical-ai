#!/usr/bin/env python3
"""Our server skips what an ask has in common with an earlier one, but only from the first letter on. For each kind of ask to our Qwen: how much is the same from there, how much could be by order alone, and which piece breaks it?

    same_beginning.py RECORD... [--from "2026-12-31 09:45" --to "2026-12-31 10:45"] [--bar skills=80]
    same_beginning.py --test

RECORD: folders with the thinking's day.*.jsonl, plain, gzip or xz. No model is asked and nothing is written. Each ask is held against the one of its kind before it.
**No word of anybody's is printed:** a piece is named by its label ("The day so far", what stands in front of a colon, or a heading) and only if that label stands in our own source; else by its place alone.

| column | |
|---|---|
| today | letters that are the same from the first one on, of 100, the mean over the asks |
| any of five minutes | the same against the best fitting ask of its kind in the five minutes before: a kind with two pages in turns fits that one, if the server keeps both |
| by order alone | letters of the lines that stood anywhere in the ask before: the most that any order of the same words could reach |
| the order costs | the difference. **More than 10: look at what stands in front** |

`--talk`: the asks of `pai-mind`'s talk as well, whatever model answers them.
`--bar KIND=N`: ends with 1 where a kind has less than N of 100 today, or fewer than 30 asks to tell by. The rule of thumb: what never changes first, then what is only added to, then the moment, and a clock time last.
What it can't say: whether the server still had it (that's its own memory), and the pictures: they stand behind the words, and the record doesn't hold them. Letters, not tokens."""
import argparse, collections, datetime, functools, glob, gzip, json, lzma, os, pathlib, re, statistics, sys, tempfile  # noqa: E401

LATELY = 300_000
ZONE, FEW, COSTS = datetime.timezone(datetime.timedelta(hours=7)), 30, 10
STEP = ("clock", "change")
LABEL = re.compile(r"^[\s#*\-0-9.]*([A-Za-z][A-Za-z' ,\-]{2,48}?)(?=\*{0,2}:|\s*$| \()")


def lines(path):
    with open(path, "rb") as plain:
        first = plain.read(6)
    with (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open)(path, "rb") as file:
        try:
            yield from file
        except EOFError:        # one that was still being written
            return


def read(folders, since, until, talk=False):
    """({kind: [(at_ms, [text of each message])]}, how many were left out as a part of theirs isn't in the record)"""
    parts, asked = {}, {}
    for path in (path for folder in folders for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl*")))):
        for line in lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue
            facts = row.get("facts") or {}
            if row.get("what") == "part":
                parts[row["is"]] = row.get("text") or ""
            elif row.get("what") == "asked" and facts.get("round", 1) == 1 and (talk and row.get("by") == "talker" or "qwen" in str(facts.get("model") or "").lower()) and since <= (row.get("at_ms") or 0) < until:
                cause = str(facts.get("cause") or "no name")
                kind = "thought" if cause in STEP else cause if re.fullmatch(r"[a-z_ ]{1,24}", cause) else "another"
                if row.get("by") == "talker":
                    kind = "talk"
                asked[row.get("id"), row["at_ms"]] = (kind, (row.get("words") or {}).get("messages") or [])

    def text(content):
        if isinstance(content, dict):
            return parts[content["part"]] if "part" in content else content.get("text") or ""
        return content or "" if isinstance(content, str) or not content else "\n".join(map(text, content))
    kinds, missing = collections.defaultdict(list), 0
    for (_, at), (kind, messages) in sorted(asked.items(), key=lambda one: one[0][1]):
        try:
            kinds[kind].append((at, [text(one.get("content")) for one in messages]))
        except KeyError:
            missing += 1
    return kinds, missing


def ours(root):
    """The program's own texts: a label is printed only if it stands in them."""
    return "\n".join(path.read_text(errors="replace") for ending in ("*.rs", "*.md") for path in pathlib.Path(root, "os", "crates").rglob(ending))


def broke(page, other):
    """(letters the same from the first one on, number of the message that differs, place in it), the last two None where nothing differs"""
    had = 0
    for n, one in enumerate(page):
        before = other[n] if n < len(other) else ""
        if one != before:
            at = next((k for k, (a, b) in enumerate(zip(one, before)) if a != b), min(len(one), len(before)))
            return had + at, n, at
        had += len(one)
    return had, None, None


def by_order(page, other):
    """Letters of the lines that stood anywhere in the ask before."""
    left, had = collections.Counter(line for one in other for line in one.split("\n")), 0
    for line in (line for one in page for line in one.split("\n")):
        if left[line]:
            left[line] -= 1
            had += len(line) + 1
    return had


@functools.lru_cache(None)
def stands_in(label, known):
    return bool(re.search(r"(?<![A-Za-z])" + re.escape(label) + r"(?![A-Za-z])", known))


def piece(text, at, known):
    """The label of the line in which the difference lies, or the nearest above it."""
    start = text.rfind("\n", 0, at) + 1
    end = text.find("\n", at)
    above = [text[start:end if end >= 0 else len(text)], *reversed(text[:start].split("\n")[:-1])]
    for far, line in enumerate(above[:200]):
        found = LABEL.match(line)
        if found and stands_in(found[1].strip(), known):
            return ("" if far == 0 else "under ") + f"\"{found[1].strip()}\""
    return "a line without a label of ours"


def measure(asks, known):
    out = []
    for k, ((_, before), (at_ms, page)) in enumerate(zip(asks, asks[1:])):
        size = sum(map(len, page))
        if not size:
            continue
        had, n, at = broke(page, before)
        number = n is not None and n < len(before) and page[n][at:at + 1].isdigit() and before[n][at:at + 1].isdigit()
        out.append((size, had / size, by_order(page, before) / (size + sum(one.count("\n") + 1 for one in page) - sum(one.count("\n") for one in page)),
                    None if n is None else (n, piece(page[n], at, known), number), None if n is None else had / size,
                    max([had, *(broke(page, one)[0] for when, one in asks[:k] if at_ms - when <= LATELY)]) / size))
    return out


def tell(kinds, missing, known, bars):
    held = True
    print(f"{sum(map(len, kinds.values()))} asks{'' if 'talk' in kinds else ' to our Qwen'}; {missing} left out, as a part of theirs isn't in the record\n")
    print("| kind | asks | letters, the middle | **the same from the first letter on, today** | any of five minutes | by order alone | the order costs |\n|---|---:|---:|---:|---:|---:|---:|")
    found = {kind: measure(asks, known) for kind, asks in sorted(kinds.items(), key=lambda one: -len(one[1]))}
    for kind, its in found.items():
        if not its:
            print(f"| {kind} | {len(kinds[kind])} | - | - | - | - | - |")
            continue
        today, best, late = (100 * statistics.mean(one[k] for one in its) for k in (1, 2, 5))
        best = max(best, today)
        word = "" if len(its) < FEW else " **look**" if best - today > COSTS else ""
        print(f"| {kind} | {len(kinds[kind])} | {statistics.median(one[0] for one in its):,.0f} | **{today:.0f}** | {late:.0f} | {best:.0f} | {best - today:.0f}{word if word else ' (few)' if len(its) < FEW else ''} |")
    for kind, its in found.items():
        where = collections.defaultdict(list)
        for one in its:
            if one[3]:
                where[one[3]].append(one[4])
        if where:
            print(f"\n**{kind}**, what breaks it:\n\n| message | piece | times, of {len(its)} | at, of 100 of the ask | |\n|---:|---|---:|---:|---|")
            for (n, name, number), at in sorted(where.items(), key=lambda one: -len(one[1]))[:8]:
                print(f"| {n + 1} | {name} | {len(at)} | {100 * statistics.median(at):.0f} | {'a number: a time or a count' if number else ''} |")
    for kind, bar in bars.items():
        its = found.get(kind) or []
        today = 100 * statistics.mean(one[1] for one in its) if its else 0
        good = len(its) >= FEW and today >= bar
        held &= good
        print(f"\n**{kind}: {today:.0f} of 100, bar {bar:g}: {'held' if good else f'no verdict, {len(its)} asks' if len(its) < FEW else 'MISSED'}**")
    return held


def test():
    import contextlib, io  # noqa: E401
    known = 'format!("The time: {}", now); "The day so far:" "# What you are" "On offer:"'
    fixed, words = "# What you are\n" + "A lamp. " * 500, "Peter's secret: he snores"

    def play(asks, bars=None):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            held = tell({"skills": [(n, page) for n, page in enumerate(asks)]}, 0, known, bars or {})
        assert "Peter" not in said.getvalue() and "snores" not in said.getvalue(), said.getvalue()
        return held, said.getvalue()
    clock = [f"The time: {n + 100}\n" for n in range(40)]
    held, said = play([[one + fixed, words] for one in clock], {"skills": 80})
    assert not held and "MISSED" in said and "**look**" in said and '"The time"' in said and "a number" in said, said
    held, said = play([[fixed, words + "\n" + one] for one in clock], {"skills": 80})
    assert held and "**look**" not in said and "MISSED" not in said, ("the same words, the time at the end", said)
    held, said = play([[fixed + "\nOn offer: " + "ab"[n % 2] * 9 + "\n" + "z" * 4_000, words] for n in range(40)])
    assert '| 1 | "On offer" | 39 |' in said and "**look**" in said, said
    held, said = play([[fixed, f"{words} {'ab'[n % 2]}"] for n in range(40)])
    assert "a line without a label of ours" in said, ("a person's words in front of a colon are no label", said)
    held, said = play([[("Now look.", "Now compare.")[n % 2] + fixed] for n in range(40)])
    assert "| **0** | 97 |" in said, ("two pages in turns: against the last nothing, against the last but one all, but for the first", said)
    held, said = play([[fixed]] * 12, {"skills": 80})
    assert not held and "no verdict, 11 asks" in said, said
    held, said = play([[fixed]] * 40, {"skills": 80, "look": 50})
    assert not held and "look: 0 of 100" in said, ("a kind that isn't there is no kind that's good", said)
    assert broke(["ab", "cd"], ["ab", "cx"]) == (3, 1, 1) and broke(["ab"], ["ab", "c"]) == (2, None, None) and broke(["abc"], ["ab"]) == (2, 0, 2) and broke(["a", "b"], ["a"]) == (1, 1, 0)
    assert by_order(["b\na"], ["a\nb"]) == 4 and by_order(["a\na"], ["a\nb"]) == 2
    rows = [{"what": "part", "is": "p", "text": "opening"}]
    for n, (part, cause, model, turn) in enumerate((("p", "clock", "qwen", 1), ("p", "change", "Qwen", 1), ("gone", "clock", "qwen", 1), ("p", "skills", "qwen", 2), ("p", "skills", "other", 1), ("p", "skills", "qwen", 1))):
        rows.append({"by": "stream", "id": f"s{n}", "at_ms": 1_000 * n, "what": "asked", "facts": {"round": turn, "cause": cause, "model": model}, "words": {"messages": [{"role": "system", "content": [{"part": part}, "x"]}]}})
    rows.append({"by": "talker", "id": "t1", "at_ms": 5_500, "what": "asked", "facts": {"cause": "line", "model": "other"}, "words": {"messages": [{"role": "user", "content": "x"}]}})
    text = "\n".join(map(json.dumps, rows)).encode() + b'\n{"cut'
    for name, pack in (("day.1.jsonl", bytes), ("day.1.jsonl.gz", gzip.compress), ("day.1.jsonl.xz", lzma.compress)):
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, name).write_bytes(pack(text))
            kinds, missing = read([folder], 0, 10_000)
            assert missing == 1 and {kind: len(its) for kind, its in kinds.items()} == {"thought": 2, "skills": 1} and kinds["thought"][0][1] == ["opening\nx"], (name, kinds)
            assert not read([folder], 6_000, 10_000)[0] and "talk" not in kinds and len(read([folder], 0, 10_000, True)[0]["talk"]) == 1
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("records", nargs="*")
    given.add_argument("--from", dest="since", default="2026-01-01 00:00")
    given.add_argument("--to", dest="until", default="2099-01-01 00:00")
    given.add_argument("--bar", action="append", default=[])
    given.add_argument("--talk", action="store_true", help="the asks of pai-mind's talk as well, whatever model answers them")
    given.add_argument("--source", default=pathlib.Path(__file__).resolve().parents[4])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.records:
        sys.exit("which record?")
    at = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000  # noqa: E731
    kinds, missing = read(given.records, at(given.since), at(given.until), given.talk)
    if not kinds:
        sys.exit("no ask to our Qwen in that time")
    bars = {kind: float(bar) for kind, bar in (one.split("=") for one in given.bar)}
    sys.exit(0 if tell(kinds, missing, ours(given.source), bars) else 1)


if __name__ == "__main__":
    main()
