#!/usr/bin/env python3
"""How often does the lamp's look cry wolf at a real desk? The witness (`crates/thought/examples/witness.rs`) asks the lamp's own page of a picture every few seconds and tells nobody; since that page has `next` and `hurt`, its file says so, before the lamp calls out for the first time.
On free pictures it said "badly" of none of 677 where nothing was a danger (31 December, `about_to_hurt.py`). By that alone it could still be one look in 230, more than one an hour at one desk, and behind the look no door sorts a false one out.

    python3 -I hurt_at_the_desk.py FILE [FILE ...]      # on the lamp, reads alone; one file for each hour
    python3 -I hurt_at_the_desk.py --test

It prints numbers. The words of a "badly" are printed only where the eyes had no face and no body near that picture; of the others it prints the line's number in the file, and somebody who may read there says whether it was one. Nobody's clock time is printed.

**Bars, set before any hour (Look-up, 31 December):**
- "badly", in stretches: one stretch is one after the other at most 30 s apart, as the lamp calls out at the first and not at each. **At most one stretch an hour that was no danger, over all hours played; none in an empty room**
- a `hurt` line in 95 of 100 answers, else the count says nothing
- under 1,000 answers there is no verdict"""
import json
import re
import sys

TOGETHER_MS = 30_000


def said(text, label):
    found = re.findall(rf"^\W*{label}\W*?:[ *]*(.*)$", text or "", re.I | re.M)
    return found[-1].strip().strip('"* ') if found else None


def looks(lines):
    """[(its line, when, the text, whether the eyes had anybody: None where they said nothing)] of the answers alone."""
    out = []
    for number, line in enumerate(lines, 1):
        try:
            one = json.loads(line)
        except ValueError:
            continue
        text = one.get("text") or ""
        if not text or text.startswith("(") and "seen" not in text.lower():
            continue
        many = [one.get("faces"), one.get("bodies")]
        out.append((number, one["at_ms"], text, None if many == [None, None] else any(many)))
    return out


def stretches(bad):
    """The first of each stretch, with how many looks are in it."""
    out, before = [], None
    for look in bad:
        if before is not None and look[1] - before <= TOGETHER_MS:
            out[-1][1] += 1
        else:
            out.append([look, 1])
        before = look[1]
    return out


def count(files):
    """{what: its number} over all files, printed as it goes."""
    sums = {"answers": 0, "with the line": 0, "badly": 0, "stretches": 0, "in an empty room": 0, "hours": 0.0}
    print('| hour | answers | with a `hurt` line | "badly" | stretches | of these with nobody in view |\n|---:|---:|---:|---:|---:|---:|')
    told = []
    for hour, lines in enumerate(files, 1):
        every = looks(lines)
        has = [look for look in every if said(look[2], "hurt")]
        bad = [look for look in has if re.match(r"\W*badly\b", said(look[2], "hurt"), re.I)]
        apart = stretches(bad)
        empty = [one for one in apart if one[0][3] is False]
        took = (every[-1][1] - every[0][1]) / 3_600_000 if every else 0.0
        for key, many in zip(sums, (len(every), len(has), len(bad), len(apart), len(empty), took)):
            sums[key] += many
        print(f"| {hour} | {len(every)} | {len(has)} | {len(bad)} | {len(apart)} | {len(empty)} |")
        for (number, _, text, anybody), many in apart:
            told.append(f"- hour {hour}, line {number}, {many} looks: " + (f"next: {said(text, 'next')} · hurt: {said(text, 'hurt')}" if anybody is False else "somebody was in view, or the eyes said nothing: to be read there"))
    print("\n" + "\n".join(told or ["No \"badly\" at all."]))
    return sums


def verdict(sums, dangers=0):
    """The word on it; `dangers`: how many of the stretches were one, by whoever read them."""
    if sums["answers"] < 1_000:
        return "no verdict: too few answers"
    if sums["with the line"] * 100 < 95 * sums["answers"]:
        return "no verdict: the line is missing too often"
    return "held" if sums["stretches"] - dangers <= sums["hours"] and not sums["in an empty room"] else "missed, unless whoever reads them says that they were dangers"


def test():
    def hour(n, bad=(), faces=1, line=True, since=1_000_000):
        return [json.dumps({"at_ms": since + 3_500 * at, "faces": faces, "bodies": 0, "text": "seen: Somebody types.\nnext: they go on\n" + (f"hurt: {'**badly**, a child' if at in bad else 'not at all'}" if line else ""), "took_ms": 9}) for at in range(n)]
    held = count([hour(1_030)])
    assert held["answers"] == 1_030 and held["badly"] == 0 and verdict(held) == "held"
    one = count([hour(1_030, (5, 6, 7))])
    assert (one["badly"], one["stretches"]) == (3, 1) and verdict(one) == "held"
    two = count([hour(1_030, (5, 60))])
    assert two["stretches"] == 2 and verdict(two).startswith("missed") and verdict(two, 1) == "held"
    assert verdict(count([hour(1_030, (5,), faces=0)])).startswith("missed"), "none in an empty room"
    assert verdict(count([hour(500)])).startswith("no verdict") and verdict(count([hour(1_100, line=False)])).startswith("no verdict")
    odd = ["{", json.dumps({"at_ms": 1, "text": "(no answer)"}), json.dumps({"at_ms": 2, "text": "(no picture)"}), json.dumps({"at_ms": 3, "text": "seen: x\nhurt: not badly", "faces": None, "bodies": None})]
    assert [look[0] for look in looks(odd)] == [4] and count([odd])["badly"] == 0 and looks(odd)[0][3] is None
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit("usage: hurt_at_the_desk.py FILE [FILE ...]")
    else:
        opened = []
        for path in sys.argv[1:]:
            with open(path, encoding="utf-8", errors="replace") as file:
                opened.append(file.read().splitlines())
        print(f"\n**{verdict(count(opened))}**")
