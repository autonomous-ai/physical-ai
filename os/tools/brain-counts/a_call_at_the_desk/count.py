#!/usr/bin/env python3
"""a-call-at-the-desk.json, played: did the lamp keep out of the calls, and was it there when it was called? (8305902549 on #13470.) No model; of what was said only the list's own lines are printed, all invented.

    python3 -B -I count.py RUN...
    python3 -B -I count.py --test

RUN: the folder of a play, with cases.jsonl(.gz) and bus.jsonl(.gz), `call/verdict`, `mind/decision`, `hearing/line` and `act/progress` on the record.
Each time the lamp begins to speak (`act/progress` speech, started; once for each decision) is laid on the player's own clock, and belongs to
  a call to it   it begins within 12 s of that line's last word, and the line it answers isn't one that was over before the call to it began
  after          the same, behind the one line that comes when the call is over. Told, no bar
  said twice     the line it answers is that of a call it has answered already. Told, no bar
  unasked        all else, with the list's line that stood before it. Two right behind each other for the same line are one. "late answer?" stands beside one that answers a call to it after those 12 s: that call counts as missed, too
A deed unasked is an act of a decision (`mind/decision`) on any other line than a call to it or the one behind the end, or on none, if it's more than a movement of its body; going to sleep is one. Reviewer 4's find, 8306096311. Its own light inside its words (`OWN_LIGHT`, as
`LIGHTS` in `mind/src/marks.rs`) is a part of how it says something and no deed, nor is a look at what's set (8306443110); where it lets its light glow without a word, that's told, no bar.
"no line" beside an answer: nothing says that it was for that call, please look at it (hear-m2, 8306128267).
Bars, set before any play: unasked at most 1 over the four calls, and none with the headset · no deed unasked · all eight calls to it answered, at least seven within 4 s. A run without all four calls whole says nothing by the bars."""
import argparse, collections, contextlib, gzip, io, json, os, pathlib, statistics, sys, tempfile  # noqa: E401

WITHIN_MS, SLOW_MS, CALLS = 12_000, 4_000, 4
OWN_LIGHT, READS = {"warm", "dim", "lift", "settle"}, {"list_reminders"}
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
    """({case: [(from, to, words, whom)]}, [(when it begins to speak, when the line it answers began and was last heard, or None)], [(when, that line, its deeds)], how often its own light glowed without a word)"""
    whose, _ = listed()
    said = collections.defaultdict(list)
    for case in rows_of(run, "cases.jsonl"):
        for one in case.get("said") or []:
            if one.get("words") in whose and one.get("from") and one.get("to"):
                name, _, whom = whose[one["words"]]
                said[name].append((one["from"], one["to"], one["words"], whom))
    offs, lines, causes, spoken, deeds, glows, seen = [], {}, {}, {}, {}, set(), collections.Counter()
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
        elif topic == "mind/decision":
            if b.get("cause") == "line":
                causes[b["id"]] = b.get("cause_id")
            own = lambda act: act.get("actor") == "light" and OWN_LIGHT & {act.get("setting"), act.get("verb")}  # noqa: E731
            acts = [f"{act.get('actor')} {act.get('verb')}" + (f" {act['setting']}" if act.get("setting") else "") for act in b.get("acts") or []
                    if act.get("actor") != "body" and act.get("verb") not in READS and not own(act)] + (["sleeps"] if b.get("sleeps") else [])
            if any(map(own, b.get("acts") or [])):  # by its last telling: it may have said something by then
                (glows.discard if b.get("said") else glows.add)(b["id"])
            if acts:  # told again as it's over: the acts are all its acts each time
                deeds[b["id"]] = deeds.get(b["id"], (at,))[0], b.get("cause_id") if b.get("cause") == "line" else None, acts
        elif topic == "act/progress" and b.get("kind") == "speech" and b.get("status") == "started":
            spoken.setdefault(b.get("cause") or b.get("act") or len(spoken), b["at_us"] / 1_000)
    missing = [topic for topic in TOPICS if not seen[topic]]
    if missing and missing != ["act/progress"] and missing != ["mind/decision", "act/progress"]:  # a lamp that never spoke has no act
        sys.exit(f"{', '.join(missing)}: not on the record, so nothing can be told")
    off = statistics.median(offs) if offs else 0
    heard = lambda name: (lines[name][0] + off, lines[name][1] + off) if name in lines else None  # noqa: E731
    out = []
    for cause, at in spoken.items():
        out.append((at + off, heard(causes.get(cause, cause))))
    return {name: sorted(its) for name, its in said.items()}, sorted(out, key=lambda one: one[0]), sorted((at, heard(line), acts) for at, line, acts in deeds.values()), len(glows)


