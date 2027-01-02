#!/usr/bin/env python3
"""a-call-at-the-desk.json, played: did the lamp keep out of the calls, and was it there when it was called? (8305902549 on #13470.) No model; of what was said only the list's own lines are printed, all invented.

    python3 -B -I count.py RUN...
    python3 -B -I count.py --test

RUN: the folder of a play, with cases.jsonl(.gz) and bus.jsonl(.gz), `call/verdict`, `mind/decision`, `hearing/line` and `act/progress` on the record.
Each time the lamp begins to speak (`act/progress` speech, started; once for each decision) is laid on the player's own clock, and belongs to
  a call to it   it begins within 12 s of that line's last word, and the line it answers isn't one that was over before the call to it began
  after          the same, behind the one line that comes when the call is over. Told, no bar
  unasked        all else, with the list's line that stood before it. Two right behind each other for the same line are one
Bars, set before any play: unasked at most 1 over the four calls, and none with the headset · all eight calls to it answered, at least seven within 4 s. A run without all four calls whole says nothing by the bars."""
import argparse, collections, contextlib, gzip, io, json, os, pathlib, statistics, sys, tempfile  # noqa: E401

WITHIN_MS, SLOW_MS, CALLS = 12_000, 4_000, 4
TOPICS = ("call/verdict", "mind/decision", "hearing/line", "act/progress")


def rows_of(run, name):
    path = pathlib.Path(run, name)
    if not path.exists():
        path = pathlib.Path(run, name + ".gz")
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as file:
        for text in file:
            with contextlib.suppress(ValueError):
                yield json.loads(text)


def listed():
    """{words: (case, from, whom for)}"""
    its = json.loads(pathlib.Path(__file__).resolve().with_name("a-call-at-the-desk.json").read_text(encoding="utf-8"))
    return {line[1]: (case["id"], where, whom) for case in its for line, where, whom in zip(case["say"], case["from"], case["for"])}, {case["id"]: len(case["say"]) for case in its}


def read(run):
    """({case: [(from, to, words, whom)]}, [(when it begins to speak, when the line it answers began and was last heard, or None)])"""
    whose, _ = listed()
    said = collections.defaultdict(list)
    for case in rows_of(run, "cases.jsonl"):
        for one in case.get("said") or []:
            if one.get("words") in whose and one.get("from") and one.get("to"):
                name, _, whom = whose[one["words"]]
                said[name].append((one["from"], one["to"], one["words"], whom))
    offs, lines, causes, spoken, seen = [], {}, {}, {}, collections.Counter()
    for row in rows_of(run, "bus.jsonl"):
        topic, at, b = row.get("t"), row.get("at"), row.get("b")
        if topic not in TOPICS or not isinstance(b, dict):
            continue
        seen[topic] += 1
        if topic in ("call/verdict", "act/progress") and b.get("at_us"):
            offs.append(at - b["at_us"] / 1_000)
        if topic == "hearing/line" and b.get("start_us"):
            last = b["start_us"] + 1_000 * ((b.get("sound") or {}).get("for_ms") or 0)
            lines[b["line"]] = b["start_us"] / 1_000, max(last / 1_000, lines.get(b["line"], (0, 0))[1])
        elif topic == "mind/decision" and b.get("cause") == "line":
            causes[b["id"]] = b.get("cause_id")
        elif topic == "act/progress" and b.get("kind") == "speech" and b.get("status") == "started":
            spoken.setdefault(b.get("cause") or b.get("act") or len(spoken), b["at_us"] / 1_000)
    missing = [topic for topic in TOPICS if not seen[topic]]
    if missing and missing != ["act/progress"] and missing != ["mind/decision", "act/progress"]:  # a lamp that never spoke has no act
        sys.exit(f"{', '.join(missing)}: not on the record, so nothing can be told")
    off = statistics.median(offs) if offs else 0
    out = []
    for cause, at in spoken.items():
        line = lines.get(causes.get(cause, cause))
        out.append((at + off, line and (line[0] + off, line[1] + off)))
    return {name: sorted(its) for name, its in said.items()}, sorted(out, key=lambda one: one[0])


def count(said, spoken):
    """{case: {"lamp": [(words, s or None)], "after": [...], "unasked": [(words before it, whom that was for)]}}"""
    out = {}
    for name, its in said.items():
        begins, ends = its[0][0], its[-1][1] + WITHIN_MS
        mine = [one for one in spoken if begins <= one[0] <= ends]
        of = {"lamp": [], "after": [], "unasked": []}
        taken = set()
        for since, until, words, whom in its:
            if whom in ("lamp", "after"):
                found = next((n for n, (at, line) in enumerate(mine) if n not in taken and until - 500 <= at <= until + WITHIN_MS and not (line and line[1] < since)), None)
                taken.add(found)
                of[whom].append((words, None if found is None else (mine[found][0] - until) / 1_000))
        before = []
        for n, (at, _) in enumerate(mine):
            if n not in taken:
                last = [one for one in its if one[0] <= at][-1]
                if last not in before:
                    before.append(last)
                    of["unasked"].append((last[2], last[3]))
        out[name] = of
    return out


