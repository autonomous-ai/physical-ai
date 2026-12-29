#!/usr/bin/env python3
"""E7 "Nobody asks, and it does something by itself" and E23 "It starts a skill by itself", from a real lamp: the hour alone, and a day among people. No model is asked, nothing is written.

    python3 -B by_itself.py [--from "YYYY-MM-DD HH:MM"] [--to "YYYY-MM-DD HH:MM"] [--lines] BUS...        BUS: bus.jsonl(.gz) or rec.jsonl, or folders with one in them
    python3 -B by_itself.py --test

Topics: act/request, act/progress, thought/step, world/state. **Its own deed** is an act its thinking asked for (`act/request` from `thought`) that really began (`act/progress` started, or done). A feeling, a note, a look-up is none: nobody
in the room meets it. What answers somebody is none either. A skill it picked by itself is known by its ask (`-fits-`).
It prints how many an hour of each kind, how long the longest time without one was, and how often the very same came again within ten minutes.
**`--lines` prints what the thinking saw and thought at each deed, word for word: for an hour with nobody there alone, never for a day among people.** **It needs `--from` and `--to`, and prints no line of a deed
within two minutes of which the world saw or heard anybody, or said nothing at all.** Those lines go to two readers, each by themselves: does what it did fit what it saw
and thought, as a living thing in an empty room might do it? "fits", "odd", or "can't be told", which counts as odd.

**Bars, set before any run (29 Dec, 10:5x), for the hour alone:** 6 to 12 deeds an hour one sees or hears · none of what it *says* the same again within ten minutes · **9 of 10 "fits", with each of the two readers** · no hour
without any. Fewer than ten deeds: shown, "too few", and the next hour counts with it. For E23: how many it began, and whether each fits, by the same readers; no bar on how many, as an empty room has little a skill is for.
Among people only the numbers, and the bar of row 3."""
import argparse
import base64
import bisect
import collections
import contextlib
import datetime
import gzip
import io
import json
import os
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("act/request", "act/progress", "thought/step", "world/state")
NEAR_MS, SILENT_MS = 120_000, 5_000
UNSEEN = {"feel", "note", "web_search", "task", "remember"}
LATELY_MS, HOLE_MS = 600_000, 60_000


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace") as file:
        for text in file:
            if not any(topic in text[:700] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                topic, at, body = (one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if "header" in one else (one["t"], one["at"], one["b"])
            except (ValueError, KeyError, TypeError):
                continue
            if topic in WANTED and isinstance(body, dict):
                yield at, topic, body


def deeds(told, begin=0, end=None):
    """Its deeds from `begin` on, how many it asked for, and the hours: with both ends given the time between them, less each hole of a minute and more in which nothing at all was recorded. A thought of just before `begin` is read as well, as the first deed may come of it."""
    asked, began, steps, long, before = {}, {}, {}, 0, None
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "world/state" or at < begin and topic != "thought/step":
            continue
        # A minute without a thought or an act is a lamp without power (29 Dec, 10:04 to 10:11), and no time in which it did nothing.
        if at >= begin:
            long += at - before if before is not None and at - before < HOLE_MS else 0
            before = at
        if topic == "thought/step":
            steps[body.get("id")] = (at, body.get("answers") or {})
        elif topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") not in UNSEEN and not action.get("answers"):
                asked.setdefault(body.get("id"), (action.get("kind") or "?", action.get("what") or "?", body.get("cause")))
        elif body.get("status") in ("started", "done") and body.get("id") not in began:
            began[body["id"]] = at
    out = []
    for name, (kind, what, cause) in asked.items():
        if name in began:
            thought_at, step = steps.get(cause) or (None, {})
            out.append({"at": began[name], "thought_at": thought_at, "kind": "a skill" if "-fits-" in name else "says" if kind == "talk" else "its light" if (kind, what) == ("call", "light") else kind, "what": what, "seeing": step.get("seeing", ""), "thought": step.get("thought", "")})
    out.sort(key=lambda one: one["at"])
    if begin and end:
        edges = [begin, *sorted(at for at, _, _ in told if begin <= at < end), end]
        long = end - begin - sum(b - a for a, b in zip(edges, edges[1:]) if b - a >= HOLE_MS)
    return out, len(asked), long / 3_600_000


def alone(told):
    """Whether nobody was there around a time: the world said so all through the two minutes before and behind it, with no silence of its own longer than some seconds, and not once otherwise (Reviewer 5, 29 Dec, 19:12: one word 100 s before had been enough)."""
    said = []
    for at, topic, body in told:
        if topic == "world/state":
            spoke = (body.get("heard") or {}).get("spoke_ms_ago")
            somebody = (body.get("people_in_view") or 0) > 0 or (body.get("here") or {}).get("someone") is not False or body.get("someone_talking") is True or isinstance(spoke, (int, float)) and spoke < NEAR_MS
            said.append((at, somebody))
    said.sort()
    clocks = [at for at, _ in said]

    def is_alone(at):
        near = said[bisect.bisect_left(clocks, at - NEAR_MS):bisect.bisect_right(clocks, at + NEAR_MS)]
        edges = [at - NEAR_MS, *(when for when, _ in near), at + NEAR_MS]
        return max(b - a for a, b in zip(edges, edges[1:])) <= SILENT_MS and not any(somebody for _, somebody in near)
    return is_alone


def looked(told):
    """Whether the eyes really looked within two minutes of a time: "nobody in view" is written also when they haven't for a while, and `signals.faces` only after a look."""
    clocks = sorted(at for at, topic, body in told if topic == "world/state" and (body.get("signals") or {}).get("faces") is not None)
    return lambda at: bisect.bisect_right(clocks, at + NEAR_MS) > bisect.bisect_left(clocks, at - NEAR_MS)


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")


def tell(told, lines, begin=0, end=None):
    done, asked, hours = deeds(told, begin, end)
    if not hours:
        print("nothing recorded in that time: no number is told by this")
        return done, collections.Counter()
    kinds = collections.Counter(one["kind"] for one in done)
    again = collections.Counter()
    for n, one in enumerate(done):
        again[one["kind"]] += any(one["at"] - past["at"] < LATELY_MS and (past["kind"], past["what"]) == (one["kind"], one["what"]) for past in done[:n])
    print(f"{hours:.2f} h: {len(done)} deeds of its own that began, of {asked} it asked for, {len(done) / hours if hours else 0:.1f} an hour")
    print("| kind | deeds | an hour | the very same within ten minutes |\n|---|---:|---:|---:|")
    for kind, n in kinds.most_common():
        print(f"| {kind} | {n} | {n / hours:.1f} | {again[kind]} |")
    times = [*([begin] if begin and end else []), *(one["at"] for one in done), *([end] if begin and end else [])]
    gaps = [b - a for a, b in zip(times, times[1:])]
    print(f"longest without one: {max(gaps, default=0) / 60_000:.0f} min · it began a skill by itself: {kinds['a skill']}")
    each = len(done) / hours if hours else 0
    print("too few for a line" if len(done) < 10 else f"how many: {'held' if 6 <= each <= 12 else 'MISSED'} · said twice: {'held' if not again['says'] else 'MISSED'} · whether they fit: the two readers")
    if lines:
        print("\nfor the two readers: fits, odd, or can't be told")
        is_alone, has_looked = alone(told), looked(told)
        unseen = sum(not has_looked(one["at"]) for one in done)
        print(f"*Of {unseen} of the {len(done)} the eyes had not looked within two minutes: there \"nobody in view\" is no proof, and a picture before and behind the hour has to say that the room was empty.*")
        for n, one in enumerate(done, 1):
            # What is printed is the thought, and that may be older than the deed: a wish that was kept brings along what it thought beside somebody (Arena, 29 Dec, 19:22).
            if not is_alone(one["at"]) or one["thought_at"] is not None and not is_alone(one["thought_at"]):
                print(f"{n}. {clock(one['at'])} · {one['kind']}: somebody was there or it isn't known, so no line")
                continue
            print(f"{n}. {clock(one['at'])} · {one['kind']}: {one['what']}\n     it saw: {one['seeing']}\n     it thought: {one['thought']}")
    return done, again


def test():
    ask = lambda name, kind, what, **more: {"id": name, "from": "thought", "cause": name.rsplit("-", 1)[0], "action": {"kind": kind, "what": what, **more}}
    start = lambda name: {"id": name, "status": "started"}
    told = [(0, "thought/step", {"id": "s-1", "answers": {"seeing": "a red cup", "thought": "is it full"}}), (100, "act/request", ask("s-1-0", "body", "look_left")), (200, "act/progress", start("s-1-0")),
            (300, "act/request", ask("s-1-1", "feel", "calm")), (400, "act/progress", start("s-1-1")), (500, "act/request", ask("s-2-0", "talk", "say hello")), (600, "act/request", {**ask("s-3-0", "body", "nod"), "from": "talk"}),
            (700, "act/progress", start("s-3-0")), (60_000, "act/request", ask("s-4-0", "body", "look_left")), (60_100, "act/progress", {"id": "s-4-0", "status": "done"}), (90_000, "act/request", ask("s-5-fits-0", "run", "stretch-hint")),
            (90_100, "act/progress", start("s-5-fits-0")), (95_000, "act/request", ask("s-6-0", "talk", "the time", answers="l-1")), (95_100, "act/progress", start("s-6-0")), (3_600_000, "act/progress", {"id": "x", "status": "failed"})]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            file.write("\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in told))
        done, again = tell(list(rows(folder)), True)
    assert abs(deeds(told)[2] * 3_600_000 - 95_100) < 1, deeds(told)[2]
    assert [(one["kind"], one["what"]) for one in done] == [("body", "look_left"), ("body", "look_left"), ("a skill", "stretch-hint")] and again["body"] == 1 and done[0]["seeing"] == "a red cup", done
    world = lambda at, **more: (at, "world/state", {"people_in_view": 0, "here": {"someone": False}, "someone_talking": False, "heard": {}, **more})
    quiet = [world(at) for at in range(0, 1_000_000, 500)]
    assert alone(quiet)(500_000) and not alone([])(500_000) and not alone([world(100_000)])(500_000)
    for more in ({"people_in_view": 1}, {"here": {"someone": True}}, {"here": {}}, {"someone_talking": True}, {"heard": {"spoke_ms_ago": 5_000}}):
        is_alone = alone(quiet + [world(400_001, **more)])
        assert not is_alone(500_000) and not is_alone(300_000) and is_alone(600_000), more
    # The world falls silent: one word 100 s before, nothing from 70 s before on, a hole behind it, and none at the end of the record.
    for words in ([world(400_000)], [one for one in quiet if one[0] < 430_000], [one for one in quiet if not 520_000 < one[0] < 530_000], [one for one in quiet if one[0] < 600_000]):
        assert not alone(words)(500_000), len(words)
    assert alone([one for one in quiet if not 520_000 < one[0] < 524_000])(500_000)
    look = looked([world(100_000, signals={"faces": []}), *quiet])
    assert look(150_000) and not look(400_000)
    # The thought of the hour's first deed came just before it.
    early = [(900_000, "thought/step", {"id": "s-9", "answers": {"seeing": "a green vase", "thought": "x"}}), (1_000_100, "act/request", ask("s-9-0", "body", "nod")), (1_000_200, "act/progress", start("s-9-0"))]
    done, _, hours = deeds(early, 1_000_000)
    assert done[0]["seeing"] == "a green vase" and abs(hours * 3_600_000 - 100) < 1, (done, hours)
    # A wish kept from beside somebody: 100 s before the hour they were there as it thought, and 25 s into it nobody was near the deed (Arena).
    begin, hour = 10_000_000, 3_600_000
    there = [world(at, people_in_view=int(at == begin - 100_000)) for at in range(begin - 240_000, begin + hour + 120_000, 1_000)]
    kept = [(begin - 100_000, "thought/step", {"id": "s-7", "answers": {"seeing": "SECRET", "thought": "SECRET"}}), (begin + 25_000, "act/request", ask("s-7-0", "body", "nod")), (begin + 25_100, "act/progress", start("s-7-0")),
            (begin + 900_000, "thought/step", {"id": "s-8", "answers": {"seeing": "a clock", "thought": "tick"}}), (begin + 900_100, "act/request", ask("s-8-0", "body", "nod")), (begin + 900_200, "act/progress", start("s-8-0"))]
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        done, _ = tell(there + kept, True, begin, begin + hour)
    assert len(done) == 2 and "SECRET" not in out.getvalue() and "a clock" in out.getvalue() and "longest without one: 45 min" in out.getvalue(), out.getvalue()
    # Twelve in a whole hour are twelve an hour; ten minutes without any record aren't of the hour; an empty record tells nothing.
    twelve = [row for n in range(12) for row in ((begin + 5_000 + 300_000 * n, "act/request", ask(f"t-{n}-0", "body", "nod")), (begin + 5_100 + 300_000 * n, "act/progress", start(f"t-{n}-0")))]
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(there + twelve, False, begin, begin + hour)
        assert not tell([], False, begin, begin + hour)[0]
    assert "12.0 an hour" in out.getvalue() and "how many: held" in out.getvalue() and "nothing recorded" in out.getvalue(), out.getvalue()
    assert abs(deeds([row for row in there if not begin + 600_000 < row[0] < begin + 1_200_000], begin, begin + hour)[2] - 50 / 60) < 1e-6
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(told + [world(at) for at in range(0, 80_000, 500)] + [world(at, people_in_view=1) for at in range(80_000, 100_000, 500)], True)
    # The first deed is within two minutes of somebody who came at 80 s.
    assert out.getvalue().count("no line") == 3 and "a red cup" not in out.getvalue()
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--lines", action="store_true")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given.add_argument("bus", nargs="*")
    given = given.parse_args()
    if given.lines and not given.test and not (given.begin and given.to):
        sys.exit("--lines needs --from and --to: the hour alone, and nothing beside it")
    ms = lambda text: datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000
    begin, end = ms(given.begin) if given.begin else 0, ms(given.to) if given.to else float("inf")
    # The world is read a little beyond both ends, so that the first and the last deed are held against it too.
    near = lambda at, topic: begin - 2 * NEAR_MS <= at < end + NEAR_MS if topic == "world/state" else begin - NEAR_MS * (topic == "thought/step") <= at < end
    test() if given.test else tell([row for name in given.bus for row in rows(name) if near(row[0], row[1])], given.lines, begin, end if given.to else None)
