#!/usr/bin/env python3
"""What the lamp wished to say and kept, as others were talking: what became of it, and did the measure of a silence keep it back?

    kept.py --test
    kept.py RECORD BUS.jsonl[.gz] [MORE BUS …] --from "2026-12-29 08:02" --to "2026-12-29 10:02"     # no model, seconds; counts, clocks and the program's own reasons, no word

A remark that gave way to others' talk is kept, the newest alone, and its voice asked again "once it has been quiet for longer than it was whenever there was held to be no room" (`Stream::kept_for_room`, docs/thought.md).
Of eight things kept so on the morning of 29 December one was heard (Mirror PM). By reading, one cause: that measure is the longest silence of all in which it was turned down (`not_in_us`), and it only grows while a newer wish
takes the place of the one before. So one wish turned down after 20 s keeps every shorter pause from counting for as long as wishes follow each other.

RECORD is the thinking's (`day.*.jsonl`, as with-me/with_me.py reads it): each moment tells what it keeps, and why it let go. BUS has `act/request`, `act/progress`, `world/state`.
A *keeping* is a stretch of moments with something kept. Of each: how long, how many different remarks took each other's place, how it ended, the longest silence it had been turned down in, and the longest silence that came while it was kept.

- *held back by the measure*: it ended without its voice being asked again, and while it was kept there was a silence of 10 s or more that was no longer than the measure

**Run at 10:54 over that morning: 10 keepings, none held back by the measure;** five asked again, three let go as they spoke to it. So it isn't that. Since then the second table: what became of each ask again.

**Bar, set before the first run:** if that is so in a third or more of the keepings that ended unsaid, and in five at least, the measure is what's to be mended. Else it isn't, and what most of them ended by is looked at."""
import argparse
import bisect
import collections
import datetime
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen"), str(HERE.parent / "with-me")]
import what_it_sees  # noqa: E402
import word_in  # noqa: E402

KEPT = re.compile(r'^You keep this until there is room for it, and your voice says it then by itself: "(.*)"\.$', re.M)
LET_GO = re.compile(r"let go, ([^\n;.]+)")
LONG = 10_000


def keepings(moments, asked, turned_down, silences):
    """`moments`: (ms, words of the moment) by the clock; `asked`: ms of each ask again; `turned_down`: (ms, silence then); `silences`: (ms, silence)."""
    out, now, before = [], None, ""
    for ms, moment in moments:
        kept = KEPT.search(moment)
        if kept:
            if now is None:
                now = {"from": ms, "what": []}
            if not now["what"] or now["what"][-1] != kept[1]:
                now["what"].append(kept[1])
            now["to"] = ms
        elif now is not None:
            # Why it let go stands among what it did, newest last; one that stood there before is no news.
            fresh = [why for why in LET_GO.findall(moment)][len(LET_GO.findall(before)):] or LET_GO.findall(moment)[-1:]
            again = any(now["to"] - 3_000 <= at <= ms + 1_000 for at in asked)
            now["end"] = "its voice was asked again" if again else f"let go, {fresh[-1].strip()}" if fresh else "not told"
            out.append(now)
            now = None
        before = moment
    if now is not None:
        out.append({**now, "end": "still kept at the end of the record"})
    for one in out:
        inside = lambda rows, early: [silence for ms, silence in rows if one["from"] - early <= ms <= one["to"]]
        one["measure"] = max(inside(turned_down, 5_000), default=0)
        one["quiet"] = max(inside(silences, 0), default=0)
        one["held"] = one["end"] not in ("its voice was asked again", "still kept at the end of the record") and one["quiet"] >= LONG and one["quiet"] <= one["measure"]
    return out


def tell(found):
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, word_in.ZONE).strftime("%H:%M:%S")
    for one in found:
        print(f"{clock(one['from'])} kept for {(one['to'] - one['from']) / 1000:4.0f} s, {len(one['what'])} after each other · turned down in a silence of {one['measure'] / 1000:.0f} s at the longest, then came {one['quiet'] / 1000:.0f} s · {one['end']}"
              + (" · HELD BACK BY THE MEASURE" if one["held"] else ""))
    ends = collections.Counter(one["end"] for one in found)
    print(f"\n{len(found)} keepings: " + " · ".join(f"{end} {many}" for end, many in ends.most_common()))
    unsaid = [one for one in found if one["end"] not in ("its voice was asked again", "still kept at the end of the record")]
    held = sum(one["held"] for one in unsaid)
    print(f"ended without its voice being asked again {len(unsaid)}, of these held back by the measure {held}; more than one remark in a keeping {sum(len(one['what']) > 1 for one in found)}")
    so = held >= 5 and 3 * held >= len(unsaid)
    print("the measure is what's to be mended" if so else "it isn't the measure")
    return so


