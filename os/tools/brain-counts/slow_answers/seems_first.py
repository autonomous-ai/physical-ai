#!/usr/bin/env python3
"""A first line without the lamp's name waits for its better reading: that begins only once the line is known for the lamp's, behind its end (`first_line.py`, print 1409-t-first-line-night: 3.78 s in the middle, 2.69 without that wait). But the lamp often
knows it sooner: `seems_for_it` on `call/verdict` says while they still speak that it sounds as if it were for the lamp (contract 0.399). `pai-hear` doesn't use it. What if the better reading began by it, at their pause, as it does for a sound like the name?

    python3 -B seems_first.py BUS...      the topics of `among.py` beside this file; no model, no word printed
    python3 -B seems_first.py --test

What it wins: of the first lines nobody else talked in, those with `seems_for_it` before they were judged. The reading takes as long as it did, but begins at their last word, or as it's said to seem so where that's later.
What it costs: lines that weren't the lamp's and had `seems_for_it` go to the better reader for nothing. No question more to any model of ours.
**Bar, set before any run:** the middle of all these first lines comes down by half a second and more, *and* of the lines that weren't for the lamp at most 5 in 100 are read for nothing. Both held: worth building. Under 20 first lines: no verdict."""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among, slow

FIRST = "by the words, a first line"
TO_VERDICT = ("talk on", "line over", "read again", "for it?")


def lay_out(told):
    seems, settled = {}, {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "call/verdict" and body.get("line"):
            if body.get("seems_for_it"):
                seems.setdefault(body["line"], at)
            elif body.get("settled"):
                settled[body["line"]] = bool((body.get("called") or {}).get("open"))
    first = [one for one in among.lay_out(told)[0] if one["how"] == FIRST and not one["among"] and not one["back"]]
    out = []
    for one in first:
        judged = one["at"] + sum(one[part] for part in TO_VERDICT)
        known, waited = seems.get(one["line"]), one["read again, waited"]
        begins = max(one["at"], known) if known is not None and known < judged else judged
        out.append({"now": one["all"], "then": one["all"] - waited + max(0, begins + waited - judged), "seemed": known is not None and known < judged, "waited": waited})
    others = [line for line, ours in settled.items() if not ours]
    return out, len(others), sum(line in seems for line in others)


def report(first, others, wrongly, out=print):
    if not first or not others:
        return out(f"{len(first)} first lines, {others} lines for others: NOTHING TO COUNT")
    middle = lambda some: slow.middle(some) / 1000
    now, then = [one["now"] for one in first], [one["then"] for one in first]
    late = lambda some: sum(ms > slow.SLOW_MS for ms in some)
    out(f"{len(first)} first lines without its name, nobody else talking; it seemed so before they were judged in {sum(one['seemed'] for one in first)}; {sum(one['waited'] > 0 for one in first)} waited for the better reading\n")
    out("| | the middle, s | over 4 s |\n|---|---:|---:|")
    out(f"| now | {middle(now):.2f} | {late(now)} |\n| begun by \"it seems so\" | {middle(then):.2f} | {late(then)} |")
    out(f"\nread for nothing: {wrongly} of {others} lines that weren't for the lamp, {100 * wrongly / others:.1f} of 100")
    wins, cheap = middle(now) - middle(then) >= 0.5, 20 * wrongly <= others
    out("\n**" + (f"under 20 first lines: no verdict ({len(first)})" if len(first) < 20 else "held: worth building" if wins and cheap else "missed: " + " and ".join(name for name, held in (("it wins too little", wins), ("too much is read for nothing", cheap)) if not held)) + "**")


def test():
    import json
    told = lambda line, **more: ("call/verdict", {"line": line, "called": {"open": False}, **more})
    base = {"all": 4_000, "how": FIRST, "among": False, "back": False, "at": 10_000, **dict.fromkeys(among.PARTS, 0), "line over": 1_300, "read again, waited": 1_400, "words": 1_300}
    kept, among.lay_out = among.lay_out, lambda _: ([{**base, "line": "a"}, {**base, "line": "b"}, {**base, "line": "c"}, {**base, "line": "d", "among": True}], None)
    try:
        rows = [(9_000, *told("a", seems_for_it=True)), (11_000, *told("b", seems_for_it=True)), (12_000, *told("c", seems_for_it=True)), (9_000, *told("x", seems_for_it=True)), (9_500, *told("x", settled=True)), (9_600, *told("y", settled=True))]
        first, others, wrongly = lay_out(rows)
    finally:
        among.lay_out = kept
    # Known early: 100 ms are left of the wait. Known 1 s behind their end: 1,100. Known behind the verdict: as today.
    assert [one["then"] for one in first] == [2_700, 3_700, 4_000] and (others, wrongly) == (2, 1), (json.dumps(first), others, wrongly)
    said = []
    report(first[:1] * 25, 200, 4, said.append)
    assert said[-1] == "\n**held: worth building**" and "| now | 4.00 | 0 |" in said[2], said
    report(first[:1] * 25, 200, 40, said.append)
    assert "read for nothing**" in said[-1] and "too little" not in said[-1]
    report(first[2:] * 25, 200, 4, said.append)
    assert "it wins too little**" in said[-1]
    report(first, 200, 4, said.append)
    assert "no verdict (3)" in said[-1]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    told = [row for run in sys.argv[1:] for row in slow.rows(run)]
    print("\n".join(slow.missing(told, slow.WANTED)))
    report(*lay_out(told))


if __name__ == "__main__":
    main()
