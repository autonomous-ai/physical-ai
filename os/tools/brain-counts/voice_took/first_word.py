#!/usr/bin/env python3
"""How long a voice is there before anybody knows whether it says a word, over the played lists' `cases.jsonl`.

    first_word.py FOLDER...      the lists' folders, each with cases.jsonl or cases.jsonl.gz
    first_word.py --test

A ready answer waits for a voice until `hearing/turn` says `words: false`, which comes at a pause. "No word so far" is known sooner, and is
true of each line at its beginning. Printed are numbers alone, no word of anybody's. Times are from the recorder's clock, from the line's
first `hearing/turn` or `hearing/line`.
"""
import gzip, json, os, sys


def lines_of(events):
    lines = {}
    for e in events:
        t, at, b = e["t"], e["at"], e.get("b") or {}
        if t not in ("hearing/turn", "hearing/line", "call/verdict") or not b.get("line"):
            continue
        o = lines.setdefault(b["line"], dict(open=None, none=None, word=None, end=None, words=False, lamp=False))
        final = t == "hearing/line" and b.get("final")
        if t == "call/verdict":
            if b.get("settled"):
                o["lamp"] = bool((b.get("called") or {}).get("open"))
            continue
        if o["open"] is None and not final and b.get("state") != "ended":
            o["open"] = at
        said = b.get("words") is True if t == "hearing/turn" else bool((b.get("words") or "").strip())
        if final:
            o["end"] = o["end"] or at
            o["words"] = o["words"] or said
        elif said and o["word"] is None:
            o["word"] = at
        elif t == "hearing/turn" and b.get("words") is False and b["state"] != "ended" and o["none"] is None:
            o["none"] = at
    for o in lines.values():
        if o["open"] is not None and o["end"]:
            since = lambda k: None if o[k] is None else (o[k] - o["open"]) / 1000
            yield dict(end=since("end"), none=since("none"), word=since("word"), words=o["words"], lamp=o["lamp"])


def at(values, share):
    values = sorted(values)
    return f"{values[min(len(values) - 1, int(share * len(values)))]:.2f}" if values else "-"


def table(rows):
    never = [r for r in rows if not r["words"] and r["word"] is None]
    held = [min(r["end"], r["none"] if r["none"] is not None else r["end"]) for r in never]
    out = ["| line | lines | s until it's known, half | nine in ten | over 2 s | longest | 'none' said before a word |", "|---|---:|---:|---:|---:|---:|---:|"]
    out.append(f"| never a word: until 'none' at a pause, or its end | {len(never)} | {at(held, .5)} | {at(held, .9)} | {sum(x > 2 for x in held)} | {at(held, 1)} | |")
    for name, lamp in (("for the lamp: until its first word", True), ("for somebody else: the same", False)):
        some = [r for r in rows if r["words"] and r["lamp"] == lamp]
        word = [r["word"] for r in some if r["word"] is not None]
        wrong = sum(r["none"] is not None and (r["word"] is None or r["none"] < r["word"]) for r in some)
        out.append(f"| {name} | {len(some)} | {at(word, .5)} | {at(word, .9)} | {sum(x > 2 for x in word)} | {at(word, 1)} | {wrong} |")
    return "\n".join(out)


def read(folder):
    path = os.path.join(folder, "cases.jsonl")
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as cases:
        yield from (e for case in cases for e in json.loads(case).get("events", []))


def test():
    turn = lambda line, t, state, words=None: {"t": "hearing/turn", "at": t, "b": {"line": line, "state": state, "words": words}}
    end = lambda line, t, words="": {"t": "hearing/line", "at": t, "b": {"line": line, "final": True, "words": words}}
    yes = lambda line, t: {"t": "call/verdict", "at": t, "b": {"line": line, "settled": True, "called": {"open": True}}}
    rows = list(lines_of([
        turn("a", 0, "speaking"), turn("a", 600, "pausing", False), end("a", 900),  # a noise, known at its pause
        turn("b", 1000, "speaking"), end("b", 4000),  # a noise that makes none
        turn("c", 5000, "speaking"), turn("c", 5800, "speaking", True), end("c", 7000, "x"), yes("c", 7100),
        turn("d", 8000, "speaking"), turn("d", 8500, "pausing", False), turn("d", 9000, "speaking", True), end("d", 9900, "x"), yes("d", 9950),
        end("e", 9999, "x"),  # its beginning isn't in the record
    ]))
    assert [(r["end"], r["none"], r["word"], r["words"], r["lamp"]) for r in rows] == [
        (.9, .6, None, False, False), (3, None, None, False, False), (2, None, .8, True, True), (1.9, .5, 1, True, True)], rows
    got = table(rows).splitlines()
    assert got[2].endswith("| 2 | 3.00 | 3.00 | 1 | 3.00 | |") and got[3].endswith("| 2 | 1.00 | 1.00 | 0 | 1.00 | 1 |"), got
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        print(table([r for folder in sys.argv[1:] for r in lines_of(read(folder))]))
