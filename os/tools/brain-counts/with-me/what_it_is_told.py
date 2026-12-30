#!/usr/bin/env python3
"""What does "does a skill fit?" cost, part by part? Some 3,950 tokens are sent for one word (print 4377), and behind the door it's a quarter of all that the thinking spends (#13196, 30 December).
From the lamp's own day record: letters, no words; no model is asked.

    what_it_is_told.py RECORD --day 2026-12-30 --from 15:51 --to 16:50
    what_it_is_told.py --test

The parts, as `Stream::fits` puts them together: **the question** (what it is, the wording and its examples) · **the skills**, a line for each on offer · **the page**, what memory gives of the day and what they asked of it ·
**the day so far**, all that has happened, oldest first · **now**, how things are · **just now**, what is new since the last question. Letters are counted; four of them are some one token in English, so the tokens are a guess and the shares are not.
**The same as last time** says how much of a part stood word for word in the question before: what a server that keeps what it has read needn't read again, if it stands at the beginning, and what the model weighs once more for nothing.
What it can't say: which part an answer went by. Only leaving one out tells that."""
import argparse, collections, datetime, pathlib, re, statistics, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from with_me import ZONE, told, of, rows  # noqa: E402

PARTS = ("the question", "the skills", "the page", "the day so far", "now", "just now")


def split(page, moment):
    """{part: its text} of one question."""
    out = dict.fromkeys(PARTS, "")
    lines, at = page.split("\n"), 0
    skills = [n for n, line in enumerate(lines) if re.match(r"- [a-z0-9-]+: ", line)]
    if skills:
        # The examples behind the question are lines with a dash too, in whole sentences.
        last = skills[0]
        while last + 1 in skills:
            last += 1
        out["the skills"] = "\n".join(lines[skills[0]:last + 1])
        at = last + 1
        out["the question"] = "\n".join(lines[:skills[0]])
    rest = "\n".join(lines[at:])
    # The page stands behind the last example, after an empty line.
    examples = rest.rfind("\n- They ")
    end = rest.find("\n\n", examples if examples >= 0 else 0)
    out["the question"] += rest if end < 0 else rest[:end]
    out["the page"] = "" if end < 0 else rest[end:]
    before, now, after = moment.partition("Now:\n") if moment.startswith("Now:\n") else (lambda one: (one[0], one[1], one[2]))(moment.partition("\nNow:\n"))
    if not now:
        before, after = "", moment
    out["the day so far"] = before
    new = re.search(r"^Just now, oldest first:$", after, re.M)
    out["now"], out["just now"] = (after[:new.start()], after[new.start():]) if new else (after, "")
    return out


def same(part, before):
    """How many letters of `part` stand in lines that the question before had as well."""
    had = collections.Counter(before.split("\n"))
    kept = 0
    for line in part.split("\n"):
        if had[line]:
            had[line] -= 1
            kept += len(line) + 1
    return min(kept, len(part))


def read(folder, begin, end):
    parts, out = {}, []
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and (row.get("facts") or {}).get("cause") == "skills" and begin <= (row.get("at_ms") or 0) < end:
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if len(each) > 1 and None not in each:
                out.append(split(each[0], each[-1]))
    return out


def tell(all_):
    middle = lambda some: statistics.median(some) if some else 0
    whole = middle([sum(map(len, one.values())) for one in all_])
    print(f"{len(all_)} questions, {whole:.0f} letters in the middle, some {whole / 4:.0f} tokens\n")
    print("| part | letters, middle | nine in ten | of 100 | the same as last time, of 100 |\n|---|---:|---:|---:|---:|")
    total = sum(len(text) for one in all_ for text in one.values()) or 1
    out = {}
    for name in PARTS:
        size = sorted(len(one[name]) for one in all_)
        again, of_all = 0, 0
        for before, one in zip(all_, all_[1:]):
            again, of_all = again + same(one[name], before[name]), of_all + len(one[name])
        out[name] = (100 * sum(size) / total, 100 * again / of_all if of_all else 0)
        print(f"| {name} | {middle(size):.0f} | {size[len(size) * 9 // 10]} | {out[name][0]:.0f} | {out[name][1]:.0f} |")
    return out


def test():
    prompt = (pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought/fits.md").read_text().strip()
    page = prompt.replace("SKILLS", "- sip-of-water: a hint. You last did it 2 h ago.\n- stand-up: a hint") + "\n\nWhat they asked of you:\n1. No word on how I sit."
    one = split(page, "Your day so far, oldest first:\nmorning\n\nNow:\nIt is 10:00.\nThe air is fine.\nJust now, oldest first:\n  - 2 s ago, a laugh\n")
    assert one["the skills"] == "- sip-of-water: a hint. You last did it 2 h ago.\n- stand-up: a hint", one["the skills"]
    assert "Has the moment one of them" in one["the question"] and "it is one line." in one["the question"] and "No word on how I sit" not in one["the question"]
    assert one["the page"].strip().startswith("What they asked of you:") and "morning" in one["the day so far"] and one["now"] == "It is 10:00.\nThe air is fine.\n" and "a laugh" in one["just now"], one
    # Nothing is lost on the way, but for the line breaks between the parts and the word "Now:".
    assert len(page) - sum(len(one[name]) for name in PARTS[:3]) <= 3
    bare = split(prompt.replace("SKILLS", "- sip: x"), "Now:\nIt is 10:00.\n")
    assert bare["the page"] == "" and bare["the day so far"] == "" and bare["now"] == "It is 10:00.\n", bare
    assert same("a\nb\nc", "b\nx\na") == 4 and same("a", "") == 0
    out = tell([one, one, dict(one, now="It is 10:05.\nThe air is fine.\n")])
    assert out["the page"][1] == 100 and 50 < out["now"][1] < 100 and abs(sum(share for share, _ in out.values()) - 100) < 0.01, out


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = read(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    tell(found)
    return None


if __name__ == "__main__":
    main()
