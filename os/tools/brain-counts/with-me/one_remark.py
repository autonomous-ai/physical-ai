#!/usr/bin/env python3
"""One remark, twenty tries (the PM, 8243395965 on #13331): in an hour among people the lamp asked its voice 18 times to say that the air is dusty, and was held each time as others were talking. Was it kept for a gap, and what did it take for one?
From the bus alone; no model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B one_remark.py BUS... --day YYYY-MM-DD --from HH:MM --to HH:MM        BUS: act/request, robot/outcome, hearing/line
    python3 -B one_remark.py --test

`pai-thought` keeps what found no room and asks for it again once nobody has said a word for ten seconds (`OTHERS_REST_US`, `is_there_room`). `pai-mind` is then asked whether their talk still goes on. Held remarks of 30 and 31 December: with the last word
under 30 s ago somebody spoke again within a minute in 257 of 261 (Builder 4, 8239334221 on #13270). So the first may knock where the second nearly always says no, and rightly. This counts it:
- **by the silence:** how long nobody had said a word as it was asked, and what came of it: held as others were talking, got out, or something else.
- **by the remark:** what was asked for again (`-again-`) and what was thought of anew.
- **the gaps:** how many silences of 10, 20, 30, 60 and 120 s there were in that time. A remark that waits for one of 30 s has that many chances and no more.
**What it can't say:** whether one would have got out in a silence nobody tried.

**Bar, set on 31 December, before any run:** the wait is what's wrong if at least 9 of 10 tries in silences under 30 s were held, with 20 such tries and more."""
import argparse, collections, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "restless"))
import real_talk  # noqa: E402
from with_me import ZONE  # noqa: E402

real_talk.WANTED = ("act/request", "robot/outcome", "hearing/line")
AGAIN, HELD = "-again-", "others_are_talking"
STEPS = (10, 20, 30, 60, 120)


def read(rows, since, until):
    """([(ms, family, name, whether asked again, how it ended, ms of silence before or None)], [ms at which a line with words was told])"""
    asks, ends, lines = {}, {}, []
    for at, topic, body in rows:
        if topic == "hearing/line":
            if str(body.get("words") or "").strip():
                lines.append(at)
        elif topic == "act/request":
            action, name = body.get("action") or {}, body.get("id")
            kind = action.get("kind")
            if name and name not in asks and since <= at < until and body.get("from") in ("thought", "skills") and kind in ("skill", "talk", "say") and not (action.get("answers") or body.get("asked_by")):
                # What a remark of the thinking's says is nobody's business here.
                asks[name] = (at, kind if kind != "skill" else f"skill {action.get('what')}")
        elif topic == "robot/outcome":
            ends.setdefault(body.get("ask"), (body.get("outcome"), body.get("why")))
    lines.sort()
    out = []
    for name, (at, what) in sorted(asks.items(), key=lambda one: one[1][0]):
        before = [when for when in lines if when <= at]
        went, why = ends.get(name, (None, None))
        how = "held, others talk" if why == HELD else "got out" if went in ("did", "cut") else "no end told" if went is None else f"{went}, {why}"
        out.append((at, name.split(AGAIN)[0], what, AGAIN in name, how, at - before[-1] if before else None))
    return out, lines


def bucket(ms):
    if ms is None:
        return "nobody before"
    low = 0
    for step in STEPS:
        if ms < step * 1000:
            return f"{low} to {step} s"
        low = step
    return f"over {low} s"


