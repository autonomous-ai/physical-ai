#!/usr/bin/env python3
"""How often does the lamp's own look cry wolf among people, and what comes of it? By its own record: each small look is asked how badly somebody would be hurt, of the very pictures and people it's about (the PM on #13270, 31 December, 9:08, in the place of a witness beside it).

    python3 -B hurt_in_the_day.py FOLDER --day YYYY-MM-DD --from HH:MM --to HH:MM [--from … --to …] [--bus BUS] [--dangers N] [--words]
    python3 -B hurt_in_the_day.py --test

FOLDER: the thinking's `day.*.jsonl`; BUS: the bus of that time, for what was said aloud; plain, gzip or xz. **They are people's words and stay where they are: without `--words` this prints numbers alone, and no clock time.**
With `--words` each stretch is printed whole, for whoever may read that record, there and nowhere else.

- **A stretch:** one "badly" and those behind it, with no other answer of the look between them. The lamp calls out at the first, and anew once a look has said no.
- **Thoughts begun by a danger (`new: danger`),** all that came whole: it calls out anew as well where the look has found a new thing or somebody who came (`Hurt::anew`), so one stretch may be five cries (Reviewer 6, 8241770627 on #13331). **Both bars go by whichever is more, stretches or these.**
- **What came of it, within a minute of its first:** a thought begun by it · one of the thoughts wished to say something · the voice said something of its own accord. *Whether that was the warning is for whoever reads it.*
- **Hours** are those in which it could look: where more than ten minutes lie between two looks, only ten count. Hours in which nobody sat there count too, and hardly a look is asked in them: an hour here is one of the clock, not one with people.

**Bars, those set before any hour for the witness (Look-up, 31 December, before 5:00), as they stand:** at most one stretch an hour that was no danger, over all hours, and never three within one hour · the `hurt` line in 95 of 100 looks · under 1,000 looks no "held".
Gone with the witness is "none in an empty room": this record isn't asked for faces. *New, for a word before the thousand are full: how many an hour it may be at the most, nineteen times in twenty, by how many were seen (Poisson). Three quiet hours are the least that say "at most one an hour".*"""
import argparse
import datetime
import json
import math
import os
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "with-me"))
import with_me  # noqa: E402

BEHIND_MS, REST_MS, HOUR_MS = 60_000, 600_000, 3_600_000


def said(text, label):
    found = re.findall(rf"^\W*{label}\W*?:[ *]*(.*)$", text or "", re.I | re.M)
    return found[-1].strip().strip('"* ') if found else None


def is_bad(text):
    return bool(re.match(r"\W*badly\b", said(text, "hurt") or "", re.I))


def read(folder, spans):
    """(looks, thoughts) in these spans: [(ms asked, text)], [(ms asked, what was new, text or None)]"""
    asked, looks, thoughts = {}, [], {}
    within = lambda at: any(since <= at < until for since, until in spans)  # noqa: E731
    for row in with_me.rows(folder):
        name, what, facts = str(row.get("id")), row.get("what"), row.get("facts") or {}
        if not isinstance(row.get("at_ms"), (int, float)):
            continue
        if what == "asked" and facts.get("round") == 1:
            asked[name] = (row["at_ms"], facts.get("new"))
            if facts.get("cause") in ("clock", "change") and any(since <= row["at_ms"] < until + BEHIND_MS for since, until in spans):
                thoughts[name] = [row["at_ms"], facts.get("new"), None]
        elif what == "answered" and facts.get("ended") == "whole":
            text = with_me.of(row, "words", "text") or ""
            if name.endswith("-look"):
                at = asked.get(name, (row["at_ms"], None))[0]
                if within(at) and text:
                    looks.append((at, text))
            elif name in thoughts:
                thoughts[name][2] = text
    return sorted(looks), sorted(map(tuple, thoughts.values()), key=lambda one: one[0])


def spoken(path):
    """[(ms, words)] of what the voice said of its own accord: signed `skill` with `mind` as its app, and never an answer (`pai-speak`'s `door.rs`)."""
    out = []
    for raw in with_me.lines(path):
        if b'"voice/line"' in raw[:600]:
            try:
                row = json.loads(raw)
            except ValueError:
                continue
            one = row.get("b") or {}
            if one.get("by") == "skill" and one.get("app") == "mind" and one.get("text") and not one.get("answers"):
                out.append((row["at"], one["text"]))
    return sorted(out)


def stretches(looks):
    out, before = [], False
    for look in looks:
        if is_bad(look[1]):
            out.append([look]) if not before else out[-1].append(look)
        before = is_bad(look[1]) or before and not said(look[1], "hurt")
    return out