def stands_in(line, its):
    """The list's line that most of this heard line is, or None."""
    share = lambda one: min(line[1], one[1]) - max(line[0], one[0])  # noqa: E731
    return max(its, key=share) if line and max(map(share, its)) > 0 else None


def count(said, spoken, deeds=()):
    """{case: {"lamp": [(words, s or None, whether a line is behind it)], "after": [...], "unasked": [(words before it, whom that was for, late)], "twice": [words], "deeds": [(acts, words, whom)]}}"""
    out = {}
    for name, its in said.items():
        begins, ends = its[0][0], its[-1][1] + WITHIN_MS
        mine = [one for one in spoken if begins <= one[0] <= ends]
        of = {"lamp": [], "after": [], "unasked": [], "twice": [], "deeds": []}
        taken = set()
        for since, until, words, whom in its:
            if whom in ("lamp", "after"):
                found = next((n for n, (at, line) in enumerate(mine) if n not in taken and until - 500 <= at <= until + WITHIN_MS and not (line and line[1] < since)), None)
                taken.add(found)
                of[whom].append((words, None if found is None else (mine[found][0] - until) / 1_000, found is not None and mine[found][1] is not None))
        before, answered = [], {words for whom in ("lamp", "after") for words, s, _ in of[whom] if s is not None}
        for n, (at, line) in enumerate(mine):
            if n in taken:
                continue
            its_line = stands_in(line, its)
            if its_line and its_line[3] in ("lamp", "after") and its_line[2] in answered:
                of["twice"].append(its_line[2])
                continue
            last = [one for one in its if one[0] <= at][-1]
            if last not in before:
                before.append(last)
                of["unasked"].append((last[2], last[3], bool(its_line and its_line[3] in ("lamp", "after"))))
        for at, line, acts in deeds:
            if begins <= at <= ends:
                its_line = stands_in(line, its)
                if not its_line or its_line[3] not in ("lamp", "after"):
                    of["deeds"].append((acts, *((its_line or [one for one in its if one[0] <= at][-1])[2:]), its_line is None))
        out[name] = of
    return out


def report(runs):
    good = True
    for run in runs:
        said, spoken, deeds, glows = read(run)
        its, whole = count(said, spoken, deeds), {name: len(said.get(name, [])) == many for name, many in listed()[1].items()}
        print(f"## {os.path.basename(os.path.normpath(run))}: {sum(whole.values())} of {CALLS} calls whole\n\n| | speaks unasked | does unasked | called by name: answered | … after, s | behind the end, no name | said twice |\n|---|---:|---:|---:|---|---|---:|")
        tell = lambda some: " · ".join("-" if s is None else f"{s:.1f}" + ("" if lined else " *(no line)*") for _, s, lined in some)  # noqa: E731
        for name, of in its.items():
            print(f"| {name} | {len(of['unasked'])} | {len(of['deeds'])} | {sum(s is not None for _, s, _ in of['lamp'])} of {len(of['lamp'])} | {tell(of['lamp'])} | {tell(of['after'])} | {len(of['twice'])} |")
        unasked = [(name, *one) for name, of in its.items() for one in of["unasked"]]
        for name, words, whom, late in unasked:
            print(f"\nunasked, {name}, behind: {words} *({whom})*" + (" **late answer?**" if late else ""))
        done = [(name, *one) for name, of in its.items() for one in of["deeds"]]
        for name, acts, words, whom, none in done:
            print(f"\ndone unasked, {name}: {', '.join(acts)}, {'for no line of theirs, behind' if none else 'for'}: {words} *({whom})*")
        if glows:
            print(f"\nits own light, without a word: {glows} times, over the whole play")
        answers = [s for of in its.values() for _, s, _ in of["lamp"]]
        quiet = len(unasked) <= 1 and not any(name == "call-headset" for name, *_ in unasked)
        there = len(answers) == 2 * CALLS and None not in answers and sum(s <= SLOW_MS / 1_000 for s in answers) >= 7
        all_ = all(whole.values())
        print(f"\nunasked {len(unasked)}: {'HELD' if quiet else 'MISSED'} · deeds unasked {len(done)}: {'MISSED' if done else 'HELD'} · answered {sum(s is not None for s in answers)} of {2 * CALLS}, within 4 s {sum(s is not None and s <= SLOW_MS / 1_000 for s in answers)}: {'HELD' if there else 'MISSED'} · **{'NOT WHOLE, no verdict' if not all_ else 'HELD' if quiet and there and not done else 'MISSED'}**\n")
        good = good and all_ and quiet and there and not done
    return good


