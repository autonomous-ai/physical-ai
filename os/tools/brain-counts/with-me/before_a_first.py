#!/usr/bin/env python3
"""281 of 2,255 thoughts of 31 December began as `first`, some 30 an hour (8260874535 on #13392). By the code that isn't somebody first in view: it's a thought with no usable one before it, after a new start, a forget or a wake, or one that failed or whose answer
couldn't be read. What stood before each? By the lamp's own record; no model is asked and no word is printed.

    python3 -B before_a_first.py RECORD --from "2026-12-31 08:00" --to "2026-12-31 20:00"
    python3 -B before_a_first.py --test

**Told:** what the thought before it came to, by its row in the record: `whole` (then something was forgotten, or the lamp woke) · `refused`, read whole and of no use · `failed`, with the service's number or that it took too long · `cut`, and by what · the program began anew.
Beside each how many came within a minute of another `first`: a row of them is one fault and not many.

**No bar:** it's to be seen whose these are. *A thought that failed is asked once more on purpose, as nobody was told what it had.*"""
import argparse, collections, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import what_it_sees as sees  # noqa: E402
import with_me  # noqa: E402

THOUGHTS, SOON_MS = ("clock", "change"), 60_000


def of_the_service(why):
    """What a failure was, without a word of what the service said."""
    number = re.search(r"\b([45]\d\d)\b", why)
    if number:
        return f"failed, {number[1]}"
    late = re.search(r"tim(?:e|ed)[ -]?out|too long|no (?:first )?(?:word|answer)|within|elapsed", why, re.I)
    return "failed, it took too long" if late else "failed, for something else"


def read(folder):
    """[{at, run, new, ended, why}] of each thought that was asked, whole or not."""
    asked, out = {}, []
    for row in with_me.rows(folder):
        facts, words, key = row.get("facts") or {}, row.get("words") or {}, str(row.get("id"))
        if row.get("by") != "stream" or facts.get("round") not in (1, None):
            continue
        if row.get("what") == "asked" and facts.get("cause") in THOUGHTS:
            asked[key] = {"at": row["at_ms"], "run": key.rpartition("-")[0], "new": facts.get("new"), "ended": None, "why": ""}
            out.append(asked[key])
        elif row.get("what") == "answered" and key in asked:
            asked[key].update(ended=facts.get("ended"), why=str(words.get("why") or ""))
    return sorted(out, key=lambda one: one["at"])


def before(one, last):
    if last is None or last["run"] != one["run"]:
        return "the program began anew"
    ended = last["ended"]
    if ended is None:
        return "no answer is in the record"
    if ended == "failed":
        return of_the_service(last["why"])
    return {"whole": "whole: a forget or a wake", "refused": "read whole and of no use"}.get(ended, f"cut, {ended}")


def count(thoughts, since, until):
    by, last, first_ms = collections.defaultdict(lambda: [0, 0]), None, float("-inf")
    for one in thoughts:
        if one["new"] == "first" and since <= one["at"] < until:
            its = by[before(one, last)]
            its[0] += 1
            its[1] += one["at"] - first_ms < SOON_MS
        if one["new"] == "first":
            first_ms = one["at"]
        last = one
    return by


def tell(by, thoughts):
    total = sum(n for n, _ in by.values())
    print(f"{thoughts} thoughts asked, {total} of them as `first`\n\n| what stood before it | | within a minute of another |\n|---|---:|---:|")
    for name, (n, soon) in sorted(by.items(), key=lambda one: -one[1][0]):
        print(f"| {name} | {n} | {soon} |")


def test():
    given = [("a-1", 0, "first", "whole", None), ("a-2", 9, "event", "failed", "the service said 429: too many"), ("a-3", 12, "first", "failed", "no answer in 20 s, timed out"), ("a-4", 40, "first", "refused", "no thought line: a secret word"),
             ("a-5", 200, "first", "theirs_first", None), ("a-6", 300, "first", "whole", None), ("a-7", 400, "first", None, None), ("b-1", 500, "first", "whole", None), ("b-2", 510, "touch", "whole", None)]
    with tempfile.TemporaryDirectory() as folder:
        rows = []
        for name, at, new, ended, why in given:
            rows.append({"by": "stream", "id": name, "what": "asked", "at_ms": at * 1_000, "facts": {"cause": "clock", "new": new, "round": 1}})
            if ended:
                rows.append({"by": "stream", "id": name, "what": "answered", "at_ms": at * 1_000 + 900, "facts": {"ended": ended, "round": 1}, "words": {"why": why}})
        rows.append({"by": "stream", "id": "a-3-fits", "what": "asked", "at_ms": 1, "facts": {"cause": "skills", "new": "first"}})
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n")
        thoughts = read(folder)
    assert len(thoughts) == 9, thoughts
    by = count(thoughts, 1, 600_000)
    assert dict(by) == {"failed, 429": [1, 1], "failed, it took too long": [1, 1], "read whole and of no use": [1, 0], "cut, theirs_first": [1, 0], "whole: a forget or a wake": [1, 0], "the program began anew": [1, 0]}, dict(by)
    tell(by, len(thoughts))
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not all((given.record, given.begin, given.to)):
        sys.exit(__doc__)
    since, until = (int(sees.moment_of(text)) for text in (given.begin, given.to))
    thoughts = read(given.record)
    inside = sum(since <= one["at"] < until for one in thoughts)
    if not inside:
        sys.exit("NO COUNT: no thought in that time")
    return tell(count(thoughts, since, until), inside)


if __name__ == "__main__":
    main()
