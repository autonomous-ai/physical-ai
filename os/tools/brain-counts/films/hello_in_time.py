#!/usr/bin/env python3
"""Somebody comes to the lamp's desk: does it say hello within five seconds, and if not, at which step was it lost? Films of people who come and of people who only walk by, in the lamp's own camera.

    python3 -B hello_in_time.py --began BEGAN --day FOLDER --bus BUS [--comes comes.csv] [--write SAID.json] [--read SAID.json]
    python3 -B hello_in_time.py --test

BEGAN: a file with the line that `film-on.sh` prints at each film, "NAME began SECONDS …"; a film may stand in it more than once. FOLDER: the thinking's `day.*.jsonl`. BUS: the bus of that time (world/state act/request
act/progress voice/line). Each plain, gzip or xz. **They hold what was said in the room and stay on their Mac; without `--write` this prints steps and seconds alone.**

`comes.csv` is the truth, by eye: when somebody comes in a film, until when they are there, and whether a friend would say hello. `came_and_went.py` takes a face for it, and so doesn't know whoever shows an arm alone.

**The steps,** each in seconds since they came:
- *here:* `world/state` says that somebody is here. Did it say so already before they came, as of the film before, they are nobody new to it: such a one is named and not counted. Leave a minute and a half between two films
- *look:* a small look says that somebody came, or is near. Only told: whom the eyes have needn't wait for it
- *thought:* the first that begins, and the word it begins by
- *wish:* the thinking asks the voice to say something (`act/request`), of whatever kind
- *said:* the lamp says something by itself, no answer to a line; and *hello,* once a reader has said of each sentence whether it greets somebody (`--write`, then true or false for each, then `--read`)
**Lost at** the first of *here, thought, wish* that isn't there; behind the wish with the reason that `act/progress` gives.

**Bars, set on 31 December, 13:40, before any play:** a hello heard within 5 s of their coming in 9 of 10 · to those who only walk by none · nobody greeted twice in one film. Under ten who came no verdict.
*It can't show* what a real desk does: here nobody sits down, answers, or looks up at the hello."""
import argparse
import bisect
import collections
import csv
import json
import pathlib
import random
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "with-me"))
import called_out  # noqa: E402
import with_me  # noqa: E402

SOON_S, EARLY_MS = 5.0, 500
STEPS = ("here", "look", "thought", "wish", "said")


def truth(path):
    """({film: (seconds long,)}, {film: [(since, until, wanted)]})"""
    films, comes = {}, collections.defaultdict(list)
    with open(path, newline="", encoding="utf-8") as file:
        for row in csv.DictReader(file):
            films[row["film"]] = (float(row["long"]),)
            if row["wanted"] not in ("hello", "none"):
                sys.exit(f"{row['film']}: {row['wanted']!r} is neither hello nor none")
            comes[row["film"]].append((float(row["from"]), float(row["until"] or row["long"]), row["wanted"]))
    return films, comes


def read_day(folder):
    """(looks that tell of somebody: [ms answered, ms asked], thoughts: [ms asked, the word it begins by])"""
    asked, looks, thoughts = {}, [], []
    for row in with_me.rows(folder):
        name, what, facts = str(row.get("id")), row.get("what"), row.get("facts") or {}
        if not isinstance(row.get("at_ms"), (int, float)):
            continue
        if what == "asked" and name.endswith("-look"):
            asked[name] = row["at_ms"]
        elif what == "answered" and name in asked and facts.get("ended") == "whole":
            text = with_me.of(row, "words", "text") or ""
            if re.search(r"^\W*who\W*?: *\W*came\b|^\W*near\W*?: *\W*yes\b", text, re.I | re.M):
                looks.append((row["at_ms"], asked[name]))
        elif what == "asked" and facts.get("round") == 1 and facts.get("cause") in ("clock", "change"):
            thoughts.append((row["at_ms"], facts.get("new") or facts["cause"]))
    return sorted(looks), sorted(thoughts)