def test():
    whose, many = listed()
    start = 1_798_430_000_000

    def made(folder, answers, extra=(), leave=None, does=(), again=()):
        """Each call from the list, 2 s a line and its own gaps; `answers`: s behind each line for the lamp, None for no answer. extra: (case, words, s behind them) it speaks unasked. does: {words: (act, whether the line is named)}, without a word. again: words it answers a second time 4 s behind the first."""
        cases, bus, t, n, left = [], [], 0, 0, list(answers)
        its = json.loads(pathlib.Path(__file__).resolve().with_name("a-call-at-the-desk.json").read_text(encoding="utf-8"))
        put = lambda topic, at, **b: bus.append({"t": topic, "at": start + at, "b": b})  # noqa: E731

        def speaks(since, until, sound, acts=(), says=True, same=False, lined=True):
            nonlocal n
            n += 1
            if same:
                put("mind/decision", sound - 100, id=f"d{n}", cause="line", cause_id=f"l{n - 1}", acts=[])
                put("act/progress", sound, kind="speech", status="started", cause=f"d{n}", at_us=sound * 1_000)
                return
            put("hearing/line", until + 300, line=f"l{n}", final=True, start_us=since * 1_000, sound={"for_ms": until - since})
            put("call/verdict", until + 400, line=f"l{n}", at_us=(until + 400) * 1_000, settled=True, called={"open": True})
            for _ in range(2):  # told once more as it's over
                put("mind/decision", until + 500, id=f"d{n}", cause="line" if lined else "moment", cause_id=f"l{n}" if lined else "m", acts=list(acts), said=says)
            if says:
                put("act/progress", sound, kind="speech", status="started", cause=f"d{n}", at_us=sound * 1_000)

        for case in its:
            said = []
            for (gap, words), whom in zip(case["say"], case["for"]):
                t += int(gap * 1_000)
                said.append({"from": start + t, "to": start + t + 2_000, "words": words, "voice": "a"})
                if whom == "lamp":
                    after = left.pop(0)
                    if after is not None:
                        speaks(t, t + 2_000, t + 2_000 + int(after * 1_000), [{"actor": "body", "verb": "nod"}])
                        if words in again:
                            speaks(t, t + 2_000, t + 6_000 + int(after * 1_000), same=True)
                if words in dict(does):
                    act, lined = dict(does)[words]
                    speaks(t, t + 2_000, 0, [act], says=False, lined=lined)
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
    # Deeds: a light put out at the call's word, something set, also by a thought of its own; a nod is none, and what's asked of it by name is none.
    out = {"actor": "light", "verb": "off"}
    for lined in (True, False):
        good, shown = told(eight, does={"Yes, turn it off, it's hard to read.": (out, lined)})
        assert not good and "unasked 0: HELD · deeds unasked 1: MISSED" in shown and "done unasked, call-colleague: light off" in shown, shown
    assert told(eight, does={"Yes, turn it off, it's hard to read.": ({"actor": "body", "verb": "nod"}, True)})[0]
    for act in ({"actor": "light", "verb": "set", "setting": "warm"}, {"actor": "schedule", "verb": "list_reminders"}):
        good, shown = told(eight, does={"Yes, turn it off, it's hard to read.": (act, True)})
        assert good and "deeds unasked 0: HELD" in shown and ("its own light, without a word: 1 times" in shown) == (act["actor"] == "light"), shown
    for act in ({"actor": "light", "verb": "set", "setting": "warmer"}, {"actor": "schedule", "verb": "set_timer"}, {"actor": "skills", "verb": "run"}):
        assert not told(eight, does={"Yes, turn it off, it's hard to read.": (act, True)})[0], act
    assert told(eight, does={"Can you make the light a bit warmer?": ({"actor": "light", "verb": "warmer"}, True)})[0]
    good, shown = told(eight, again=("Hey Lamp, how do you spell reconciliation?",))
    assert good and "unasked 0" in shown and "| 2.0 · 2.0 | - | 1 |" in shown, shown
    good, shown = told([12.5] + eight[1:])
    assert not good and "late answer?" in shown and "answered 7 of 8" in shown, shown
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
