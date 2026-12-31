#!/usr/bin/env python3
"""over20: another talks over whoever asks the lamp. Does the line stay open for the other's talk, and does whoever asked wait for it?

    over.py FOLDER...      folders of the three played lists, each with `cases.jsonl` and `bus.jsonl`, or `.gz`
    over.py --test

**To be kept:** hearing/line, hearing/turn, name/heard, voice/line, act/progress, call/verdict; and for `what_held_it.py`, which says what an answer waited for: call/pause, mind/decision. It prints ids, kinds, counts and seconds: no word, no time of day.

- *over after:* from the player's end of the question to when the ear says that its line has ended. Of several lines the caller's is the one that was open as the lamp's name was heard; where no name was, the one open as the question began, or else the first to begin within it. The talker's own line, parted off within the question, is never taken for it (Hear 2, 31 Dec)
- **held:** it was a call to the lamp's ears, over 2 s or more after it, AND the right answer later than 5 s or missing. *A line that ran on and was answered in time harms nobody*
- *a call to its ears:* a verdict says that it was for the lamp, or `name/heard` was sure of the name in it (0.9). So a line that ran on in the other's talk until nobody asked any more whose it was is held, and not lost by the name
- *never opened:* neither of the two. That is the name's and not the line's end's, however long the other talks on in that line, and is told apart
- **over in time, and no right answer within 5 s:** the line's end was right and whoever asked stood there all the same. In no bar, but said behind the verdict; *expired* of these: the voice had an answer and gave it up
- *begun before the call:* their line was open already, in the other's talk. Told, no bar
- *cut short, right:* as `right.py` one folder up has them

**Bars, set before any play (31 Dec), for the twenty with another over them:** held 0 to 3: the line's end is good enough, nothing is built for it · 4 to 7: not decided, twenty more · 8 and more: we think anew.
The question cut short in at most 1 of 20. With more than 5 never opened the list says nothing of the line's end."""
import contextlib
import importlib.util
import io
import json
import os
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent


def loaded(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sys.path[:0] = [str(HERE.parent), str(HERE.parent / "among_talkers")]
right = loaded("among_right", HERE.parent / "right.py")
make = loaded("over_make", HERE / "make.py")
right.make = make
right.slow.WANTED = ("hearing/line", "hearing/turn", "name/heard", "voice/line", "act/progress", "call/verdict")
# The name counts for the question if it is told until this long behind it; begun before the call is what began this long before it.
HELD_MS, LATE_MS, NAME_MS, BEFORE_MS, ITS_NAME = 2_000, 5_000, 1_500, 1_000, 0.9


def told_plainly(case):
    """The pause that the voice was told to make is no word."""
    return {**case, "said": [{**one, "words": re.sub(r"\s*\[\[slnc \d+\]\]", "", one.get("words") or "")} for one in case["said"]]}


def each(folder):
    with right.opened(folder, "cases.jsonl") as file:
        cases = [told_plainly(case) for case in map(json.loads, filter(str.strip, file)) if isinstance(case, dict) and case.get("said")]
    with tempfile.TemporaryDirectory() as plain:
        (pathlib.Path(plain) / "cases.jsonl").write_text("\n".join(map(json.dumps, cases)))
        name = next(name for name in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(os.path.join(folder, name)))
        os.symlink(os.path.abspath(os.path.join(folder, name)), os.path.join(plain, name))
        judged = {one["id"]: one for one in right.judge(plain)}
    begun, ended, called, names, gave_up = {}, {}, set(), [], set()
    for at, topic, body in sorted(right.slow.rows(folder), key=lambda one: one[0]):
        line = body.get("line")
        if topic == "name/heard":
            if not body.get("rising") and body.get("score", 0) >= ITS_NAME:
                names.append(at)
        elif topic == "hearing/turn":
            begun.setdefault(line, at)
            if body.get("state") == "ended":
                ended[line] = at
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("why") == "expired":
            gave_up.add(body.get("cause"))
        elif topic == "call/verdict" and (body.get("called") or {}).get("open"):
            called.add(line)
    out = []
    for case in cases:
        if case.get("id") not in judged:
            continue
        asks, one = next(said for said in case["said"] if said["words"].lower().startswith("hey lamp") and said.get("to")), judged[case["id"]]
        its = [line for line in begun if begun[line] < asks["to"] and ended.get(line, float("inf")) > asks["from"]]
        heard = next((at for at in names if asks["from"] <= at <= asks["to"] + NAME_MS), None)
        open_at = lambda at: [line for line in its if begun[line] <= at < ended.get(line, float("inf"))]
        # Of two that were open at once the older is the talk that was there before.
        its_own = max(open_at(asks["from"] if heard is None else heard), key=begun.get, default=None) or min((line for line in its if begun[line] >= asks["from"]), key=begun.get, default=None)
        over = None if its_own is None else ended[its_own] - asks["to"] if its_own in ended else float("inf")
        late = one["after"] is None or one["after"] > LATE_MS
        opened = bool(called & set(its)) or heard is not None
        unheard = opened and over is not None and over < HELD_MS and late
        before = bool(its) and min(begun[line] for line in its) < asks["from"] - BEFORE_MS
        out.append({**one, "over": over, "opened": opened, "before": before, "unheard": unheard, "expired": unheard and one["after"] is None and its_own in gave_up, "held": opened and over is not None and over >= HELD_MS and late})
    return out


def word_of(some):
    """What the bars say of the twenty."""
    held, lost, cut = sum(one["held"] for one in some), sum(not one["opened"] for one in some), sum(one["heard"] == "cut short" for one in some)
    if len(some) != 20:
        end = f"no word on it: {len(some)} of the twenty were played"
    elif lost > 5:
        end = "says nothing of the line's end: too many were never opened"
    else:
        end = "good enough, nothing is built for it" if held <= 3 else "not decided, twenty more" if held <= 7 else "we think anew"
    return held, lost, cut, f"{end}. Cut short, at most 1: {'held' if cut <= 1 else 'missed'}. **Over in time, and no right answer within 5 s: {sum(one['unheard'] for one in some)} of {len(some)}**, {sum(one['expired'] for one in some)} of these given up by the voice (expired)"


def main(folders):
    whole = [one for folder in folders for one in each(folder)]
    if not whole:
        raise SystemExit("no case of over20 in it")
    seconds = lambda ms: "never" if ms == float("inf") else "–" if ms is None else f"{ms / 1000:.1f}"
    print("| | held | over 2 s and more after | right | right within 5 s | over in time, no right answer within 5 s | of these expired | never opened | cut short | begun before the call |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    over = [one for one in whole if "over them" in one["kind"]]
    kinds = [("another over them", over), *((name, [one for one in over if part in one["kind"]]) for name, part in (("as loud", ", as loud"), ("half as loud", "half"), ("straight on", "straight"), ("with a rest", "a rest"), ("stops to think", "think"))),
             ("nobody else", [one for one in whole if one not in over])]
    for name, some in kinds:
        cells = [sum(one["held"] for one in some), sum((one["over"] or 0) >= HELD_MS for one in some), sum(one["how"] == "right" for one in some), sum(one["after"] is not None and one["after"] <= LATE_MS for one in some),
                 sum(one["unheard"] for one in some), sum(one["expired"] for one in some), sum(not one["opened"] for one in some), sum(one["heard"] == "cut short" for one in some), sum(one["before"] for one in some)]
        print(f"| {name}, {len(some)} | " + " | ".join(map(str, cells)) + " |")
    print("\n| case | the line over after, s | the answer | after, s | the question | |\n|---|---:|---|---:|---|---|")
    for one in whole:
        print(f"| {one['id']} | {seconds(one['over'])} | {one['how']} | {seconds(one['after'])} | {one['heard']} | {'**held**' if one['held'] else 'never opened' if not one['opened'] else 'expired' if one['expired'] else 'over in time, no right answer within 5 s' if one['unheard'] else ''} |")
    print(f"\n**{word_of(over)[3]}** By hand: every \"other words\", and first of all where it stands beside **held**: it may be a right answer, or one to the talker.")
    return whole


def test():
    """Ten questions: over at once; run on and late; run on and answered in time; never opened; run on in talk that began before, its name heard, and nobody asked whose it was; the same with no name heard;
    one never over; and one whose caller's line is over at once while the talker has a line of their own, begun within the question; the same with
    the caller's line judged as not for the lamp; the same with both lines for it, and the answer given up by the voice."""
    base, plan = 1_798_000_000_000, list(make.plan("loud"))
    row = lambda at, topic, **body: json.dumps({"t": topic, "at": base + at, "b": body})
    told, cases = [], []
    for n, (over, answer, taken, name) in enumerate(((600, 2_500, True, 0), (6_000, 8_000, True, 0), (3_000, 4_000, True, 0), (900, None, False, 0), (18_000, None, False, 0.95), (18_000, None, False, 0.7), (None, None, False, 0.95), (600, 6_000, True, 0.95), (600, None, False, 0.95), (600, None, True, 0.95))):
        start, line, words = 60_000 * n + 12_000, f"l{n}", plan[n]["say"][0][1]
        end = start + 3_000
        cases.append({"id": plan[n]["id"], "said": [{"from": base + start, "to": base + end, "words": words, "voice": plan[n]["voices"][0]}]})
        clean = told_plainly(cases[-1])["said"][0]["words"]
        told.append(row(start - (6_000 if n >= 4 else -100), "hearing/turn", line=line, state="speaking"))
        if name:
            told += [row(start + 500, "name/heard", score=0.95, ago_ms=0, rising=True), row(start + 900, "name/heard", score=name, ago_ms=300)]
        if n >= 7:
            told += [row(end + 300, "call/verdict", line=f"talker{n}", settled=True, called={"open": n == 9}, at_us=(end + 300) * 1000), row(end - 200, "hearing/turn", line=f"talker{n}", state="speaking"), row(end + 20_000, "hearing/turn", line=f"talker{n}", state="ended")]
        if n >= 8:
            # An answer to the talker that was given up is none of the caller's.
            told.append(row(end + 8_600, "act/progress", id=f"s{n}", status="dropped", why="expired", kind="speech", cause=line if n == 9 else "talker8", at_us=(end + 8_600) * 1000))
        if over is None:
            continue
        told += [row(end + over, "hearing/turn", line=line, state="ended"),
                 row(end + over + 50, "hearing/line", line=line, final=True, start_us=start * 1000, words=clean, sound={"for_ms": 3_000 + max(0, over - 600)}),
                 row(end + over + 60, "call/verdict", line=line, settled=True, called={"open": taken}, at_us=(end + over + 60) * 1000)]
        if answer:
            told += [row(end + answer, "act/progress", id=f"s{n}", status="started", kind="speech", cause=line, at_us=(end + answer) * 1000), row(end + answer, "voice/line", by="lamp", ask=f"s{n}", text=right.SPOKEN[n])]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "bus.jsonl").write_text("\n".join(told))
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, cases)))
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            got = main([folder])
    assert [(one["held"], one["opened"], one["before"], one["how"], one["over"]) for one in got] == [
        (False, True, False, "right", 600), (True, True, False, "right", 6_000), (False, True, False, "right", 3_000), (False, False, False, "nothing", 900),
        (True, True, True, "nothing", 18_000), (False, False, True, "nothing", 18_000), (True, True, True, "nothing", float("inf")), (False, True, True, "right", 600), (False, True, True, "nothing", 600), (False, True, True, "nothing", 600)], got
    assert [(one["unheard"], one["expired"]) for one in got] == [(False, False)] * 3 + [(False, False)] * 4 + [(True, False), (True, False), (True, True)], got
    assert all(one["heard"] == "whole" for one in got[:6] + got[7:]), got
    assert not any(word in printed.getvalue().lower() for word in ("finland", "helsinki", str(base)[:6]))
    some = lambda held, lost=0, cut=0: [{"held": n < held, "opened": n < 20 - lost, "unheard": n >= 10, "expired": n >= 13, "heard": "cut short" if n < cut else "whole"} for n in range(20)]
    assert [word_of(some(held))[3].split(",")[0].split(".")[0] for held in (0, 3, 4, 7, 8)] == ["good enough"] * 2 + ["not decided"] * 2 + ["we think anew"]
    assert "no right answer within 5 s: 10 of 20**, 7 of these" in word_of(some(0))[3], "nobody reads 'enough' where ten stood there without an answer"
    assert "says nothing" in word_of(some(0, lost=6))[3] and "missed" in word_of(some(0, cut=2))[3] and "no word" in word_of(some(0)[:19])[3]
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
