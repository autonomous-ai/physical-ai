#!/usr/bin/env python3
"""Where a thing is, 70 questions an hour among people (the PM's table, 8246635975 on #13331, 31 December): how many would be left if it asked only when it wants to look at another thing, or when that one has moved? No model
is asked, and no word of anybody's is printed.

    where_it_asks.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" [--asked 70]
    where_it_asks.py --test

A thought names what its eyes go to (`attending: thing, the mug`), and `pai-thought` asks where that is (`find.rs`): once it is named, and today again behind each thought and each second in between, whenever the small picture is
another at its place. The question itself stands in no record; `--asked` is how often it was asked by the server's own count.
- **another thing:** the thought names one in other words than the last one had. *The same thing in other words counts here too: it is asked today, and would be.*
- **it moved:** a look said `thing: moved, ...`, `gone, ...` or `new, ...` while it attended to one. Two before the next answer count as two, so this is the most it can be.
**Left** is the sum of both. **Bar, set before any run: at most 25 an hour.** What it can't show: whether the look says "moved" each time that the thing did."""
import json
import pathlib
import re
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent.parent / name) for name in ("restless", "qwen")]
import with_me  # noqa: E402
from what_it_sees import moment_of  # noqa: E402

BAR = 25


def line(text, label):
    """What stands behind the last `label:` of an answer, or None."""
    found = re.findall(rf"^\W*{label}\W*?:[ \t]*(.*)$", text, re.M | re.I)
    return found[-1].strip().strip('"* ') if found else None


def answers(folder, since, until):
    """[(when, the text)] of what came back whole, by time."""
    out = []
    for row in with_me.rows(folder):
        if row.get("what") == "answered" and since <= row["at_ms"] < until and with_me.of(row, "facts", "ended") == "whole":
            text = with_me.of(row, "words", "text")
            if text:
                out.append((row["at_ms"], text))
    return sorted(out)


def counted(each):
    """{what: how often}, over the answers in their order."""
    out = dict.fromkeys(("thoughts", "with a thing", "another thing", "the same", "looks", "it moved"), 0)
    held = None
    for _, text in each:
        changed, attending = line(text, "changed"), line(text, "attending")
        if attending is not None:
            out["thoughts"] += 1
            to, _, which = attending.partition(",")
            to, which = to.strip().lower(), which.strip()
            if to == "still":
                out["with a thing"] += held is not None
                out["the same"] += held is not None
            elif to == "thing":
                out["with a thing"] += 1
                out["the same" if which == held else "another thing"] += 1
                held = which
            else:
                held = None
        elif changed is not None:
            out["looks"] += 1
            thing = (line(text, "thing") or "").lower()
            out["it moved"] += held is not None and changed.lower().startswith("yes") and re.match(r"(moved|gone|new)\b", thing) is not None
    return out


def tell(each, asked, hours):
    if not each:
        return "NOT COUNTED: no answer in that time"
    got = counted(each)
    if not got["thoughts"]:
        return "NOT COUNTED: no thought in that time"
    print("| | in that time |\n|---|---:|")
    for name, many in got.items():
        print(f"| {name} | {many} |")
    left = got["another thing"] + got["it moved"]
    print(f"| **left** | **{left}** |" + (f"\n| asked today | {asked} |" if asked else ""))
    verdict = "HELD" if left / hours <= BAR else "MISSED"
    print(f"\n**{verdict}**: {left / hours:.0f} an hour, at most {BAR}")
    return verdict, left


def test():
    def thought(attending):
        return f"seeing: a desk\nthought: x\nattending: {attending}\nactions: none"

    def look(changed, thing):
        return f"changed: {changed}\nthing: {thing}\nwho: no\nseen: a desk"
    each = [look("yes", "new, a cup"), thought("thing, the mug"), thought("still"), thought("thing, the mug"), look("yes", "moved, the mug"), look("no", ""), look("yes", "no"), thought("thing, the photo"), thought("person, the one at the desk"), look("yes", "gone, the mug"),
            thought("still"), thought("thing, the photo")]
    got = counted(list(enumerate(each)))
    assert got == {"thoughts": 7, "with a thing": 5, "another thing": 3, "the same": 2, "looks": 5, "it moved": 1}, got
    assert tell(list(enumerate(each)), 70, 1) == ("HELD", 4) and tell(list(enumerate(each)), None, 0.1) == ("MISSED", 4)
    assert tell([], 70, 1).startswith("NOT") and tell([(0, look("no", ""))], 70, 1).startswith("NOT")
    base = 1_800_000_000_000
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"what": "answered", "at_ms": base + n, "facts": {"ended": "whole"}, "words": {"text": text}} for n, text in enumerate(each)]
        rows += [{"what": "answered", "at_ms": base + 50, "facts": {"ended": "failed"}, "words": {"text": each[1]}}, {"what": "answered", "at_ms": base + 10_000, "facts": {"ended": "whole"}, "words": {"text": each[1]}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert [text for _, text in answers(folder, base, base + 9_000)] == each
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif len(sys.argv) > 1 and "--from" in sys.argv:
        since, until = (moment_of(sys.argv[sys.argv.index(name) + 1]) for name in ("--from", "--to"))
        asked = int(sys.argv[sys.argv.index("--asked") + 1]) if "--asked" in sys.argv else None
        found = tell(answers(sys.argv[1], since, until), asked, (until - since) / 3_600_000)
        if isinstance(found, str):
            sys.exit(found)
    else:
        sys.exit(__doc__)
