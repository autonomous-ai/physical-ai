#!/usr/bin/env python3
"""A first line without the lamp's name waits for its better reading: that begins only once the line is known for the lamp's, behind its end (`first_line.py`, print 1409-t-first-line-night: 3.78 s in the middle, 2.69 without that wait). But the lamp often
knows it sooner: `seems_for_it` on `call/verdict` says while they still speak that it sounds as if it were for the lamp (contract 0.399). `pai-hear` doesn't use it. What if the better reading began by it, at their pause, as it does for a sound like the name?

    python3 -B seems_first.py BUS...      the topics of `among.py` beside this file; no model, no word printed
    python3 -B seems_first.py --test

What it wins: of the first lines nobody else talked in, those with `seems_for_it` before they were judged. The reading takes as long as it did, but begins at their last word, or as it's said to seem so where that's later.
What it costs: lines that weren't the lamp's and had `seems_for_it` go to the better reader for nothing. No question more to any model of ours. **By the readings sent, not by the lines** (ten, #13331, 8247613441): each pause of a line sends all of it once more,
for as long as it seems so; from the verdict on that takes it back, none. What a call or a sound like the name (`name/heard`) had begun anyway isn't counted. A line that still seemed so at its end is judged only once that reading is there: as many of them, and by how much later, by
what such a reading takes.
**Bar, set before any run:** the middle of all these first lines comes down by half a second and more, *and* for 100 lines that weren't for the lamp at most 5 readings are sent for nothing. Both held: worth building. Under 20 first lines: no verdict."""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among, slow

FIRST = "by the words, a first line"
TO_VERDICT = ("talk on", "line over", "read again", "for it?")
slow.WANTED += ("name/heard",)