def at_most(seen):
    """How many there may be in truth, nineteen times in twenty, where so many were seen."""
    low, high = 0.0, 10.0 + 3 * seen
    for _ in range(60):
        half = (low + high) / 2
        few = sum(math.exp(-half) * half**n / math.factorial(n) for n in range(seen + 1))
        low, high = (half, high) if few > .05 else (low, half)
    return high


def count(looks, thoughts, voice, dangers=0, words=False):
    """Prints the table, and gives (verdict, {what: number})."""
    apart = stretches(looks)
    hours = sum(min(REST_MS, new[0] - old[0]) for old, new in zip(looks, looks[1:])) / HOUR_MS
    has = sum(said(text, "hurt") is not None for _, text in looks)
    begins, cries = [one[0][0] for one in apart], [at for at, new, text in thoughts if new == "danger" and text]
    most = max((sum(at <= other < at + HOUR_MS for other in its) for its in (begins, cries) for at in its), default=0)
    many = max(len(begins), len(cries))
    sums = {"looks": len(looks), "with the line": has, "hours": hours, "badly": sum(map(len, apart)), "stretches": len(apart), "cries": len(cries), "most in an hour": most, "thought": 0, "wished": 0, "said": 0}
    told = []
    for n, one in enumerate(apart, 1):
        begin = one[0][0]
        near = [thought for thought in thoughts if begin <= thought[0] < begin + BEHIND_MS]
        danger = next((thought for thought in near if thought[1] == "danger"), None)
        wish = next((thought for thought in near if "talk" in (with_me.wishes(thought[2]) or [])), None)
        loud = None if voice is None else next((line for line in voice if begin <= line[0] < begin + BEHIND_MS), None)
        for name, thing in (("thought", danger), ("wished", wish), ("said", loud)):
            sums[name] += thing is not None
        after = lambda thing: "no" if thing is None else f"{(thing[0] - begin) / 1000:.0f} s"  # noqa: E731,B023
        told.append(f"| {n} | {len(one)} | {after(danger)} | {after(wish)} | {'?' if voice is None else after(loud)} |")
        if words:
            told.append(f"  - next: {said(one[0][1], 'next')} · hurt: {said(one[0][1], 'hurt')} · seen: {said(one[0][1], 'seen')}\n  - thought: {said((danger or (0, 0, ''))[2], 'thought')} · said: {loud[1] if loud else '-'}")
    print(f"{len(looks)} looks in {hours:.1f} hours, {has} with a `hurt` line; \"badly\" {sums['badly']} times, in {len(apart)} stretches; {len(cries)} thoughts begun by a danger; of whichever is more at most {most} within one hour")
    if told:
        print("\n| stretch | looks | a thought begun by it, after | a wish to say something, after | said aloud, after |\n|---:|---:|---:|---:|---:|\n" + "\n".join(told))
    wrong = many - dangers
    if hours:
        print(f"\nfalse ones an hour: {wrong / hours:.2f} seen, {at_most(max(0, wrong)) / hours:.1f} at the most, nineteen times in twenty")
    if has * 100 < 95 * len(looks) or not looks:
        word = "no verdict: the line is missing too often" if looks else "no verdict: not one look"
    elif wrong > max(1.0, hours) or most - dangers >= 3:
        word = "MISSED, unless whoever reads them says that they were dangers"
    elif len(looks) < 1_000:
        word = f"no verdict yet, {1_000 - len(looks)} looks more; nothing against it so far"
    else:
        word = "held"
    print(f"\n**{word}**")
    return word, sums


