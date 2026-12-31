#!/usr/bin/env python3
"""A thought's moment has some 2,700 letters on how things are now (`its_parts.py`, 31 December): which sentences are they, and which fields of "The picture"? For T, step c (8260816815 on #13392). No model, no key.

    python3 -B what_is_now.py RECORD --day 2026-12-31 --from 13:30 --to 14:30
    python3 -B what_is_now.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words and stay where they are. A line is named by its first words only where those stand in the lamp's own program text;** any other counts as "a line of other words", and
nothing of it is printed. Of "The picture" the names of its fields are printed, never what stands in them.

For each: in how many of 100 thoughts, its letters where it stands, its letters for a thought in the middle of all, and how often it stood in the moment before word for word, but for numbers."""
import argparse, collections, contextlib, datetime, io, json, re, sys  # noqa: E401

import with_me

CRATES = with_me.HERE.parents[2] / "crates"
HEADS = ("What you have done lately", "Events since", "Heard since", "A line you were told before", "Notes you asked", "Moments you chose", "What has happened", "What you saw", "The last words here")


def program():
    """The program's own words, in one text."""
    files = [path for name in ("world-text", "thought") for path in sorted((CRATES / name / "src").rglob("*.rs"))]
    # Without the tests and the comments: a name in one of them could be somebody's.
    text = "\n".join(line for file in (re.split(r"#\[cfg\(test\)\]\n(?:pub )?mod ", path.read_text(encoding="utf-8"))[0] for path in files if "test" not in path.stem and "tests" not in path.parts) for line in file.split("\n") if not line.lstrip().startswith("//"))
    return re.sub(r"\s+", " ", re.sub(r"\\\n\s*", "", text))


def name(line, own):
    """The first words of `line` that the program itself wrote, two at the least."""
    words = re.split(r"\s+", line.strip())
    for much in range(min(6, len(words)), 1, -1):
        first = " ".join(words[:much])
        if not re.search(r"[\d\"“”]", first) and first in own:
            return first
    return "a line of other words"


def now(moment):
    """The lines on how things are now: none that is indented, nor a heading whose lines are."""
    lines = moment.split("\n")
    return [line for at, line in enumerate(lines) if line.strip() and not line.startswith((" ", "- ")) and not line.startswith(HEADS)]


def count(moments, own):
    stands, letters, stood = collections.Counter(), collections.defaultdict(list), collections.Counter()
    fields, field_letters = collections.Counter(), collections.Counter()
    before, sums, broken = set(), [], 0
    for moment in moments:
        lines, seen = now(moment), set()
        for line in lines:
            still = re.sub(r"\d+", "0", line)
            if line.startswith("The picture: "):
                try:
                    for field, value in json.loads(line.partition(": ")[2]).items():
                        fields[field] += 1
                        field_letters[field] += len(json.dumps({field: value}, separators=(",", ":"), ensure_ascii=False)) - 1
                except ValueError:
                    broken += 1
            what = name(line, own)
            stands[what] += what not in seen
            seen.add(what)
            letters[what].append(len(line) + 1)
            stood[what] += still in before
        before = {re.sub(r"\d+", "0", line) for line in lines}
        sums.append(sum(len(line) + 1 for line in lines))
    many = len(moments)
    print(f"{many} moments, {sorted(sums)[many // 2]} letters on how things are now in the middle; {broken} pictures that couldn't be read")
    print("\n| begins with | in 100 thoughts | letters, where it stands | letters a thought, over all | stood so before, of 100 |\n|---|---:|---:|---:|---:|")
    for what, each in sorted(letters.items(), key=lambda one: -sum(one[1])):
        if sum(each) / many >= 5:
            print(f"| {what} | {100 * stands[what] / many:.0f} | {sorted(each)[len(each) // 2]} | {sum(each) / many:.0f} | {100 * stood[what] / len(each):.0f} |")
    small = sum(sum(each) for each in letters.values() if sum(each) / many < 5)
    print(f"| *all the others together* | | | {small / many:.0f} | |")
    print("\n| field of \"The picture\" | in 100 thoughts | letters a thought, over all |\n|---|---:|---:|")
    for field, much in field_letters.most_common():
        print(f"| {field} | {100 * fields[field] / many:.0f} | {much / many:.0f} |")
    return letters, field_letters


def moments(folder, since, until):
    parts, out = {}, []
    for row in with_me.rows(folder):
        facts = row.get("facts") or {}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "asked" and facts.get("round", 1) == 1 and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            messages = with_me.of(row, "words", "messages") or []
            text = with_me.told(messages[-1].get("content"), parts) if messages else None
            if text and text.startswith("A new moment"):
                out.append((row["at_ms"], text))
    return [text for _, text in sorted(out)]


def test():
    own = program()
    assert name("Your light now: warm at level 1 of 5, the person's own light.", own).startswith("Your light now")
    assert name("Zebras told Ana a secret.", own) == "a line of other words"
    assert name("Nothing is pushing against your body.", own) == "Nothing is pushing against your body."
    assert "Ana" not in name("In view (Ana): Ana, who sits.", own) and "7" not in name("Someone has been here with you for 7 min.", own)
    first = 'A new moment (clock).\nThe picture: {"room":"quiet","people":[{"near":true}]}\nNothing is pushing against your body.\nWhat has happened since, oldest first:\n  - 1 s ago, Ana sang\nAna told Zebra stories.\n'
    with contextlib.redirect_stdout(io.StringIO()) as out:
        letters, fields = count([first, first.replace("quiet", "loud")], own)
    said = out.getvalue()
    assert "Ana" not in said and "Zebra" not in said and "quiet" not in said and "sang" not in said, said
    assert letters["Nothing is pushing against your body."] == [38, 38] and letters["a line of other words"] == [24, 24], letters
    assert "| Nothing is pushing against your body. | 100 | 38 | 38 | 50 |" in said, said
    assert fields["room"] == len('{"room":"quiet"}') + len('{"room":"loud"}') - 2, fields
    assert not re.search(r"\b(?:Ana|Mai|Ben|Lan)\b", own)
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--from", dest="begin", default="13:30")
    given.add_argument("--to", default="14:30")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found = moments(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no thought in that time")
    return count(found, program())


if __name__ == "__main__":
    main()