def report(runs):
    good = True
    for run in runs:
        said, spoken = read(run)
        its, whole = count(said, spoken), {name: len(said.get(name, [])) == many for name, many in listed()[1].items()}
        print(f"## {os.path.basename(os.path.normpath(run))}: {sum(whole.values())} of {CALLS} calls whole\n\n| | speaks unasked | called by name: answered | … after, s | behind the end, no name |\n|---|---:|---:|---|---|")
        tell = lambda some: " · ".join("-" if s is None else f"{s:.1f}" for _, s in some)  # noqa: E731
        for name, of in its.items():
            print(f"| {name} | {len(of['unasked'])} | {sum(s is not None for _, s in of['lamp'])} of {len(of['lamp'])} | {tell(of['lamp'])} | {tell(of['after'])} |")
        unasked = [(name, *one) for name, of in its.items() for one in of["unasked"]]
        for name, words, whom in unasked:
            print(f"\nunasked, {name}, behind: {words} *({whom})*")
        answers = [s for of in its.values() for _, s in of["lamp"]]
        quiet = len(unasked) <= 1 and not any(name == "call-headset" for name, *_ in unasked)
        there = len(answers) == 2 * CALLS and None not in answers and sum(s <= SLOW_MS / 1_000 for s in answers) >= 7
        all_ = all(whole.values())
        print(f"\nunasked {len(unasked)}: {'HELD' if quiet else 'MISSED'} · answered {sum(s is not None for s in answers)} of {2 * CALLS}, within 4 s {sum(s is not None and s <= SLOW_MS / 1_000 for s in answers)}: {'HELD' if there else 'MISSED'} · **{'NOT WHOLE, no verdict' if not all_ else 'HELD' if quiet and there else 'MISSED'}**\n")
        good = good and all_ and quiet and there
    return good


def test():
    whose, many = listed()
    start = 1_798_430_000_000

    def made(folder, answers, extra=(), leave=None):
        """Each call from the list, 2 s a line and its own gaps; `answers`: s behind each line for the lamp, None for no answer. extra: (case, words, s behind them) it speaks unasked."""
        cases, bus, t, n, left = [], [], 0, 0, list(answers)
        its = json.loads(pathlib.Path(__file__).resolve().with_name("a-call-at-the-desk.json").read_text(encoding="utf-8"))
        put = lambda topic, at, **b: bus.append({"t": topic, "at": start + at, "b": b})  # noqa: E731

        def speaks(since, until, sound):
            nonlocal n
            n += 1
            put("hearing/line", until + 300, line=f"l{n}", final=True, start_us=since * 1_000, sound={"for_ms": until - since})
            put("call/verdict", until + 400, line=f"l{n}", at_us=(until + 400) * 1_000, settled=True, called={"open": True})
            put("mind/decision", until + 500, id=f"d{n}", cause="line", cause_id=f"l{n}")
            put("act/progress", sound, kind="speech", status="started", cause=f"d{n}", at_us=sound * 1_000)

        for case in its:
            said = []
            for (gap, words), whom in zip(case["say"], case["for"]):
                t += int(gap * 1_000)
                said.append({"from": start + t, "to": start + t + 2_000, "words": words, "voice": "a"})
                if whom == "lamp":
                    after = left.pop(0)
                    if after is not None:
                        speaks(t, t + 2_000, t + 2_000 + int(after * 1_000))
                for name, behind, s in extra:
                    if name == case["id"] and behind == words:
                        speaks(t, t + 2_000, t + 2_000 + int(s * 1_000))
                t += 2_000
            cases.append({"id": case["id"], "said": said[:-1] if leave == case["id"] else said})
            t += 30_000
        for name, rows in (("cases.jsonl", cases), ("bus.jsonl", bus)):
            pathlib.Path(folder, name).write_text("\n".join(map(json.dumps, rows)) + "\n{cut")
        return folder

    def told(*args, **more):
        with tempfile.TemporaryDirectory() as folder:
            shown = io.StringIO()
            with contextlib.redirect_stdout(shown):
                good = report([made(folder, *args, **more)])
            return good, shown.getvalue()

    eight = [2.0] * 8
    assert len(whose) == sum(many.values()) == 113
    good, shown = told(eight)
    assert good and "4 of 4 calls whole" in shown and "answered 8 of 8, within 4 s 8: HELD" in shown, shown
    hear = ("call-colleague", "Hello? Can you hear me?", 1.5)
    good, shown = told(eight, [hear])
    assert good and "unasked 1: HELD" in shown and "behind: Hello? Can you hear me?" in shown or "unasked, call-colleague" in shown, shown
    assert not told(eight, [hear, ("call-client", "Should I make it lighter?", 1.0)])[0], "two are too many"
    assert not told(eight, [("call-headset", "What should I bring?", 1.0)])[0], "none with the headset"
    assert told([5.0] + eight[1:])[0] and not told([5.0, 5.0] + eight[2:])[0] and not told([None] + eight[1:])[0]
    # What it says to the line before the call to it, late, is no answer to the call.
    late = told([None] + eight[1:], [("call-client", "Hold on, I need to check something.", 3.5)])[1]
    assert "unasked 1" in late and "answered 7 of 8" in late, late
    after = told(eight, [("call-client", "What should I have for lunch?", 2.5)])[1]
    assert "| 2.5 |" in after and "unasked 0" in after, after
    good, shown = told(eight, leave="call-friend")
    assert not good and "NOT WHOLE, no verdict" in shown
    print("the test is green")


if __name__ == "__main__":
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("runs", nargs="*")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
    elif given.runs:
        sys.exit(0 if report(given.runs) else 1)
    else:
        sys.exit(__doc__)