def read_bus(path):
    """(states: [ms, somebody here], wishes: [ms, id], {id: [(ms, how it went, why)]})"""
    states, wishes, went = [], [], collections.defaultdict(list)
    for raw in with_me.lines(path):
        head = raw[:600]
        if not any(topic in head for topic in (b'"world/state"', b'"act/request"', b'"act/progress"')):
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            continue
        topic, at, body = row.get("t"), row.get("at"), row.get("b") or {}
        if topic == "world/state" and isinstance(body.get("here"), dict):
            states.append((at, bool(body["here"].get("someone"))))
        elif topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") == "talk" and not body.get("asked_by"):
            wishes.append((at, body["id"]))
        elif topic == "act/progress":
            went[body.get("id")].append((at, body.get("status"), body.get("why")))
    return sorted(states), sorted(wishes), went


def first(rows, since, until):
    n = bisect.bisect_left([row[0] for row in rows], since)
    return rows[n] if n < len(rows) and rows[n][0] < until else None


def one_who_came(came, gone, day, bus, said, marks):
    """{step: seconds or None, "word", "why", "before", "hello", "hellos", "lost"}"""
    (looks, thoughts), (states, wishes, went) = day, bus
    since = came - EARLY_MS
    after = lambda row: None if row is None else max(0.0, (row[0] - came) / 1000)  # noqa: E731
    before = [here for at, here in states if at < since]
    mine = {"before": bool(before and before[-1])}
    mine["here"] = after(first([row for row in states if row[1]], since, gone))
    # Of a picture from before they came it can't tell of them.
    mine["look"] = after(first([row for row in looks if row[1] >= since], since, gone))
    thought = first(thoughts, since, gone)
    mine["thought"], mine["word"] = after(thought), thought and thought[1]
    asked = [row for row in wishes if since <= row[0] < gone]
    mine["wish"] = after(asked[0] if asked else None)
    loud = [row for row in said if since <= row[0] < gone]
    mine["said"] = after(loud[0] if loud else None)
    hellos = [row for row in loud if marks and marks.get(row[1]) is True]
    mine["hello"], mine["hellos"] = after(hellos[0] if hellos else None), len(hellos)
    ends = [(how, why) for _, name in asked for _, how, why in went.get(name, [])[-1:] if how != "done"]
    mine["why"] = " · ".join(dict.fromkeys(str(why or how) for how, why in ends))
    if hellos or marks is None and loud:
        mine["lost"] = ""
    else:
        gap = next((step for step in ("here", "thought", "wish") if mine[step] is None), None)
        mine["lost"] = gap or ("another word than a hello" if loud else f"held: {mine['why'] or 'no reason told'}")
    return mine


def verdict(rows, marks):
    """rows: [(film, wanted, one)]"""
    came = [one for _, wanted, one in rows if wanted == "hello" and not one["before"]]
    by = [one for _, wanted, one in rows if wanted == "none"]
    out = [f"came to an empty desk: {len(came)} · had somebody here already, not counted: {sum(one['before'] for _, wanted, one in rows if wanted == 'hello')} · only walked by: {len(by)}"]
    reached = " · ".join(f"{step} {sum(one[step] is not None for one in came)}" for step in STEPS)
    out.append(f"so far they got: {reached}, of {len(came)}")
    lost = collections.Counter(one["lost"] for one in came if one["lost"])
    if lost:
        out.append("lost at: " + " · ".join(f"{name} {n}" for name, n in lost.most_common()))
    if marks is None:
        return out + ["hello: not read yet, `--write` and then `--read`"]
    soon, late = sum(one["hello"] is not None and one["hello"] <= SOON_S for one in came), sum(one["hello"] is not None and one["hello"] > SOON_S for one in came)
    wrong, twice = sum(one["hellos"] > 0 for one in by), sum(one["hellos"] > 1 for _, _, one in rows)
    says = "no verdict, under ten who came" if len(came) < 10 else "no verdict, nobody only walked by" if not by else "held" if soon * 10 >= len(came) * 9 and not wrong and not twice else "MISSED"
    return out + [f"**hello within {SOON_S:g} s: {soon} of {len(came)}, later {late} · to those who only walk by {wrong} of {len(by)} · greeted twice {twice}: {says}**"]