def sent(told):
    """{line: (readings sent only because it seemed so, whether it still did at its end)}, of lines the room's own reader heard."""
    lines, open_line = {}, None
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("opened", "person") == "person":
            one = lines.setdefault(name, {"seems": False, "begun": False, "pause": None, "had": None, "sent": 0, "over": False, "to_the_end": False, "better": False})
            if not one["over"]:
                open_line = name
                if body.get("until_us"):
                    one["pause"] = body["until_us"]
                elif not body.get("final"):
                    one["pause"] = None
                if body.get("final"):
                    one["over"], one["to_the_end"] = True, one["seems"] and not one["begun"]
                    one["better"] = (body.get("sound") or {}).get("heard_by") not in (None, "parakeet")
        elif topic == "call/verdict" and name in lines:
            one = lines[name]
            one["seems"] = bool(body.get("seems_for_it"))
            one["begun"] |= bool((body.get("called") or {}).get("open"))
        elif topic == "name/heard" and open_line and not lines[open_line]["over"]:
            lines[open_line]["begun"] = True
        else:
            continue
        one = lines[name] if name in lines else lines[open_line]
        if one["seems"] and not one["begun"] and not one["over"] and one["pause"] not in (None, one["had"]):
            one["sent"], one["had"] = one["sent"] + 1, one["pause"]
    return {name: (one["sent"], one["to_the_end"]) for name, one in lines.items() if one["over"] and not one["better"]}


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
    begun = sent(told)
    theirs = [begun.get(line, (0, False)) for line in others]
    hours = len({at // 3_600_000 for at, _, _ in told})
    return out, {"lines": len(others), "seemed": sum(line in seems for line in others), "sent": sum(many for many, _ in theirs), "to the end": sum(end for _, end in theirs), "hours": hours, "for ours": sum(many for line, (many, _) in begun.items() if settled.get(line))}


def report(first, others, out=print):
    if not first or not others["lines"]:
        return out(f"{len(first)} first lines, {others['lines']} lines for others: NOTHING TO COUNT")
    middle = lambda some: slow.middle(some) / 1000
    now, then = [one["now"] for one in first], [one["then"] for one in first]
    late = lambda some: sum(ms > slow.SLOW_MS for ms in some)
    took = [one["waited"] for one in first if one["waited"] > 0]
    out(f"{len(first)} first lines without its name, nobody else talking; it seemed so before they were judged in {sum(one['seemed'] for one in first)}; {len(took)} waited for the better reading\n")
    out("| | the middle, s | over 4 s |\n|---|---:|---:|")
    out(f"| now | {middle(now):.2f} | {late(now)} |\n| begun by \"it seems so\" | {middle(then):.2f} | {late(then)} |")
    out(f"\nlines that weren't for the lamp: {others['lines']}, of them seemed to be {others['seemed']}; readings sent for nothing: **{others['sent']}**, {100 * others['sent'] / others['lines']:.1f} for 100 of these lines, {others['sent'] / others['hours']:.1f} for each hour with a row in it; "
        f"for the lamp's own lines {others['for ours']}")
    out(f"judged later, as they still seemed so at their end: {others['to the end']}, by {middle(took):.2f} s in the middle at the most" if took else f"judged later: {others['to the end']}; by how much isn't known, as nobody waited")
    wins, cheap = middle(now) - middle(then) >= 0.5, 20 * others["sent"] <= others["lines"]
    out("\n**" + (f"under 20 first lines: no verdict on the time ({len(first)}); the readings " + ("held" if cheap else "missed") if len(first) < 20 else "held: worth building" if wins and cheap else "missed: " + " and ".join(name for name, held in (("it wins too little", wins), ("too much is read for nothing", cheap)) if not held)) + "**")


def test():
    import json
    told = lambda line, **more: ("call/verdict", {"line": line, "called": {"open": False}, **more})
    base = {"all": 4_000, "how": FIRST, "among": False, "back": False, "at": 10_000, **dict.fromkeys(among.PARTS, 0), "line over": 1_300, "read again, waited": 1_400, "words": 1_300}
    kept, among.lay_out = among.lay_out, lambda _: ([{**base, "line": "a"}, {**base, "line": "b"}, {**base, "line": "c"}, {**base, "line": "d", "among": True}], None)
    try:
        rows = [(9_000, *told("a", seems_for_it=True)), (11_000, *told("b", seems_for_it=True)), (12_000, *told("c", seems_for_it=True)), (9_000, *told("x", seems_for_it=True)), (9_500, *told("x", settled=True)), (9_600, *told("y", settled=True))]
        first, others = lay_out(rows)
    finally:
        among.lay_out = kept
    # Known early: 100 ms are left of the wait. Known 1 s behind their end: 1,100. Known behind the verdict: as today.
    assert [one["then"] for one in first] == [2_700, 3_700, 4_000] and (others["lines"], others["seemed"], others["sent"]) == (2, 1, 0), (json.dumps(first), others)
    line = lambda name, **more: ("hearing/line", {"line": name, "sound": {"heard_by": "parakeet"}, **more})
    seen = sent([(1, *line("x")), (2, *told("x", seems_for_it=True)), (3, *line("x", until_us=5)), (4, *line("x", until_us=5)), (5, *line("x")), (6, *line("x", until_us=9)), (7, *told("x")), (8, *line("x")), (9, *line("x", until_us=12)), (10, *line("x", final=True)),
                 (20, *line("y", until_us=21)), (21, *told("y", seems_for_it=True)), (22, *line("y", final=True)), (30, *line("z")), (31, "name/heard", {"score": 0.1}), (32, *told("z", seems_for_it=True)), (33, *line("z", until_us=35)), (34, *line("z", final=True)),
                 (40, *line("n", until_us=41)), (41, *told("n", seems_for_it=True)), (42, *line("n", final=True, sound={"heard_by": "nova"}))])
    assert seen == {"x": (2, False), "y": (1, True), "z": (0, False)}, seen
    others = lambda many: {"lines": 200, "seemed": 6, "sent": many, "to the end": 3, "hours": 2, "for ours": 9}
    said = []
    report(first[:1] * 25, others(4), said.append)
    assert said[-1] == "\n**held: worth building**" and "| now | 4.00 | 0 |" in said[2] and "**4**, 2.0 for 100 of these lines, 2.0 for each hour" in said[3] and "3, by 1.40 s" in said[4], said
    report(first[:1] * 25, others(40), said.append)
    assert "read for nothing**" in said[-1] and "too little" not in said[-1]
    report(first[2:] * 25, others(4), said.append)
    assert "it wins too little**" in said[-1]
    report(first, others(4), said.append)
    assert "no verdict on the time (3); the readings held" in said[-1]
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
