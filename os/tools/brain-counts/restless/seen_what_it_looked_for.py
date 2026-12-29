#!/usr/bin/env python3
"""The thinking wishes for a look or a move, and the next thought begins as this one ends. Has that one seen where it looks now, or still the picture from before? From the bus; no model, nothing is written.

    python3 -B seen_what_it_looked_for.py --from HH:MM [--to HH:MM] [--day YYYY-MM-DD] FILE_OR_FOLDER...
    python3 -B seen_what_it_looked_for.py --test

FILES as `restless.py` takes them; read are `act/request`, `act/progress`, `thought/step`, `world/state`. Printed: counts and seconds. No word, no id.

`record.md` tells it of a look: "turn your head there, and the next moment shows what is there". Does it?

**A look** is what it writes behind `look:`, asked as a `body` action; **an act** is one of the library's, some of which look about as well (`scanning`). Of its own: one the thinking asked for with nobody's ask behind it, that began, and ended as done or stopped. Its wish is its end less `took_ms`. `seen_at_us` of a thought is when the
newest picture it was shown was taken. All of these are on the host's one steady clock; the recorder's own time only checks that.

**The first thought behind the wish** is one of four:
- *saw it:* its newest picture is from after the end
- *ended under it:* the end came while it was thinking, so its picture is from before. **The pause (#13165, 8189832483) must not begin behind such a one**
- *over before the end:* it was thought through while the arm was still under way
- *no newer picture:* it began after the end and was shown one from before it, or none

**What decides, set before the run:** the first thought saw it in at least half of its looks, or thinking on while it turns is a fault of its own. Fewer than ten looks: no verdict.
*Not in here:* where its head goes for its `attending` line. That is no act and has no end anybody tells."""
import argparse, bisect, collections, datetime, os, statistics, sys  # noqa: E401

import restless
from restless import KINDS, STATE, ZONE, in_them, rows, stretches

TALK = "a talk open"
PLACES = ("nobody", restless.WORDS, "in the room", "with it", TALK)
plain_where = restless.where


def where(text):
    """As `restless.py`, with an open talk by itself: while one is open somebody counts as waiting for it (`waits_for_it`), and what waits elsewhere may not wait there."""
    return TALK if STATE["open"].search(text) else plain_where(text)


restless.where = where
SAW, UNDER, OVER, OLD = "saw it", "ended under it", "over before the end", "no newer picture"


def moves(found):
    """[(recorder's ms, wish us, end us, whether it is a look)] of the thinking's own."""
    own, out = {}, {}
    for at, topic, body in found:
        if topic == "act/request" and body.get("from") == "thought" and not body.get("asked_by") and not (body.get("action") or {}).get("answers"):
            own[body["id"]] = (body.get("action") or {}).get("kind") == "body"
        elif topic == "act/progress" and KINDS.get(body.get("kind")) == "moves" and body["id"] in own and not body.get("asked_by") and body.get("status") in ("done", "stopped") and body.get("began", True):
            out.setdefault(body["id"], (at, body["at_us"] - body["took_ms"] * 1000, body["at_us"], own[body["id"]]))
    return sorted(out.values(), key=lambda one: one[1])


def runs(found):
    """The messages, cut where the lamp's steady clock began anew: after a restart it counts from nothing, and one offset for both would put the end of every thought days away."""
    out, last = [[]], {}      # by topic: two topics that go by two clocks are no restart
    for at, topic, body in found:
        if topic in ("act/progress", "thought/step"):
            offset = at - body["at_us"] / 1000
            if abs(offset - last.get(topic, offset)) > 5 * 60_000:
                out.append([])
                last = {}
            last[topic] = offset
        out[-1].append((at, topic, body))
    return out


def thoughts(found, offset):
    """[(began us, ended us, newest picture us or None, what began it)]: a step is told as it ends, so its end is the recorder's time put on the lamp's clock."""
    return sorted(((body["at_us"], int((at - offset) * 1000), body.get("seen_at_us"), body.get("cause")) for at, topic, body in found if topic == "thought/step"), key=lambda one: one[0])


def offset_of(found, topic):
    """The recorder's ms less the lamp's own. The least there is: that message was the least time on its way."""
    own = [at - body["at_us"] / 1000 for at, one, body in found if one == topic]
    return min(own) if own else None