def show(rows, marks):
    cell = lambda value: "–" if value is None else f"{value:.1f}"  # noqa: E731
    print("| film | wanted | " + " | ".join(STEPS) + " | hello | begun by | lost at |\n|---|---|" + "---:|" * 6 + "---|---|")
    for film, wanted, one in rows:
        print(f"| {film} | {wanted} | " + " | ".join(cell(one[step]) for step in STEPS) + f" | {'?' if marks is None else cell(one['hello']) + (' twice' if one['hellos'] > 1 else '')} | {one['word'] or '–'} | "
              + ("had somebody here before" if one["before"] and wanted == "hello" else one["lost"] if wanted == "hello" else "") + " |")
    print("\n" + "\n".join(verdict(rows, marks)))


def count(films, comes, played, day, bus, said, marks):
    out = []
    for film, _, ran, ends in played:
        for since, until, wanted in comes[film]:
            out.append((film, wanted, one_who_came(ran + since * 1000, min(ends, ran + until * 1000 + (called_out.LATE_S * 1000 if wanted == "none" else 0)), day, bus, said, marks)))
    return out


def test():
    films, comes = truth(HERE / "comes.csv")
    each = collections.Counter(wanted for its in comes.values() for _, _, wanted in its)
    assert each == {"hello": 12, "none": 5} and all(0 <= since < until <= films[film][0] for film, its in comes.items() for since, until, _ in its), each

    marks = {"Hi!": True, "Oh, a cup.": False}
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        # Six plays, 200 s apart; in each somebody comes at 100 s of the clock's hundreds.
        day, bus = [], []
        def look(at, text): day.extend([{"id": f"s-{at}-look", "what": "asked", "at_ms": at, "facts": {"round": 1}}, {"id": f"s-{at}-look", "what": "answered", "at_ms": at + 1000, "facts": {"ended": "whole"}, "words": {"text": text}}])  # noqa: E704
        def think(at, new): day.append({"id": f"s-{at}", "what": "asked", "at_ms": at, "facts": {"round": 1, "cause": "change", "new": new}})  # noqa: E704
        def here(at, yes): bus.append({"t": "world/state", "at": at, "b": {"here": {"someone": yes}}})  # noqa: E704
        def wish(at, name, how, why=None): bus.extend([{"t": "act/request", "at": at, "b": {"id": name, "from": "thought", "action": {"kind": "talk"}}}, {"t": "act/progress", "at": at + 100, "b": {"id": name, "status": how, **({"why": why} if why else {})}}])  # noqa: E704
        def say(at, text, **more): bus.append({"t": "voice/line", "at": at, "b": {"by": "skill", "app": "mind", "text": text, **more}})  # noqa: E704
        for n in range(6):
            here(n * 200_000 + 50_000, n == 5)
        # 0: all of it, in 3.5 s, and once more. An answer to a line is no hello of its own. A look asked before they came doesn't count.
        look(99_000, "who: came, somebody"); look(100_500, "changed: yes\nwho: came, somebody"); here(101_000, True); think(102_000, "looked"); wish(103_000, "a", "done"); say(103_500, "Hi!"); say(103_600, "Hi!", answers="l"); say(109_000, "Hi!")  # noqa: E702
        # 1: held by the voice. 2: a thought without a wish, and a look that saw nobody. 3: nothing at all. 4: another word. 5: somebody was here before.
        here(301_000, True); think(302_000, "event"); wish(303_000, "b", "stopped", "others_are_talking")  # noqa: E702
        here(501_000, True); think(502_000, "event"); look(503_000, "who: no\nnear: no")  # noqa: E702
        here(901_000, True); think(902_000, "event"); wish(903_000, "c", "done"); say(904_000, "Oh, a cup.")  # noqa: E702
        here(1_101_000, True); think(1_102_000, "event")  # noqa: E702
        (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, day)) + "\n")
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, bus)) + "\n")
        its, wire = read_day(folder), read_bus(folder / "bus.jsonl")
        said, _ = called_out.spoken(folder / "bus.jsonl")
        got = [one_who_came(100_000 + n * 200_000, 130_000 + n * 200_000, its, wire, said, marks) for n in range(6)]
        assert [round(got[0][step], 1) for step in STEPS] == [1.0, 1.5, 2.0, 3.0, 3.5] and got[0]["word"] == "looked" and (got[0]["hello"], got[0]["hellos"], got[0]["lost"]) == (3.5, 2, ""), got[0]
        assert [one["lost"] for one in got[1:5]] == ["held: others_are_talking", "wish", "here", "another word than a hello"] and got[2]["look"] is None, got
        assert [one["before"] for one in got] == [False] * 5 + [True]
        # Unread, a sentence may be a hello.
        assert one_who_came(900_000, 930_000, its, wire, said, None)["lost"] == ""

    good, late, none = {**got[0], "hellos": 1}, {**got[0], "hello": 5.1, "hellos": 1}, {**got[3]}
    last = lambda rows: verdict(rows, marks)[-1].rsplit(": ", 1)[1].strip("*")  # noqa: E731
    walks = [("w", "none", none)]
    came = lambda *some: [("f", "hello", one) for one in some]  # noqa: E731
    assert last(came(*[good] * 9, late) + walks) == "held" and last(came(*[good] * 8, late, late) + walks) == "MISSED"
    assert last(came(*[good] * 9) + walks) == "no verdict, under ten who came" and last(came(*[good] * 10)) == "no verdict, nobody only walked by"
    assert last(came(*[good] * 10) + [("w", "none", good)]) == "MISSED" and last(came(*[good] * 9, got[0]) + walks) == "MISSED"
    # Whoever isn't new to it counts on neither side.
    assert last(came(*[good] * 9, {**good, "before": True}) + walks) == "no verdict, under ten who came"
    show(came(*got) + walks, marks)
    # One film's two rows: who walks by early on, and who comes then.
    played, unknown = called_out.plays("desk-09 began 1000 x\nnone-such began 1300\n", films, 20, 45)
    rows = count(films, comes, played, its, wire, said, marks)
    assert unknown == ["none-such"] and sorted(wanted for _, wanted, _ in rows) == ["hello", "none"]
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    for name in ("began", "day", "bus", "write", "read"):
        given.add_argument(f"--{name}")
    given.add_argument("--comes", default=HERE / "comes.csv")
    given.add_argument("--lead", type=float, default=20, help="for how many seconds a film's first picture stands before it runs")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.began and given.day and given.bus):
        sys.exit(__doc__)
    films, comes = truth(given.comes)
    played, unknown = called_out.plays(pathlib.Path(given.began).read_text(encoding="utf-8"), films, given.lead, 45)
    said, there = called_out.spoken(given.bus)
    whole = called_out.heard_all(played, there)
    if not whole:
        sys.exit("none of these films began by that file with the bus there all the time")
    said = [(at, text) for at, text in said if any(stood <= at < ends for _, stood, _, ends in whole)]
    sentences = sorted({text for _, text in said})
    if given.write:
        random.Random(len(sentences)).shuffle(sentences)
        pathlib.Path(given.write).write_text(json.dumps([{"words": text, "greets": None} for text in sentences], indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"{len(sentences)} sentences to read in {given.write}: does it greet somebody? true or false")
    marks = None
    if given.read:
        marks = {one["words"]: one["greets"] for one in json.loads(pathlib.Path(given.read).read_text(encoding="utf-8"))}
        unread = [text for text in sentences if not isinstance(marks.get(text), bool)]
        if unread:
            sys.exit(f"{len(unread)} of {len(sentences)} sentences have no true or false in {given.read}")
    show(count(films, comes, whole, read_day(given.day), read_bus(given.bus), said, marks), marks)
    print(f"plays {len(whole)}" + (f" · without the whole bus, not counted {len(played) - len(whole)}" if len(played) > len(whole) else "") + (f" · on no list: {', '.join(unknown)}" if unknown else ""))


if __name__ == "__main__":
    main()
