#!/usr/bin/env python3
"""81 moves of 5 cm and more an hour with people at the desk who talk with somebody else; 12 are wanted (row 3; print `h1330-calm`, 31 December). 42 were a thought's, 23 told by nobody. Which acts are they, what had begun the thought, and what are those of nobody?
No model is asked and nothing is written. It prints counts, sizes, and the names of acts that stand in this repository; any other is "one of its own".

    python3 -B what_moves_it.py RECORD BUS... --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`; BUS: what restless/how_big.py reads, `body/joint_states` with it
    python3 -B what_moves_it.py --test

Moves, sizes and who asked are how_big.py's. **A thought's move** is laid to the ask it came from, by the ids in `act/progress`, `<thought>-<n>`, and by that to what the thought waited for (the record's `new`). A skill it had picked stands as that.
*Until 15:30 on 31 December it was laid to the last ask before it. The stuffy air was asked for 115 times in that hour and stood in front of nearly everything: "26 of 44" was that, and no gesture of its.*
**Nobody told, and right behind an act:** it began within `HOME_S` of the end of one: the way back from it, one act seen twice. The others stand apart: those shouldn't exist.

**What it's for, set on 31 December, 15:11, before any run:** the mend goes to the largest row of "what had begun it" that holds a quarter of the thoughts' moves and more. Is there none, it isn't what begins them but that they move at all: then it goes to
the page. Are half of the untold ones and more the way back, fewer acts mend those too, and I look for nothing else in them."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "restless"))
import how_big  # noqa: E402
from with_me import ZONE, rows  # noqa: E402

HOME_S, FEW = 5.0, 20
SKILL = "a skill it had picked"
restless = how_big.restless


def begun_by(folder, since, until):
    """{thought: what it waited for}"""
    return {row["id"]: (row.get("facts") or {}).get("new") or "not said" for row in rows(folder)
            if row.get("what") == "asked" and row.get("by") == "stream" and (row.get("facts") or {}).get("cause") in ("clock", "change") and since <= row["at_ms"] < until}


def runs(found, known):
    """[(s, s it ended, the act's name, the thought)] of the moves that really began for something the thinking had asked for by itself. A run names its ask as `id`, or as its `cause`, maybe over some steps."""
    wished, causes, begun, ends = {}, {}, {}, {}
    for at, topic, body in found:
        if topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") in ("act", "body", "look", "skill") and not (body.get("asked_by") or action.get("answers")):
                name, word = str(body.get("id") or ""), str(action.get("what") or "").split(" ")[0]
                step = SKILL if "-fits" in name else re.sub(r"-\d+$", "", name.split("-again-")[0])
                wished.setdefault(name, (f"{action['kind']} {word if word in known else 'one of its own'}", step))
        elif topic == "act/progress" and body.get("kind") == "move":
            name = body["id"]
            if body.get("cause"):
                causes[name] = body["cause"]
            if body.get("status") == "started":
                begun.setdefault(name, at)
            elif body.get("status") in ("done", "stopped", "failed") and (body.get("began", True) or name in begun):
                ends[name] = at
                begun.setdefault(name, at - (body.get("took_ms") or 0))
        elif topic == "act/progress" and body.get("cause"):
            causes[body["id"]] = body["cause"]
    out = []
    for name, since in begun.items():
        ask = name
        for _ in range(5):
            if ask in wished or ask not in causes:
                break
            ask = causes[ask]
        if ask in wished:
            out.append((since / 1000, ends.get(name, since) / 1000, *wished[ask]))
    return sorted(out)


def laid(moves, ran, why, ended):
    """({(act, what began it): [cm]}, [(s behind the last act or None, cm)] of nobody's)"""
    by, untold = collections.defaultdict(list), []
    for at, who, _, size, _, _, took in moves:
        if size < how_big.SEEN_CM:
            continue
        if who == "thought":
            # Of those that went on during it the one that began last, as how_big.py has it.
            its = [one for one in ran if one[0] <= at + took and one[1] + how_big.AFTER_S >= at]
            act, step = max(its)[2:] if its else ("not known", None)
            by[act, SKILL if step == SKILL else why.get(step, "not known")].append(size)
        elif who == how_big.UNTOLD:
            before = [one for one in ended if one <= at]
            untold.append((at - max(before) if before else None, size))
    return by, untold


def show(by, untold):
    whole = sum(map(len, by.values()))
    middle = lambda sizes: f"{sorted(sizes)[len(sizes) // 2]:.0f} cm"  # noqa: E731
    said = "none"
    for title, of in (("what had begun the thought", 1), ("the act", 0)):
        some = collections.defaultdict(list)
        for key, sizes in by.items():
            some[key[of]] += sizes
        print(f"| {title} | moves | size, the middle |\n|---|---:|---:|")
        for name, sizes in sorted(some.items(), key=lambda one: -len(one[1])):
            print(f"| {name} | {len(sizes)} | {middle(sizes)} |")
        print(f"| **all** | {whole} | |\n")
        if of == 1 and some:
            name, sizes = max(some.items(), key=lambda one: len(one[1]))
            said = "too few" if whole < FEW else name if 4 * len(sizes) >= whole else "no one of them: the page"
    home = [size for behind, size in untold if behind is not None and behind <= HOME_S]
    print(f"nobody told: {len(untold)}, of these on the way back, within {HOME_S:.0f} s of an act's end: {len(home)}; the others: " + (" · ".join(f"{size:.0f} cm" for behind, size in untold if behind is None or behind > HOME_S) or "none"))
    back = "the way back" if 2 * len(home) >= len(untold) else "SOMETHING ELSE"
    print(f"\nthe mend goes to: **{said}**. Nobody's moves are mostly: **{back}**")
    return said, back


def test():
    ask = lambda at, name, kind, what, **more: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": kind, "what": what}, **more})  # noqa: E731
    run = lambda at, name, status, cause=None, **more: (at, "act/progress", {"id": name, "kind": "move", "status": status, **({"cause": cause} if cause else {}), **more})  # noqa: E731
    found = [ask(1_000, "r-1-0", "act", "stretch"), ask(1_500, "r-3-fits-0", "skill", "stuffy-air"), run(2_000, "b-1", "started", "r-1-0"), run(4_000, "b-1", "done", "r-1-0"),
             # The stuffy air is asked for in front of it and is held: it had begun nothing, so it moved nothing.
             run(1_700, "b-2", "stopped", "r-3-fits-0", began=False),
             ask(20_000, "r-2-1", "act", "a secret one"), run(20_100, "r-2-1", "started"), run(23_000, "r-2-1", "done"),
             ask(40_000, "r-3-fits-0-again-1", "skill", "stuffy-air"), run(41_000, "s-9", "started", "r-3-fits-0-again-1"), run(41_100, "b-3", "started", "s-9"), run(43_000, "b-3", "done", "s-9"), run(43_100, "s-9", "done"),
             ask(60_000, "r-4-0", "act", "stretch", asked_by="line-1"), run(60_100, "r-4-0", "started")]
    ran = runs(found, {"stretch"})
    assert [one[2:] for one in ran] == [("act stretch", "r-1"), ("act one of its own", "r-2"), ("skill one of its own", SKILL), ("skill one of its own", SKILL)], ran
    move = lambda at, who, size: (at, who, "", size, size, 1.0, 1.0)  # noqa: E731
    by, untold = laid([move(2.5, "thought", 12), move(3.0, "thought", 3), move(21, "thought", 9), move(41.5, "thought", 6), move(55, "thought", 8), move(8.0, how_big.UNTOLD, 7), move(30.0, how_big.UNTOLD, 20), move(50, "attention", 9)], ran, {"r-1": "a place"}, [4.0, 24.0])
    assert dict(by) == {("act stretch", "a place"): [12], ("act one of its own", "not known"): [9], ("skill one of its own", SKILL): [6], ("not known", "not known"): [8]} and untold == [(4.0, 7), (6.0, 20)], by
    assert show(by, untold) == ("too few", "the way back")
    many = {("act stretch", "a place"): [10] * 6, ("act dip", "looked"): [10] * 14}
    assert show(many, [(None, 9), (9.0, 9), (1.0, 9)]) == ("looked", "SOMETHING ELSE")
    assert show({("a", str(n)): [9] * 4 for n in range(6)}, [])[0] == "no one of them: the page"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    if len(given.files) < 2:
        sys.exit(__doc__)
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    since, until = ms(given.begin), ms(given.to)
    restless.TOPICS = tuple({*restless.TOPICS, how_big.JOINTS})
    paths = [path for name in given.files[1:] for path in (sorted(p for p in pathlib.Path(name).iterdir() if ".jsonl" in p.name) if pathlib.Path(name).is_dir() else [pathlib.Path(name)])]
    found = sorted((one for path in paths for one in restless.rows(path) if since <= one[0] < until), key=lambda one: one[0])
    why = begun_by(given.files[0], since - 60_000, until)
    moves, seconds, _ = how_big.measure(found)
    if not (why and seconds and any(topic == "act/request" for _, topic, _ in found)):
        sys.exit("NO COUNT: thoughts, joints or act/request are missing in that time")
    ended = sorted(one[1] / 1000 for one in restless.count(found)[0] if one[2] == "moves")
    print(f"joints for {seconds / 60:.0f} min, {len(why)} thoughts\n")
    known = restless.ours() | {path.parent.name for path in (restless.REPO / "skills").glob("*/skill.toml")}
    show(*laid(moves, runs(found, known), why, ended))


if __name__ == "__main__":
    main()