def sort(wish, end, steps):
    """(which of the four the first thought behind the wish is, seconds from the wish to the end of the first that saw it, how many thoughts were over before that one, what began the first)."""
    first = bisect.bisect_right([one[0] for one in steps], wish)
    behind = steps[first:first + 60]
    if not behind:
        return None
    began, over, seen, cause = behind[0]
    which = SAW if seen is not None and seen >= end else OVER if over < end else UNDER if began <= end else OLD
    for n, (_, over, seen, _) in enumerate(behind):
        if seen is not None and seen >= end:
            return which, (over - wish) / 1e6, n, cause
    return which, None, None, cause


def judged(found, asks):
    """[(recorder's ms, whether it is a look, seconds from the wish to the end, what `sort` says)] of one run of the lamp; None where two clocks went into it."""
    of, steps_of = offset_of(found, "act/progress"), offset_of(found, "thought/step")
    if of is None or steps_of is None:
        return [], 0
    # A step carries its beginning and is told at its end, so it lies later by what the shortest thought takes. More than that: two clocks.
    if not -100 <= steps_of - of <= 20_000:
        return None, steps_of - of
    steps = thoughts(found, of)
    return [(at, is_look, (end - wish) / 1e6, sort(wish, end, steps)) for at, wish, end, is_look in moves([*asks, *found])], len(steps)


def show(found):
    # An ask names no time of the lamp's, so which run it is of its end says.
    asks = [row for row in found if row[1] == "act/request"]
    parts = [judged(run, asks) for run in runs(found)]
    if any(its is None for its, _ in parts):
        return print("The two topics don't go by one clock: no verdict.")
    its = [one for some, _ in parts for one in some]
    where_ = stretches(found, "world/state")
    print(f"{sum(n for _, n in parts)} thoughts, {len(its)} looks and acts of its own that ended, {sum(one[1] for one in its)} of them looks. The lamp's clock ran {len(parts)} times.\n")
    print(f"| | n | {SAW} | {UNDER} | {OVER} | {OLD} | wish to end, middle | to the end of the first thought that saw it, middle | thoughts before that one, middle |\n|---|" + "---:|" * 8)
    sums = {}
    for name, is_look in (("looks", True), ("acts", False)):
        for place in ("all", *PLACES):
            told = [(took, one) for at, look, took, one in its if one and look == is_look and (place == "all" or in_them(where_, [at])[0][place])]
            if not told:
                continue
            which = collections.Counter(one[0] for _, one in told)
            saw = [one for _, one in told if one[1] is not None]
            sums[name, place] = which
            middle = lambda values, digits=1: f"{statistics.median(values):.{digits}f}" if values else "-"
            print(f"| {name}, {place} | {len(told)} | **{which[SAW]}** | {which[UNDER]} | {which[OVER]} | {which[OLD]} | {middle([took for took, _ in told])} s | {middle([one[1] for one in saw])} s | {middle([one[2] for one in saw], 0)} |")
    # Whatever happens begins a thought at once, and is meant to under a turn as well: only one of the clock's could wait (Brain Loop, #13165).
    print("\n| the first thought, by what began it: saw it | the clock | something that happened | not told |\n|---|---:|---:|---:|")
    held, clocks = [], collections.Counter()
    for at, _, _, one in its:
        if one and one[3] == "clock":
            for place in in_them(where_, [at])[0] or {"not told": 1}:
                clocks[place, one[0] == SAW] += 1
    for name, is_look in (("looks", True), ("acts", False)):
        by = {cause: [one[0] == SAW for _, look, _, one in its if one and look == is_look and one[3] == cause] for cause in ("clock", "change", None)}
        print(f"| {name} | " + " | ".join(f"{sum(some)} of {len(some)}" for some in by.values()) + " |")
        clock = by["clock"]
        if len(clock) >= 10:
            held.append(f"- {name}, the clock's, 9 of 10 (the bar of the build that waits): " + ("held" if 10 * sum(clock) >= 9 * len(clock) else "missed"))
    print("\n- **The clock's, looks and acts together, by where people were at the end:** " + " · ".join(
        f"{place} {clocks[place, True]} of {clocks[place, True] + clocks[place, False]}" for place in (*PLACES, "not told") if clocks[place, True] + clocks[place, False]))
    print("\n".join(held))
    all_of = sums.get(("looks", "all"), collections.Counter())
    n = sum(all_of.values())
    if n < 10:
        return print(f"\n{n} looks: no verdict.")
    return print(f"\n- The first thought behind a look has seen where it looks in {all_of[SAW]} of {n}: " + ("held." if 2 * all_of[SAW] >= n else "**missed, thinking on while it turns is a fault of its own.**"))


