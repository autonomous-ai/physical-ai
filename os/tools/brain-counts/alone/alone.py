#!/usr/bin/env python3
"""While nobody is there: does whatever happens begin the next thought (`os/docs/when-it-thinks.md`, step 1)?

    python3 alone.py BUS...        # bus.jsonl[.gz] ({at, t, b} a line), or folders with one; no model, writes nothing, prints numbers alone
    python3 alone.py --test

For each of the world's events and each line with words: was somebody there as the step before it began, which step came next, how long until that began, and was it that change's or the clock's. The eleven kinds begin one
since 23 December, whoever is there; all others, and lines, begin one only with nobody there. A thought stands on the bus with when it began, so the wait is the event's until then, a step still running included.
**Bars, before a lamp has it.** Nobody there: the step after any of them is a change's in 95 of 100 or more, today the lines and the other kinds are the clock's · until it begins it takes no longer than today, in the middle and in nine
of ten, by a tenth at most · as many steps a minute as today, by a tenth. Somebody there: steps called a change's with none of the eleven before them stay under 2 of 100. Fewer than 30 events alone, and it shows nothing."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

ELEVEN = {"arrived", "left", "face_came", "known", "facing", "touch", "called", "laughed", "faced_line", "hand_raised", "sudden_sound"}
OWN = {"outcome", "task_began"}
TOPIC = re.compile(r'"t"\s*:\s*"([^"]+)"')
SOMEONE = re.compile(r'"here"\s*:\s*\{[^{}]*?"someone"\s*:\s*(true|false)')
IN_VIEW = re.compile(r'"people_in_view"\s*:\s*(\d+)')
AT = re.compile(r'"at"\s*:\s*(\d+)')
# Between two steps so far apart it wasn't thinking: off, or without its model.
GAP_S = 60


def rows(path):
    """(seconds, what, of it): `there` with whether somebody is, `event` with its kind, `line`, `step` with its cause."""
    path = pathlib.Path(path)
    if path.is_dir():
        path = next(one for one in (path / "bus.jsonl", path / "bus.jsonl.gz") if one.exists())
    late = []
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", encoding="utf-8", errors="replace") as file:
        for text in file:
            topic = TOPIC.search(text[:400]) or TOPIC.search(text[-400:])
            topic = topic and topic[1]
            if topic == "world/state":
                someone, at = SOMEONE.search(text), AT.search(text[:400]) or AT.search(text[-400:])
                if someone and at:
                    seen = IN_VIEW.search(text)
                    yield int(at[1]) / 1000, "there", someone[1] == "true" or bool(seen and int(seen[1]))
                continue
            if topic not in ("world/events", "hearing/line", "thought/step"):
                continue
            try:
                row = json.loads(text)
                at, body = row["at"] / 1000, row["b"]
                if topic == "world/events":
                    late.append(at - body["at_us"] / 1e6)
                    yield at, "event", body["kind"]
                elif topic == "hearing/line":
                    if body.get("final") and body.get("words", "").strip() and not body.get("again"):
                        yield at, "line", "a line"
                else:
                    yield body["at_us"] / 1e6, "step", body["cause"]
            except (ValueError, KeyError, TypeError, AttributeError):
                continue
    # Between the wall's clock and the lamp's own, by which a step says when it began.
    yield sorted(late)[len(late) // 2] if late else None, "clock", None


def count(path):
    every = list(rows(path))
    between = every.pop()[0]
    if between is None:
        return None
    steps = sorted((at + between, of) for at, what, of in every if what == "step")
    told = sorted((at, what, of) for at, what, of in every if what != "step")
    out = {"waits": [], "alone": [0, 0.0], "there": [0, 0]}
    there, waiting, before, n = None, [], None, 0
    for at, cause in steps:
        while n < len(told) and told[n][0] <= at:
            when, what, of = told[n]
            n += 1
            if what == "there":
                there = of
            elif of not in OWN and before:
                waiting.append((when, "the eleven" if of in ELEVEN else "a line" if what == "line" else "another event"))
        if before and at - before[0] <= GAP_S:
            alone = before[1] is False
            if alone:
                out["alone"][0] += 1
                out["alone"][1] += at - before[0]
                out["waits"] += [(kind, at - when, cause == "change") for when, kind in waiting]
            elif before[1] and there:
                out["there"][0] += 1
                out["there"][1] += cause == "change" and not any(kind == "the eleven" for _, kind in waiting)
        waiting, before = [], (at, there)
    return out


def tell(found):
    at = lambda some, share: sorted(some)[min(len(some) - 1, int(share * len(some)))] if some else 0
    print(f"{'nobody there':<15}{'came':>6}{'next step is its change':>26}{'until it begins: middle':>26}{'nine of ten':>13}")
    for kind in ("the eleven", "a line", "another event"):
        some = [one for one in found["waits"] if one[0] == kind]
        waits = [wait for _, wait, _ in some]
        print(f"{kind:<15}{len(some):>6}{sum(change for *_, change in some):>19} ({100 * sum(change for *_, change in some) / max(len(some), 1):>3.0f}%){at(waits, 0.5):>24.1f} s{at(waits, 0.9):>11.1f} s")
    steps, seconds = found["alone"]
    print(f"nobody there: {steps} steps in {seconds / 60:.0f} min, {60 * steps / max(seconds, 1):.1f} a minute")
    print(f"somebody there: {found['there'][0]} steps, called a change's with none of the eleven before them: {found['there'][1]}")


def main(paths):
    whole = {"waits": [], "alone": [0, 0.0], "there": [0, 0]}
    for path in paths:
        found = count(path)
        if found is None:
            print("a recording without `world/events`: left out")
            continue
        for key, some in found.items():
            whole[key] = whole[key] + some if key == "waits" else [one + other for one, other in zip(whole[key], some)]
    tell(whole)


def test():
    clock, lines = 1_000_000, []
    put = lambda s, topic, body: lines.append(json.dumps({"at": int((clock + s) * 1000), "t": topic, "b": body}))
    step = lambda s, cause: put(s + 1.9, "thought/step", {"at_us": int(s * 1e6), "cause": cause})
    event = lambda s, kind: put(s, "world/events", {"kind": kind, "at_us": int(s * 1e6)})
    there = lambda s, someone, many: put(s, "world/state", {"people_in_view": many, "here": {"someone": someone, "since_us": 1}})
    there(0, False, 0), step(1, "clock"), event(2, "hand_on"), event(2.5, "outcome")
    step(3, "change")
    # From behind: they are there from their first word on, and it goes by the step before.
    there(4, True, 0), put(4.5, "hearing/line", {"final": True, "words": "x"})
    step(5, "clock"), event(6, "talking"), step(7, "change"), event(8, "facing"), step(9, "change")
    step(100, "clock")
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "bus.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")
        found = count(folder)
    rounded = [(kind, round(wait, 1), change) for kind, wait, change in found["waits"]]
    assert rounded == [("another event", 1.0, True), ("a line", 0.5, False)], rounded
    assert found["alone"] == [2, 4.0] and found["there"] == [2, 1], found
    tell(found)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        main(sys.argv[1:])
    else:
        sys.exit(__doc__)