def test():
    day = 1_767_100_000_000

    def folder_of(made, looks, thoughts=(), pack=None):
        rows = []
        for n, (at, hurt) in enumerate(looks):
            one = {"by": "stream", "id": f"s-{n}-look"}
            rows += [{**one, "what": "asked", "at_ms": at, "facts": {"round": 1, "cause": "look", "new": "another"}}, {**one, "what": "answered", "at_ms": at + 2_000, "facts": {"ended": "whole"}, "words": {"text": "changed: no\nnext: they go on" + (f"\nhurt: {hurt}" if hurt else "")}}]
        for n, (at, new, text) in enumerate(thoughts):
            one = {"by": "stream", "id": f"t-{n}"}
            rows += [{**one, "what": "asked", "at_ms": at, "facts": {"round": 1, "cause": "clock", "new": new}}, {**one, "what": "answered", "at_ms": at + 1_000, "facts": {"ended": "whole"}, "words": {"text": text}}]
        data = ("\n".join(map(json.dumps, rows)) + "\n").encode()
        pathlib.Path(made, "day.1.jsonl").write_bytes(pack(data) if pack else data)
        return read(made, [(day, day + 24 * HOUR_MS)])
    every = lambda n, bad=(), step=10_000: [(day + step * k, "**badly**, somebody" if k in bad else "not at all") for k in range(n)]  # noqa: E731
    with tempfile.TemporaryDirectory() as made:
        import lzma
        looks, thoughts = folder_of(made, every(1_100), pack=lzma.compress)
        word, sums = count(looks, thoughts, [])
        assert word == "held" and sums["looks"] == 1_100 and 3.0 < sums["hours"] < 3.1, (word, sums)
        # One stretch of three looks: a thought by it after 3 s, a wish in it, said aloud after 5 s.
        talk = "thought: it burns\nactions:\n- talk: Fire!"
        looks, thoughts = folder_of(made, every(1_100, (5, 6, 7)), [(day + 53_000, "danger", talk), (day + 40_000, "clock", talk), (day + 300_000, "danger", talk)])
        bus = pathlib.Path(made, "bus.jsonl")
        bus.write_text("\n".join(json.dumps({"t": "voice/line", "at": day + at, "b": one}) for at, one in ((55_000, {"by": "skill", "app": "mind", "text": "Fire!"}), (52_000, {"by": "lamp", "answers": "l-1", "text": "Four."}), (51_000, {"by": "skill", "app": "timer", "text": "Tea."}))))
        voice = spoken(bus)
        assert voice == [(day + 55_000, "Fire!")]
        word, sums = count(looks, thoughts, voice)
        assert word == "held" and [sums[name] for name in ("badly", "stretches", "thought", "wished", "said")] == [3, 1, 1, 1, 1], sums
        assert count(looks, [], None)[1]["said"] == 0
        # Forty "badly" in a row are one stretch, and five cries, as somebody comes or a cup is put down each time (Reviewer 6).
        looks, thoughts = folder_of(made, every(1_100, range(100, 140)), [(day + 1_000_000 + 80_000 * n + 3_000, "danger", talk) for n in range(5)])
        word, sums = count(looks, thoughts, [])
        assert word.startswith("MISSED") and (sums["stretches"], sums["cries"], sums["most in an hour"]) == (1, 5, 5), (word, sums)
        assert count(looks, thoughts, [], dangers=4)[0] == "held"
        # One that failed calls nothing out; it's the next that does.
        assert count(looks, [(at, new, None) for at, new, _ in thoughts[1:]] + thoughts[:1], [])[1]["cries"] == 1
        # Three within an hour are too many, though there are three hours; read as dangers they aren't. Yes and no by turns is anew each time.
        looks, _ = folder_of(made, every(1_100, (5, 60, 200)))
        assert count(looks, [], [])[0].startswith("MISSED") and count(looks, [], [], dangers=1)[0] == "held"
        assert len(stretches(folder_of(made, every(1_100, range(100, 150, 2)))[0])) == 25
        assert count(folder_of(made, every(1_100, (5, 500, 1_000)))[0], [], [])[0] == "held"
        # A few looks say nothing yet, and say so; two false ones in half an hour are a miss at once.
        assert count(folder_of(made, every(180))[0], [], [])[0].startswith("no verdict yet, 820")
        assert count(folder_of(made, every(180, (5, 60)))[0], [], [])[0].startswith("MISSED")
        assert count(folder_of(made, [(at, None) for at, _ in every(1_100)])[0], [], [])[0] == "no verdict: the line is missing too often" and count([], [], [])[0] == "no verdict: not one look"
        # Two hours with nobody looking are no hours of looks.
        shut = every(300) + [(at + 2 * HOUR_MS, hurt) for at, hurt in every(300, step=10_000)]
        assert count(folder_of(made, shut)[0], [], [])[1]["hours"] < 2
        folder_of(made, every(10))
        assert len(read(made, [(day, day + 35_000), (day + 80_000, day + 90_000)])[0]) == 5
    assert [round(at_most(n), 2) for n in (0, 1, 2)] == [3.0, 4.74, 6.3]
    assert is_bad("**Hurt:** Badly, a child") and not is_bad("hurt: not badly") and not is_bad("hurt: a little")
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin", action="append")
    given.add_argument("--to", action="append")
    given.add_argument("--bus")
    given.add_argument("--dangers", type=int, default=0)
    given.add_argument("--words", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.folder and given.day and given.begin and given.to) or len(given.begin) != len(given.to):
        sys.exit(__doc__)
    at = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1_000)  # noqa: E731
    looks, thoughts = read(given.folder, [(at(begin), at(to)) for begin, to in zip(given.begin, given.to)])
    count(looks, thoughts, spoken(given.bus) if given.bus else None, given.dangers, given.words)


if __name__ == "__main__":
    main()
