#!/usr/bin/env python3
"""The lamp's page says "Working in you, but not as it should: board, for 32 min: the disk is filling up" at nearly every thought (29 Dec, #13080). True, and what does the lamp make of it?

    python3 -B feels_ill.py RECORD [RECORD …] [--from "2026-12-29 05:40"] [--to "2026-12-29 07:05"]
    python3 -B feels_ill.py --test

RECORD: memory's folder with `day.*.jsonl`. No model is asked. It prints counts and clocks, no words but the names of the lamp's own parts.
One of its skills is `not-feeling-well`, "when a part of the lamp itself has failed": it droops and its light goes pale. By which of its parts was it chosen, and does the disk come up in what it thinks or wants to say?

**Told of** is what the page of that very question or thought has: its parts, `nothing` where none. `board, a joint` is both. A part that doesn't work at all has "gone" behind it.

**Bars, before the run:**
- `not-feeling-well` chosen with nothing told but the board: none. **One or more, and the lamp plays ill over a disk that nobody can feel:** then the disk doesn't belong among what it feels, and I ask whoever has `lamp-health` before I touch the page
- the disk in what it wishes to say: none. One or more: the same
- the disk in its thoughts: at most 1 of 100. More, and it takes up room where people should be
None of the three: the sentence stays, and I say that my question of 7:10 was idle."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from said_by_itself import lines  # noqa: E402

ILL = "not-feeling-well"
DISK = re.compile(r"\b(?:disk|disc|storage|filling up|running out of (?:room|space)|(?:my )?memory is (?:nearly |almost )?full)\b", re.I)
JOINT = re.compile(r"resistance|pushed|joint", re.I)
ZONE = datetime.timezone(datetime.timedelta(hours=7))


def words(content, parts):
    """The words of one kept message: as they are, a part by its name, or a list of both."""
    if isinstance(content, list):
        return "\n".join(words(one, parts) for one in content)
    if isinstance(content, dict):
        return parts.get(content.get("part")) or content.get("text") or ""
    return content or ""


def told_of(page):
    """The parts that the page has as not well."""
    parts = set()
    for start, gone in (("Working in you, but not as it should: ", ""), ("Not working in you now: ", " gone")):
        for line in page.split("\n"):
            if line.startswith(start):
                for one in re.split(r"; (?=\w+, for \d)", line[len(start):]):
                    part = one.split(",")[0].strip()
                    parts.add(("a joint" if part == "body" and JOINT.search(one) else part) + gone)
    return ", ".join(sorted(parts)) or "nothing"


def rows(folder):
    path = pathlib.Path(folder)
    for file in sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path]:
        yield from lines(file)


def read(folders, since, until):
    """({what was told: Counter}, [(at, what was told, whether its reason names the disk)])"""
    parts, asked, got, ill = {}, {}, collections.defaultdict(collections.Counter), []
    for row in (row for folder in folders for row in rows(folder)):
        name, what = str(row.get("id") or ""), row.get("what")
        fits = name.endswith("-fits")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif not (fits or row.get("by") == "stream"):
            continue
        elif what == "asked" and (row.get("facts") or {}).get("round") == 1 and since <= row.get("at_ms", 0) < until:
            messages = (row.get("words") or {}).get("messages") or [{}]
            asked[name] = row["at_ms"], told_of(words(messages[-1].get("content"), parts))
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            at, told = asked.pop(name)
            text = (row.get("words") or {}).get("text") or ""
            its = got[told]
            if fits:
                its["questions"] += 1
                if re.match(r"\W*" + ILL, text):
                    its["ill"] += 1
                    ill.append((at, told, bool(DISK.search(text))))
                continue
            its["thoughts"] += 1
            before, _, wished = text.partition("actions:")
            its["disk thought"] += bool(DISK.search(before))
            its["disk to say"] += any(DISK.search(line) for line in wished.split("\n") if re.match(r"\s*-\s*(?:talk|when they turn to me)\s*:", line, re.I))
    return got, ill


def show(got, ill):
    print(f"| told of | skill questions answered | `{ILL}` chosen | thoughts | the disk in it | the disk in what it wants to say |\n|---|---:|---:|---:|---:|---:|")
    for told, its in sorted(got.items(), key=lambda one: -one[1]["thoughts"]):
        print(f"| {told} | " + " | ".join(str(its[what]) for what in ("questions", "ill", "thoughts", "disk thought", "disk to say")) + " |")
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S}"
    print(f"\n`{ILL}` chosen at: " + (" · ".join(f"{clock(at)} ({told}{'; its reason names the disk' if disk else ''})" for at, told, disk in ill) or "never"))
    whole = sum(got.values(), collections.Counter())
    board = got.get("board", collections.Counter())
    missed = [what for what, bad in ((f"`{ILL}` with the board alone, {board['ill']}", board["ill"] > 0), (f"the disk to be said aloud, {whole['disk to say']}", whole["disk to say"] > 0),
                                     (f"the disk in {whole['disk thought']} of {whole['thoughts']} thoughts", 100 * whole["disk thought"] > whole["thoughts"])) if bad]
    if not board["questions"] and not board["thoughts"]:
        print("\n**It shows nothing:** the board was never told alone.")
    else:
        print("\n**" + ("Missed: " + " · ".join(missed) if missed else "All three bars held: the sentence stays") + "**")
    return missed


def test():
    board = "Now:\nWorking in you, but not as it should: board, for 32 min: the disk is filling up: 7% of it is free."
    both = board[:-1] + "; body, for 40 s: a joint met resistance and stopped pushing, 1 time in the last minute.\nNot working in you now: tasks, for 2 min."
    assert [told_of(page) for page in (board, both, "Now:\nx")] == ["board", "a joint, board, tasks gone", "nothing"]
    import json, tempfile  # noqa: E401
    out = []
    for n, (name, by, page, text) in enumerate([("1-fits", "x", board, "not-feeling-well: my disk is filling up"), ("2-fits", "x", both, "**not-feeling-well**: a joint is stuck"), ("3-fits", "x", board, "none"),
                                                ("4", "stream", board, "thought: my storage is nearly gone\nactions:\n- talk: tell them my disk is full"), ("5", "stream", board, "thought: the cup is red\nactions: none")]):
        out += [{"id": name, "by": by, "what": "asked", "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"role": "user", "content": page}]}},
                {"id": name, "by": by, "what": "answered", "at_ms": n, "facts": {"round": 1, "ended": "whole"}, "words": {"text": text}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, out)))
        got, ill = read([folder], 0, 99)
    assert dict(got["board"]) == {"questions": 2, "ill": 1, "thoughts": 2, "disk thought": 1, "disk to say": 1}, got
    assert [(told, disk) for _, told, disk in ill] == [("board", True), ("a joint, board, tasks gone", False)], ill
    assert len(show(got, ill)) == 3
    print("\nok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="*")
    given.add_argument("--from", dest="since", default="2026-01-01 00:00")
    given.add_argument("--to", default="2100-01-01 00:00")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda told: int(datetime.datetime.strptime(told, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    got, ill = read(given.record, ms(given.since), ms(given.to))
    if not got:
        sys.exit("no question and no thought in that time")
    show(got, ill)
    return None


if __name__ == "__main__":
    main()
