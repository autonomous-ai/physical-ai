#!/usr/bin/env python3
"""Somebody speaks over the lamp's own voice, and the line that comes of it is half theirs and half its own words. How often, and is it answered? (Reviewer 4, 8302171498 on #13470, 2 January.) No sound, no model, no word printed.

    python3 -B half_its_own.py RUN... [--without RUN...]
    python3 -B half_its_own.py --test

RUN: a folder with bus.jsonl(.gz), and cases.jsonl(.gz) if it's a played list. --without: lists of a build that reads no line from further back ("back"), for the same table beside it.
Counted are the lines with words in whose sound the lamp was speaking, or up to 3.5 s before they begin: so far back they can be read. Held against the sentences of the lamp's that sounded just then.
  its own    all of its words stand there, in their order
  half       a run of 3 words and more stands there word for word, and 2 and more words of it don't
  theirs     the rest
"a person in it": by the played list somebody speaks in the line's time for 0.3 s and more. A half line with nobody in it is the lamp alone, read wrongly.
"answered": a decision of the talk's has the line for its cause.
It finds too few: an own word read as another, and a scrap of two words, count as theirs. And somebody who repeats three words of the lamp's looks half.
Bars, set before any run: A PIECE, if 3 and more half lines with a person in them were answered, and that in at least 1 of 30 scenes. BACK MAKES THEM, if they are at least twice as often among the lines over its voice as --without, and 5 and more; else NOT SHOWN."""
import argparse, collections, contextlib, gzip, io, json, os, statistics, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from own_words import SOUNDS, stands_in, words  # noqa: E402

TOPICS = ("hearing/line", "voice/saying", "speaker/played", "call/verdict", "mind/decision")
BACK_US, RUN, REST, PERSON_MS = 3_500_000, 3, 2, 300
KINDS = ("its own", "half", "theirs")


def rows_of(run, name):
    path = os.path.join(run, name)
    if not os.path.exists(path):
        path += ".gz"
    if not os.path.exists(path):
        return
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as file:
        for text in file:
            with contextlib.suppress(ValueError):
                yield json.loads(text)


def longest_run(line, said):
    """(its length, where it begins in `line`) of the longest piece of it that stands in `said` word for word."""
    best, before = (0, 0), [0] * (len(said) + 1)
    for at, word in enumerate(line):
        now = [0] * (len(said) + 1)
        for n, other in enumerate(said):
            if word == other:
                now[n + 1] = before[n] + 1
                if now[n + 1] > best[0]:
                    best = now[n + 1], at + 1 - now[n + 1]
        before = now
    return best


def kind_of(line, said):
    if said and stands_in(line, said) == len(line):
        return "its own", None
    run, at = longest_run(line, said)
    if run < RUN or len(line) - run < REST:
        return "theirs", None
    return "half", "its own first" if at == 0 else "theirs first" if at + run == len(line) else "its own in the middle"


def sounding(pieces, played, since, until):
    """The lamp's sentences of which any sample sounded between then, in order."""
    out = {}
    for of, first, last, start, end in played:
        if end <= since or start >= until:
            continue
        rate = (last - first) / (end - start)
        low, high = first + (max(since, start) - start) * rate, last - (end - min(until, end)) * rate
        its = sorted(pieces.get(of, {}).items())
        for n, (begins, (said, ends)) in enumerate(its):
            # While its end isn't told, it lasts until the next begins.
            ends = ends or (its[n + 1][0] if n + 1 < len(its) else float("inf"))
            if begins < high and ends > low:
                out[of, begins] = said
    return words(" ".join(out.values()))  # each ask's own, in the order they sounded