def test():
    s = 1_000_000
    ask = lambda name, at, **more: (at * 1000 + 500_000, "act/request", {"id": name, "from": "thought", "action": {"kind": more.pop("kind", "body")}, **more})
    end = lambda name, at, took, **more: (int(at * 1000) + 500_000, "act/progress", {"id": name, "status": "done", "kind": "move", "what": "move.look_left", "at_us": int(at * s), "took_ms": took, **more})
    step = lambda began, over, seen: (int(over * 1000) + 500_000, "thought/step", {"cause": "change" if began in (20.1, 31.5) else "clock", "at_us": int(began * s), "seen_at_us": None if seen is None else int(seen * s)})
    found = sorted([ask("a", 10), end("a", 13, 3000), step(8, 10, 8), step(10.1, 12, 10), step(12.1, 14, 12), step(14.1, 16, 14),    # the first is over before it, the third saw it
                    ask("b", 20), end("b", 21, 1000), step(20.1, 22, 20), step(22.1, 24, 22),                                          # ended under it
                    ask("c", 30), end("c", 31, 1000), step(31.5, 33, 31.2),                                                            # saw it at once
                    ask("d", 40), end("d", 41, 1000), step(41.5, 43, 40.5), step(43.1, 44, None),                                      # an old picture, then none
                    ask("e", 50, asked_by="l-1"), end("e", 51, 1000), ask("f", 52), end("f", 53, 900, began=False), end("g", 54, 900)], key=lambda row: row[0])
    its = moves(found)
    assert [one[2] // s for one in its] == [13, 21, 31, 41] and all(one[3] for one in its), its
    assert not moves([ask("h", 1, kind="act"), end("h", 2, 900)])[0][3]
    offset = offset_of(found, "act/progress")
    assert offset == 500_000
    steps = thoughts(found, offset)
    got = [sort(wish, over, steps) for _, wish, over, _ in its]
    assert [one[0] for one in got] == [OVER, UNDER, SAW, OLD], got
    assert got[0][1:3] == (6.0, 2) and got[1][1:3] == (4.0, 1) and got[2][1:3] == (3.0, 0) and got[3][1] is None, got
    # The very moment of the end counts as seen, one before it doesn't.
    for (began, over, seen), which in (((1, 200, 100), SAW), ((1, 200, 99), UNDER), ((1, 99, 0), OVER), ((101, 200, 99), OLD)):
        assert sort(0, 100, [(began, over, seen, "clock")])[0] == which
    import contextlib, io
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        show([*found, *[(at, "world/state", "nobody") for at in range(509_000, 560_000, 1000)]])
        show([(at + (600_000 if topic == "thought/step" else 0), topic, body) for at, topic, body in found])
    # A restart between two halves of a day: the clock begins anew, and every number is as if nothing had been.
    later = [(at + 3_600_000, topic, {**body, "at_us": body["at_us"], **({"id": body["id"] + "x"} if "id" in body else {})} if isinstance(body, dict) and "at_us" in body else
             {**body, "id": body["id"] + "x"} if isinstance(body, dict) else body) for at, topic, body in found]
    again = io.StringIO()
    with contextlib.redirect_stdout(again):
        show([*found, *later])
    assert "| looks, all | 8 | **2** | 2 | 2 | 2 | 1.0 s | 4.0 s | 1 |" in again.getvalue() and "ran 2 times" in again.getvalue(), again.getvalue()
    assert "at the end:** nobody 0 of 2" in out.getvalue(), out.getvalue()
    assert (where('{"conversation_open": true, "people_in_view": 1}'), where('{"conversation_open": false, "people_in_view": 1}')) == (TALK, "in the room")
    assert "| looks | 0 of 2 | 1 of 2 | 0 of 0 |" in out.getvalue(), out.getvalue()
    assert "| looks, all | 4 | **1** | 1 | 1 | 1 |" in out.getvalue() and "| looks, nobody | 4 |" in out.getvalue() and "4 looks: no verdict." in out.getvalue() and "don't go by one clock" in out.getvalue(), out.getvalue()
    print("OK")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sorted((row for file in files for row in rows(file) if ms(given.begin) <= row[0] < ms(given.to)), key=lambda row: row[0])
    return show(found)


if __name__ == "__main__":
    main()
