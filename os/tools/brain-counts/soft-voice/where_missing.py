#!/usr/bin/env python3
"""Of the soft calls that aren't whole: do they lack their last words, or others? Beside soft_calls.py, whose "in part" can't tell a line cut near its end from one read badly.

    python3 -B -I where_missing.py BEFORE AFTER     two plays of one list, each a folder with cases.jsonl and the bus; hearing/line, call/verdict
    python3 -B -I where_missing.py --test

An ear that ends a line too early takes the last words away, and nothing else. A reader that hears badly loses words anywhere.
Of each call the words that stand in its lines, in their order, are laid over those that were played: how many are missing before the first that was read, in between, and behind the last.
Set before the run, for the calls that were read at least in part in both plays: words missing at the END in more of them after than before, by two calls and more, says the new ear ends lines too early. By one or none it doesn't.
No word is printed, only how many."""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import soft_calls
from soft_calls import changed, plain, second_lines, why_it_took_them


def laid(read, said):
    """Which of the words played stand in what was read, in their order: the longest such row, and of those the one that reaches furthest to the end."""
    n, m = len(read), len(said)
    best = [[0] * (m + 1) for _ in range(n + 1)]
    for a in range(n):
        for b in range(m):
            best[a + 1][b + 1] = best[a][b] + 1 if read[a] == said[b] else max(best[a][b + 1], best[a + 1][b])
    a, b, there = n, m, set()
    while a and b:
        if read[a - 1] == said[b - 1]:
            there.add(b - 1)
            a, b = a - 1, b - 1
        elif best[a - 1][b] >= best[a][b - 1]:
            a -= 1
        else:
            b -= 1
    return there


def missing(read, said):
    there = laid(read, said)
    if not there:
        return None
    first, last = min(there), max(there)
    return {"front": first, "between": last - first + 1 - len(there), "end": len(said) - 1 - last, "of": len(said)}


def calls(cases, bus):
    """Each call with all the words that its lines have in the end, as soft_calls.py finds them."""
    lines = {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic != "hearing/line" or not body.get("line"):
            continue
        one = lines.setdefault(body["line"], {"start": body.get("start_us", 0) / 1000, "opened": at, "grew": at, "over": None, "words": ""})
        words = body.get("words") or ""
        one["grew"] = at if len(plain(words)) > len(plain(one["words"])) else one["grew"]
        one["over"] = one["over"] or (at if body.get("final") else None)
        if words or body.get("again") == "none":
            one["words"] = words
    lag = min((one["opened"] - one["start"] for one in lines.values()), default=0)
    for parts in cases:
        begins, ends = parts[0]["from"], parts[-1]["to"]
        its = sorted((one for one in lines.values() if one["start"] + lag < ends and (one["over"] or one["grew"]) > begins + 200), key=lambda one: one["start"])
        yield missing([word for one in its for word in plain(one["words"])], [word for part in parts for word in plain(part["words"])])


def report(before, after, out=print):
    out("| call | before: missing in front · between · at the end | after |\n|---:|---|---|")
    tell = lambda one: "none of it read" if one is None else f"{one['front']} · {one['between']} · {one['end']} of {one['of']}"
    for n, (a, b) in enumerate(zip(before, after), 1):
        if a != b or a and sum(a[what] for what in ("front", "between", "end")):
            out(f"| {n} | {tell(a)} | {tell(b)} |")
    both = [(a, b) for a, b in zip(before, after) if a and b]
    ends = [sum(one["end"] > 0 for one in some) for some in (zip(*both) if both else ((), ()))]
    out(f"\nread in both plays, at least in part: {len(both)}. Of these the last words are missing in {ends[0]} before and {ends[1]} after")
    says = "THE NEW EAR ENDS LINES TOO EARLY" if ends[1] - ends[0] >= 2 else "NOT BY THE EAR'S END, as far as this shows"
    out(says)
    return says


def test():
    said = plain("Hey Lamp, what is the capital of Peru?")
    assert missing(said, said) == {"front": 0, "between": 0, "end": 0, "of": 8}
    assert missing(plain("hey lamp what is the"), said) == {"front": 0, "between": 0, "end": 3, "of": 8}
    assert missing(plain("what is the uh of Peru"), said) == {"front": 2, "between": 1, "end": 0, "of": 8} and missing(plain("good morning"), said) is None
    line = lambda at, name, start, words=None, final=False: (at, "hearing/line", {"line": name, "start_us": start * 1000, "words": words, "final": final})
    cases = [[{"from": 1_000, "to": 4_000, "words": "Hey Lamp, what is the capital of Peru?"}]]
    # Two lines that have it all between them lack nothing here: that is a cut, and soft_calls.py tells it.
    assert list(calls(cases, [line(1_300, "a", 1_000), line(3_900, "a", 1_000, "Hey Lamp, what is the", True), line(3_500, "b", 3_200), line(5_000, "b", 3_200, "capital of Peru?", True)]))[0]["end"] == 0
    whole, short = missing(said, said), missing(said[:6], said)
    told = []
    assert report([whole] * 4, [whole, whole, short, short], told.append) == "THE NEW EAR ENDS LINES TOO EARLY" and report([whole, short, None], [short, short, short], told.append).startswith("NOT")
    assert "peru" not in " ".join(told).lower()
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    changed.WANTED, plays = soft_calls.TOPICS, []
    for name in sys.argv[1:]:
        path = next((os.path.join(name, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(name, one))), None) or sys.exit("no cases.jsonl in it")
        plays.append(list(calls(second_lines.cases_of(path), list(why_it_took_them.rows([name])))))
    if len(plays[0]) != len(plays[1]):
        sys.exit("not the same list")
    report(*plays)


if __name__ == "__main__":
    main()