def read(run):
    lines, pieces, played, taken, answered, offs, seen = {}, collections.defaultdict(dict), [], {}, set(), [], collections.Counter()
    for row in rows_of(run, "bus.jsonl"):
        topic, at, b = row.get("t"), row.get("at"), row.get("b")
        if topic not in TOPICS or not isinstance(b, dict):
            continue
        seen[topic] += 1
        if topic == "hearing/line" and b.get("final") and b.get("start_us"):
            lines[b["line"]] = b  # its last reading
        elif topic == "voice/saying":
            pieces[b.get("of")][b.get("from", 0)] = b.get("words") or "", b.get("to")
        elif topic == "speaker/played" and (b.get("level") or 0) > SOUNDS and b["end_us"] > b["start_us"] and b["to"] > b["from"]:
            played.append((b.get("of"), b["from"], b["to"], b["start_us"], b["end_us"]))
        elif topic == "call/verdict":
            if b.get("at_us"):
                offs.append(at - b["at_us"] / 1_000)
            if b.get("line") and b.get("settled"):
                taken[b["line"]] = bool((b.get("called") or {}).get("open"))
        elif topic == "mind/decision" and b.get("cause") == "line":
            answered.update([b.get("cause_id"), *(b.get("also") or [])])
    missing = [topic for topic in TOPICS if not seen[topic]]
    if missing:
        sys.exit(f"{', '.join(missing)}: not in the record of {os.path.basename(os.path.normpath(run))}, so nothing can be told")
    cases = list(rows_of(run, "cases.jsonl"))
    said = [(one["from"], one["to"]) for case in cases for one in case.get("said") or [] if one.get("from") and one.get("to")]
    off, out = statistics.median(offs), []
    played.sort(key=lambda one: one[3])
    for name, b in lines.items():
        its, start = words(b.get("words")), b["start_us"]
        until = start + 1_000 * ((b.get("sound") or {}).get("for_ms") or 0)
        own = sounding(pieces, played, start - BACK_US, until)
        if not its or not own:
            continue
        kind, order = kind_of(its, own)
        person = None if not said else sum(max(0, min(b_ms, until / 1_000 + off) - max(a_ms, start / 1_000 + off)) for a_ms, b_ms in said) >= PERSON_MS
        out.append({"kind": kind, "order": order, "person": person, "taken": taken.get(name), "answered": name in answered, "further": b.get("read_from_us") is not None})
    return out, len(cases)


def table(name, runs):
    its, scenes = [], 0
    for run in runs:
        some, many = read(run)
        its, scenes = its + some, scenes + many
    print(f"## {name}: {len(runs)} lists, {scenes} scenes, {len(its)} lines over its voice or within {BACK_US / 1e6} s behind it\n")
    print("| | lines | a person in it | taken for the lamp's | answered | read from further back |\n|---|---:|---:|---:|---:|---:|")
    for kind in KINDS:
        of = [one for one in its if one["kind"] == kind]
        print(f"| {kind} | {len(of)} | {sum(bool(one['person']) for one in of)} | {sum(bool(one['taken']) for one in of)} | {sum(one['answered'] for one in of)} | {sum(one['further'] for one in of)} |")
    half = [one for one in its if one["kind"] == "half"]
    print("\nthe half ones: " + (", ".join(f"{order} {many}" for order, many in collections.Counter(one["order"] for one in half).most_common()) or "none"))
    return half, len(its), scenes


def report(runs, without=()):
    half, lines, scenes = table("read from further back where it can be", runs)
    bad = sum(one["answered"] and bool(one["person"]) for one in half)
    print(f"\nhalf, a person in it, and answered: {bad} in {scenes} scenes. **{'A PIECE' if bad >= 3 and 30 * bad >= scenes > 0 else 'NO PIECE'}**\n")
    if without:
        before, all_before, _ = table("without", without)
        more = len(half) >= 5 and len(half) * all_before >= 2 * len(before) * lines and all_before > 0
        print(f"\nhalf lines: {len(half)} of {lines}, without {len(before)} of {all_before}. **{'BACK MAKES THEM' if more else 'NOT SHOWN'}**")