def show(asks, lines, since, until):
    if not asks:
        return print("no remark of its own was asked for in that time")
    hows = collections.Counter(how for *_, how, _ in asks)
    print(f"{len(asks)} asks in {(until - since) / 60_000:.0f} min: " + " · ".join(f"{how} {n}" for how, n in hows.most_common()))
    names = ["nobody before"] + [bucket(ms * 1000 - 1) for ms in STEPS] + [bucket(10**12)]
    print("\n| nobody had said a word for | asked | held, others talk | got out | else |\n|---|---:|---:|---:|---:|")
    for name in names:
        some = [one for one in asks if bucket(one[5]) == name]
        if some:
            held, got = sum(one[4].startswith("held") for one in some), sum(one[4] == "got out" for one in some)
            print(f"| {name} | {len(some)} | {held} | {got} | {len(some) - held - got} |")
    print("\n| the remark | thought of | asked for again | held | got out |\n|---|---:|---:|---:|---:|")
    by = collections.defaultdict(list)
    for one in asks:
        by[one[2]].append(one)
    for what, some in sorted(by.items(), key=lambda one: -len(one[1])):
        print(f"| {what} | {sum(not one[3] for one in some)} | {sum(one[3] for one in some)} | {sum(one[4].startswith('held') for one in some)} | {sum(one[4] == 'got out' for one in some)} |")
    inside = [since, *(at for at in lines if since <= at < until), until]
    gaps = [b - a for a, b in zip(inside, inside[1:])]
    print("\nsilences in that time, by the lines the ear told: " + " · ".join(f"{step} s and more {sum(gap >= step * 1000 for gap in gaps)}" for step in STEPS))
    early = [one for one in asks if one[5] is not None and one[5] < 30_000]
    held = sum(one[4].startswith("held") for one in early)
    verdict = None if len(early) < 20 else 10 * held >= 9 * len(early)
    print(f"asked with the last word under 30 s ago: {len(early)}, held {held}: " + {None: "under twenty, no verdict", True: "HELD, the wait is what's wrong", False: "missed"}[verdict])
    return verdict


def test():
    def ask(at, name, what="stuffy-air", kind="skill", **more):
        return at, "act/request", {"id": name, "from": "thought", "action": {"kind": kind, "what": what}, **more}

    def end(at, name, went="dropped", why=HELD):
        return at, "robot/outcome", {"ask": name, "outcome": went, "why": why}
    word = lambda at: (at, "hearing/line", {"words": "x"})  # noqa: E731
    rows = [word(1_000), ask(12_000, "r-1-fits-0"), end(12_400, "r-1-fits-0"), word(20_000), (25_000, "hearing/line", {"words": " "}), ask(31_000, "r-1-fits-0-again-1"), end(31_500, "r-1-fits-0-again-1"),
            word(40_000), ask(110_000, "r-1-fits-0-again-2"), end(115_000, "r-1-fits-0-again-2", "did", None), ask(116_000, "r-4-0", "secret words", "talk"), ask(117_000, "r-5-0", "x", "talk", asked_by="l-1")]
    asks, lines = read(rows, 0, 200_000)
    # An empty line is no word, one somebody asked for no remark of its own, and what a remark says stands nowhere.
    assert [(one[1], one[2], one[3], one[4], one[5]) for one in asks] == [("r-1-fits-0", "skill stuffy-air", False, "held, others talk", 11_000), ("r-1-fits-0", "skill stuffy-air", True, "held, others talk", 11_000),
                                                                       ("r-1-fits-0", "skill stuffy-air", True, "got out", 70_000), ("r-4-0", "talk", False, "no end told", 76_000)], asks
    assert [bucket(ms) for ms in (None, 9_999, 10_000, 29_999, 120_000)] == ["nobody before", "0 to 10 s", "10 to 20 s", "20 to 30 s", "over 120 s"]
    assert show(asks, lines, 0, 200_000) is None
    many = [(n * 1000, f"r-{n}", "talk", False, "held, others talk" if n < 18 else "got out", 11_000) for n in range(20)]
    assert show(many, lines, 0, 200_000) is True
    assert show([*many, (0, "r", "talk", False, "got out", 12_000), (0, "r", "talk", False, "got out", 12_000)], lines, 0, 200_000) is False


def main():
    given = argparse.ArgumentParser()
    given.add_argument("bus", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    rows = [row for name in given.bus for row in real_talk.rows(name)]
    missing = set(real_talk.WANTED) - {topic for _, topic, _ in rows}
    if missing:
        sys.exit(f"NO COUNT: {', '.join(sorted(missing))} missing in these files")
    show(*read(rows, ms(given.begin), ms(given.to)), ms(given.begin), ms(given.to))


if __name__ == "__main__":
    main()
