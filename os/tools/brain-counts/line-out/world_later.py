#!/usr/bin/env python3
"""If a program takes what was heard from `world/state` and no longer from the ear and the judge themselves: how much later has it it, and what does it never get? (the one truth, #13331, 8250042919)

    python3 -B -I world_later.py RECORD...      a folder with a file for each topic: hearing/line, hearing/turn, call/verdict, world/state; no model, no word printed
    python3 -B -I world_later.py --test

`pai-world` says itself up to ten times a second, and in `signals` only the newest of each kind stands. So for each thing told: the time from its own message to the first `world/state` that has it, both by the recorder's one clock, or never.
  a word more, or a pause     an open line, by its words and the pause it is told at: `signals.line`, and with contract 0.604 `signals.steps.lines`
  a line's end                `happened`, an entry `heard` with that line's id
  read again                  the same line told once more with other words: its entry `heard` has them (tests-9674 on #13331, 8250821407: no `put_right` before 0.585)
  whose it is                 the last word of the judge on it: `heard.called`, `judged` or `signals.verdict`
  a turn                      `signals.turn`, that line in that state, and with 0.604 `signals.steps.turns`
**Bar, set before any run:** none that a program acts by may be never there: a line's end, its better words and whose it is 0, and over a build with `signals.steps` a word more, a pause and a turn too; and nine in ten of each kind there within 100 ms, since whoever waits for an answer waits for it. What misses goes to `pai-world` by its name, or stays with its source."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

SOURCES = ("hearing/line", "hearing/turn", "call/verdict")
KINDS = ("a word more, or a pause", "a line's end", "read again", "whose it is", "a turn")
MUST = ("a line's end", "whose it is", "read again")
IN_TIME_MS = 100


def told_of(rows):
    """[(when, kind, key)] of each new thing the ear and the judge said."""
    seen, ends, out = set(), {}, []
    for at, topic, body in sorted(rows, key=lambda row: row[0]):
        line = body.get("line")
        if not line or body.get("opened") == "typed":
            continue
        if topic == "hearing/turn":
            what = "a turn", (line, body.get("state"), body.get("since_us"))
        elif topic == "call/verdict":
            if not body.get("settled"):
                continue
            what = "whose it is", (line, bool((body.get("called") or {}).get("open")))
        elif not body.get("final"):
            what = "a word more, or a pause", (line, body.get("words"), body.get("until_us"))
        elif line not in ends:
            ends[line] = body.get("words")
            what = "a line's end", (line,)
        elif body.get("words") != ends[line] and body.get("again") != "coming":
            ends[line] = body.get("words")
            what = "read again", (line, body.get("words"))
        else:
            continue
        if what not in seen:
            seen.add(what)
            out.append((at, *what))
    return out


def has(world):
    """What one `world/state` holds, as keys of `told_of`."""
    signals, out = world.get("signals") or {}, set()
    line, turn, verdict = signals.get("line") or {}, signals.get("turn") or {}, signals.get("verdict") or {}
    steps = signals.get("steps") or {}
    for one in (line, *(steps.get("lines") or [])):
        if one and not one.get("final"):
            out.add((KINDS[0], (one.get("line"), one.get("words"), one.get("until_us"))))
    for one in (turn, *(steps.get("turns") or [])):
        if one:
            out.add((KINDS[4], (one.get("line"), one.get("state"), one.get("since_us"))))
    if verdict.get("settled"):
        out.add((KINDS[3], (verdict.get("line"), bool((verdict.get("called") or {}).get("open")))))
    for one in (world.get("happened") or {}).get("entries") or []:
        kind, of = one.get("kind"), one.get("ref")
        if kind == "heard":
            out.add((KINDS[1], (of,)))
            out.add((KINDS[2], (of, (one.get("heard") or {}).get("words"))))
            called = (one.get("heard") or {}).get("called")
            if called is not None:
                out.add((KINDS[3], (of, bool(called.get("open")))))
        elif kind == "judged":
            out.add((KINDS[3], (of, bool((one.get("judged") or {}).get("open")))))
    return out


def lay_out(told, worlds):
    """(when it was told, kind, ms until the world had it or None), of what was told while the world was recorded."""
    worlds, first, last = iter(worlds), None, None
    steps, found, waiting, told = False, {}, {}, sorted(told, key=lambda one: one[0])
    at_n = 0
    for at, _, world in worlds:
        first, last = at if first is None else first, at
        steps |= bool((world.get("signals") or {}).get("steps"))
        while at_n < len(told) and told[at_n][0] <= at:
            when, kind, key = told[at_n]
            waiting[kind, key] = when
            at_n += 1
        if waiting:
            for one in has(world) & waiting.keys():
                found[one] = at - waiting.pop(one)
    if first is None:
        return [], steps
    # What was told in the last seconds may simply not be recorded any more.
    return [(when, kind, found.get((kind, key))) for when, kind, key in told if first <= when <= last - 5_000], steps


def report(some, steps=False, out=print):
    if not some:
        return out("no world/state beside what was heard: NOT COUNTED")
    out("| what was told | how many | in the world after, ms: middle · nine in ten · the most | later than 100 ms | never |\n|---|---:|---:|---:|---:|")
    missed = []
    for kind in KINDS:
        its = [ms for _, of, ms in some if of == kind]
        took = sorted(ms for ms in its if ms is not None)
        never = len(its) - len(took)
        at = lambda share: f"{took[min(len(took) - 1, int(len(took) * share))]:.0f}" if took else "-"
        out(f"| {kind} | {len(its)} | {at(0.5)} · {at(0.9)} · {at(1)} | {sum(ms > IN_TIME_MS for ms in took)} | {never} |")
        if never and (steps or kind in MUST):
            missed.append(f"{kind}, {never} never there")
        if took and took[min(len(took) - 1, int(len(took) * 0.9))] > IN_TIME_MS:
            missed.append(f"{kind}, too late")
    out("\n" + ("a build with" if steps else "a build without") + " `signals.steps`\n\n**" + ("missed: " + "; ".join(missed) if missed else "held") + "**")


def test():
    rows = [(1_000, "hearing/line", {"line": "a", "words": "a secret"}), (1_050, "hearing/line", {"line": "a", "words": "a secret more"}), (1_060, "hearing/turn", {"line": "a", "state": "paused", "since_us": 5}),
            (1_300, "hearing/line", {"line": "a", "final": True, "words": "a secret more"}), (1_400, "call/verdict", {"line": "a", "settled": True, "called": {"open": True}}),
            (1_500, "hearing/line", {"line": "a", "final": True, "words": "a secret more", "again": "coming"}), (1_900, "hearing/line", {"line": "a", "final": True, "words": "better", "again": "better"}),
            (2_000, "hearing/line", {"line": "t", "final": True, "words": "typed", "opened": "typed"}), (9_900, "hearing/line", {"line": "z", "final": True})]
    told = told_of(rows)
    assert [kind for _, kind, _ in told] == [KINDS[0], KINDS[0], KINDS[4], KINDS[1], KINDS[3], KINDS[2], KINDS[1]], told
    entry = lambda **more: {"happened": {"entries": [{"kind": "heard", "ref": "a", "heard": {"words": "a secret more", **more}}]}}
    worlds = [(900, "world/state", {}), (1_080, "world/state", {"signals": {"line": {"line": "a", "words": "a secret more"}, "turn": {"line": "a", "state": "paused", "since_us": 5}}}),
              (1_380, "world/state", entry()), (1_650, "world/state", entry(called={"open": True})), (1_930, "world/state", entry(words="better", called={"open": True})), (10_000, "world/state", {})]
    some, steps = lay_out(told, worlds)
    assert [ms for _, _, ms in some] == [None, 30, 20, 80, 250, 30] and not steps, some
    # Each step is there, also the one that was overtaken.
    worlds[1][2]["signals"]["steps"] = {"lines": [{"n": 1, "line": "a", "words": "a secret"}, {"n": 2, "line": "a", "words": "a secret more"}], "turns": [{"n": 3, "line": "a", "state": "paused", "since_us": 5}]}
    whole, steps = lay_out(told, worlds)
    assert [ms for _, _, ms in whole] == [80, 30, 20, 80, 250, 30] and steps, whole
    said = []
    report(some, out=said.append)
    text = "\n".join(said)
    assert "| a word more, or a pause | 2 | 30 · 30 · 30 | 0 | 1 |" in text and "| whose it is | 1 | 250 · 250 · 250 | 1 | 0 |" in text and "| read again | 1 | 30 · 30 · 30 | 0 | 0 |" in text, text
    assert said[-1].endswith("**missed: whose it is, too late**") and "without" in said[-1] and "secret" not in text, said[-1]
    report([(1, KINDS[0], None), (2, KINDS[0], 20)], True, said.append)
    assert "a build with `" in said[-1] and "a word more, or a pause, 1 never there" in said[-1]
    report([(1, "a line's end", None), (2, "a line's end", 20)], out=said.append)
    assert "a line's end, 1 never there" in said[-1]
    report([], out=said.append)
    assert "NOT COUNTED" in said[-1]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    some, steps = [], False
    for name in sys.argv[1:]:
        changed.WANTED = SOURCES
        told = told_of(list(why_it_took_them.rows([name])))
        changed.WANTED = ("world/state",)
        its, has_steps = lay_out(told, why_it_took_them.rows([name]))
        some, steps = some + its, steps or has_steps
    report(some, steps)


if __name__ == "__main__":
    main()