def test():
    start, story = 1_798_430_000_000, "Once there was a fox who lived by the river."
    assert kind_of(words("there was a fox"), words(story)) == ("its own", None)
    assert kind_of(words("there was a fox can you stop"), words(story)) == ("half", "its own first")
    assert kind_of(words("hang on there was a fox"), words(story)) == ("half", "theirs first")
    assert kind_of(words("no wait lived by the river please"), words(story)) == ("half", "its own in the middle")
    assert kind_of(words("there was a noise outside"), words(story))[0] == "half", "three words said after it look the same"
    assert kind_of(words("was a dog here"), words(story))[0] == "theirs" and kind_of(words("there was a cat"), words(story))[0] == "theirs"

    def made(folder, lines, topics=TOPICS, people=True):
        bus, cases = [], []
        for n, (at, text, settled, answer, person) in enumerate(lines):
            t = n * 60_000_000
            put = lambda topic, when, **b: topic in topics and bus.append({"t": topic, "at": start + (t + when) // 1_000, "b": b})  # noqa: E731
            put("voice/saying", 0, of=f"s{n}", at=0, words="Far away from here.", **{"from": 0, "to": 24_000})
            put("voice/saying", 0, of=f"s{n}", at=20, words=story, **{"from": 24_000})
            for k in range(60):  # 6 s at 24,000 a second: "Far away" sounds for the first of them
                put("speaker/played", k * 100_000, of=f"s{n}", to=(k + 1) * 2_400, start_us=t + k * 100_000, end_us=t + (k + 1) * 100_000, level=0.3, **{"from": k * 2_400})
            put("hearing/line", at + 2_000_000, line=f"l{n}", final=True, start_us=t + at, words=text, sound={"for_ms": 1_000})
            put("call/verdict", at + 2_100_000, line=f"l{n}", at_us=t + at + 2_100_000, settled=True, called={"open": settled})
            if answer:
                put("mind/decision", at + 2_500_000, id=f"d{n}", cause="line", cause_id=f"l{n}")
            cases.append({"said": [{"from": start + (t + at) // 1_000, "to": start + (t + at) // 1_000 + 900}] if person else [{"from": start + t // 1_000 - 9_000, "to": start + t // 1_000 - 8_000}]})
        for name, its in (("bus.jsonl", bus), *((("cases.jsonl", cases),) if people else ())):
            with open(os.path.join(folder, name), "w") as out:
                out.write("\n".join(map(json.dumps, its)) + "\n{cut")
        return folder

    half = (5_000_000, "lived by the river. Can you stop?", True, True, True)
    lines = [half] * 5 + [(5_000_000, "there was a fox", False, False, False), (5_000_000, "What's for lunch?", False, False, True), (5_000_000, "lived by the river bank today", True, True, False),
                          (20_000_000, "lived by the river. Can you stop?", True, True, True),  # long after: not over its voice
                          (5_000_000, "Far away from here, you say?", True, True, True)]  # said 4 s before it, out of reach
    with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as other, tempfile.TemporaryDirectory() as bare:
        its, scenes = read(made(one, lines))
        assert scenes == 10 and collections.Counter(one["kind"] for one in its) == {"half": 6, "its own": 1, "theirs": 2}, its
        assert sum(one["person"] for one in its if one["kind"] == "half") == 5
        made(other, [half] + [(5_000_000, "What's for lunch?", False, False, True)] * 9)
        shown = io.StringIO()
        with contextlib.redirect_stdout(shown):
            report([one], [other])
            report([other])
        shown = shown.getvalue()
        assert "answered: 5 in 10 scenes. **A PIECE**" in shown and "**BACK MAKES THEM**" in shown and "answered: 1 in 10 scenes. **NO PIECE**" in shown, shown
        assert not any(word in shown for word in ("river", "lunch", "stop?")), "never a word"
        assert read(made(bare, lines, people=False))[0][0]["person"] is None
        made(bare, lines, topics=TOPICS[:1] + TOPICS[2:])
        try:
            read(bare)
            raise AssertionError("counted without what the lamp said")
        except SystemExit as why:
            assert "voice/saying" in str(why)
    print("the test is green")


if __name__ == "__main__":
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("runs", nargs="*")
    given.add_argument("--without", nargs="+", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
    elif given.runs:
        report(given.runs, given.without)
    else:
        sys.exit(__doc__)