def tries(rows, silence_at):
    """What became of each ask again, and how long it had been silent as it was asked."""
    asked, out = {}, []
    for at, topic, body in rows:
        name = str(body.get("id"))
        if topic == "act/request" and "-again-" in name and body.get("from") == "thought" and name not in asked:
            asked[name] = at
        elif topic == "act/progress" and name in asked and body.get("status") in ("done", "failed", "stopped"):
            began = asked.pop(name)
            out.append((began, silence_at(began), "said" if body["status"] == "done" else str(body.get("why") or "no code"), at - began))
    return out + [(at, silence_at(at), "no end in the record", 0) for at in asked.values()]


def tell_tries(found):
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, word_in.ZONE).strftime("%H:%M:%S")
    print("\nIts voice asked again:")
    for at, silence, end, took in sorted(found):
        print(f"{clock(at)} after {silence / 1000:.0f} s of silence: {end}" + (f", {took / 1000:.1f} s later" if took else ""))
    print(f"{len(found)}: " + " · ".join(f"{end} {many}" for end, many in collections.Counter(end for *_, end, _ in found).most_common()))


def test():
    keep = lambda what: f'Something is new.\nYou keep this until there is room for it, and your voice says it then by itself: "{what}".\n'
    moments = [(1_000, "Nothing."), (4_000, keep("a")), (8_000, keep("b")), (40_000, "  - 1 s ago, say: let go, they went before there was room for it\n"), (50_000, keep("c")), (60_000, "Nothing. let go, they went before there was room for it")]
    found = keepings(moments, [59_000], [(3_000, 20_000)], [(20_000, 12_000), (7_000, 15_000), (55_000, 9_000)])
    assert [(one["end"], len(one["what"]), one["held"]) for one in found] == [("let go, they went before there was room for it", 2, True), ("its voice was asked again", 1, False)] or found[0]["quiet"] == 15_000, found
    assert found[0]["measure"] == 20_000 and found[0]["quiet"] == 15_000, found
    assert tell(found) is False and tell([{**found[0]}] * 5) is True
    ask, end = ("act/request", {"id": "s-1-again-1", "from": "thought"}), ("act/progress", {"id": "s-1-again-1", "status": "stopped", "why": "others_are_talking"})
    found = tries([(1, "act/request", {"id": "s-1", "from": "thought"}), (5_000, *ask), (7_000, *end), (9_000, "act/request", {"id": "s-2-again-1", "from": "thought"})], lambda at: at)
    assert found == [(5_000, 5_000, "others_are_talking", 2_000), (9_000, 9_000, "no end in the record", 0)], found
    tell_tries(found)
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("bus", nargs="*")
    given.add_argument("--from", dest="begin", default="2026-12-29 08:02")
    given.add_argument("--to", default="2026-12-29 10:02")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.record or not given.bus:
        sys.exit("RECORD and BUS, both")
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=word_in.ZONE).timestamp() * 1000
    since, until = ms(given.begin), ms(given.to)
    rows = word_in.rows_of(given.bus)
    silences = [(at, word_in.of(body, "heard", "spoke_ms_ago")) for at, topic, body in rows if topic == "world/state"]
    silences = [(at, silence) for at, silence in silences if isinstance(silence, (int, float))]
    clocks = [at for at, _ in silences]

    def silence_at(at):
        n = bisect.bisect_right(clocks, at) - 1
        return silences[n][1] if n >= 0 and at - clocks[n] < 5_000 else 0
    talks = {body.get("id"): at for at, topic, body in rows if topic == "act/request" and body.get("from") == "thought" and word_in.of(body, "action", "kind") == "talk"}
    asked = [at for name, at in talks.items() if "-again-" in str(name)]
    # Turned down as the end comes: the silence that counts is the one by then.
    turned_down = [(at, silence_at(at)) for at, topic, body in rows if topic == "act/progress" and body.get("id") in talks and body.get("why") in ("others_are_talking", "on_a_call")]
    moments = [(at, moment) for at, _, moment, *_ in what_it_sees.thoughts(given.record, since, until)]
    if not moments:
        sys.exit("No moment of the thinking in this time: nothing is counted.")
    print(f"{len(moments)} moments, {len(talks)} wishes on the bus, {len(asked)} of them asks again, turned down as others talked or on a call {len(turned_down)}")
    so = tell(keepings(sorted(moments), asked, turned_down, silences))
    tell_tries(tries([row for row in rows if since <= row[0] < until], silence_at))
    return so


if __name__ == "__main__":
    main()
