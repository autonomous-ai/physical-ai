#!/usr/bin/env python3
"""Behind which thought does each "where a thing is" stand? By the picture's own time, not by the clock (the PM, 8211968942 on #13196).

    which_thought.py RECORD --day 2026-12-30 --from 12:30 --to 13:28 [--kept IDS] [--journal FILE]... BUS...      topics: mind/state
    which_thought.py --test

A thought that names a thing has it looked for in its own newest picture, and the place comes back in `mind/state` with the time of that very picture (`attends.seen_at_us`). The record has the times of each thought's pictures. The same number on both sides: that is the thought.
**Places and not searches:** a build with `echo/where-it-is-once` hands a known place on to each new picture by itself, and that looks the same here: twenty places may be one search (Arena, 8213767012). How many searches there were only the journal says.
**What it can't tie:** a search that found nothing, failed or was overtaken leaves no place. It says how many of the journal's that is.
--kept: the ids of the thoughts that would still be asked, one a line: how many of the tied searches hang on those.
--journal: pai-thought's, `-o short-unix`. Then it says beside it how often the rule by time, "the newest thought that had ended when the search began", names the same thought."""
import argparse, bisect, datetime, json, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve()
sys.path[:0] = [str(HERE.parent), str(HERE.parents[1] / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import the_way_or_the_service as way  # noqa: E402
from what_it_sees import with_me  # noqa: E402

SEARCH = "where a thing is"
BEFORE = 600_000


def thoughts(record):
    """{the time of its newest picture: its id}, [(when it ended, its id)] of the steps"""
    by_picture, twice, asked, ended = {}, set(), set(), []
    for row in with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("by") != "stream" or facts.get("round", 1) != 1 or not name:
            continue
        if row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and name not in asked:
            asked.add(name)
            pictures = facts.get("pictures")
            if isinstance(pictures, list) and pictures:
                newest = max(pictures)
                if by_picture.setdefault(newest, name) != name:
                    twice.add(newest)
        elif row.get("what") == "answered" and facts.get("ended") == "whole":
            ended.append((row["at_ms"], name))
    return by_picture, twice, sorted((at, name) for at, name in ended if name in asked)


def places(bus):
    """[(when, the time of its picture)] of each place told anew. `bus` begins some time before the window: what was told last before it isn't new in it (Arena)."""
    out, last = [], None
    for at, topic, body in bus:
        attends = (body.get("attends") or {}) if topic == ot.MIND else {}
        seen = attends.get("seen_at_us")
        if attends.get("at") and seen and seen != last:
            last = seen
            out.append((at, seen))
    return out


def pairs(searches, tied):
    """[(the search, the thought of the one place right behind it)], and how many can't be told apart: another search could have brought that place, or another place come of that search. By their times alone, so nothing of the rule that is tried goes into it (Arena)."""
    fits = lambda end, at: -100 <= at - end <= 1_500  # noqa: E731
    one_to_one, unclear = [], 0
    for end, begun in searches:
        near = [(at, name) for at, name in tied if fits(end, at)]
        if not near:
            continue
        if len(near) == 1 and sum(fits(other, near[0][0]) for other, _ in searches) == 1:
            one_to_one.append((begun, near[0][1]))
        else:
            unclear += 1
    return one_to_one, unclear


def tell(record, bus, since, until, kept=None, searches=()):
    by_picture, twice, ended = thoughts(record)
    found = [one for one in places(bus) if since <= one[0] < until]
    tied = [(at, by_picture[seen]) for at, seen in found if seen in by_picture and seen not in twice]
    hours = (until - since) / 3_600_000
    print(f"{len(found)} places told anew (not searches: those are the journal's), {len(tied)} tied to their thought by its picture, {sum(seen in twice for _, seen in found)} to two thoughts with one picture · {len(tied) / hours:.0f} an hour")
    out = {"found": len(found), "tied": len(tied)}
    if len(found) < 20 or 10 * len(tied) < 9 * len(found):
        print("- **fewer than twenty, or fewer than nine in ten tied: don't go by it**")
        out["good"] = False
    else:
        out["good"] = True
    if kept is not None:
        out["kept"] = sum(name in kept for _, name in tied)
        print(f"- of the tied places, **{out['kept']} hang on a thought that is still asked**, {len(tied) - out['kept']} fall away with theirs")
    if searches:
        searches = sorted(set(searches))      # one journal given twice is one
        times = [at for at, _ in ended]
        clear, unclear = pairs(searches, tied)
        clear = [(begun, name) for begun, name in clear if bisect.bisect_right(times, begun)]
        same, of = sum(ended[bisect.bisect_right(times, begun) - 1][1] == name for begun, name in clear), len(clear)
        print(f"- the journal has {len(searches)} searches in that time; {of} have a place right behind them that can be no other's, {unclear} can't be told apart. Of the {of} the rule by time names the same thought in {same}" + ("" if of >= 20 else ": **fewer than twenty, too few to say**"))
        out["unclear"] = unclear
        out["same"] = (same, of)
    return out


def test():
    base = 1_798_000_000_000
    bus, rows, searches = [], [], []
    for n in range(40):
        at, picture = base + 5_000 * n, 7_000_000 + 5_000_000 * n
        rows += [{"by": "stream", "id": f"s{n}", "at_ms": at, "what": "asked", "facts": {"round": 1, "cause": "clock", "pictures": [picture - 300_000, picture]}}, {"by": "stream", "id": f"s{n}", "at_ms": at + 2_000, "what": "answered", "facts": {"round": 1, "ended": "whole"}}]
        searches.append((at + 3_000, at + 2_010))
        if n % 4:
            bus += [(at + 3_050, ot.MIND, {"attends": {"at": {"x": 0.5, "y": 0.5}, "seen_at_us": picture}})] * 2
        # Said again without a place, or for a person: no place told.
        bus.append((at + 3_100, ot.MIND, {"attends": {"seen_at_us": picture + 1}}))
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        said = tell(folder, bus, base, base + 200_000, {f"s{n}" for n in range(20)}, searches)
        assert said == {"found": 30, "tied": 30, "good": True, "kept": 15, "same": (30, 30), "unclear": 0}, said
        # A search that began behind the next thought's end: the rule by time names the wrong one, but for the last.
        late = [(end, begun + 5_000) for end, begun in searches]
        assert tell(folder, bus, base, base + 200_000, None, late)["same"] == (1, 30)
        # Arena's four: two searches of which only the second finds; a journal given twice; nineteen new ones and one from before.
        two = [one for end, begun in searches for one in ((end - 1_200, begun - 1_200), (end, begun))]
        said = tell(folder, bus, base, base + 200_000, None, two)
        assert said["same"] == (0, 0) and said["unclear"] == 60, said
        assert tell(folder, bus, base, base + 200_000, None, searches * 2)["same"] == (30, 30)
        old = [(base - 4_000, ot.MIND, {"attends": {"at": {"x": 0.5}, "seen_at_us": 12_000_000}}), (base + 10, ot.MIND, {"attends": {"at": {"x": 0.5}, "seen_at_us": 12_000_000}})]
        few = old + [one for one in bus if base + 8_000 < one[0] < base + 134_000]
        said = tell(folder, few, base, base + 200_000)
        assert said["found"] == 19 and not said["good"], said
        off = [(at, topic, {"attends": {"at": {}, "seen_at_us": 5}} if body["attends"].get("at") else body) for at, topic, body in bus]
        assert tell(folder, off, base, base + 200_000)["good"] is False
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("record")
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("--kept")
    ask.add_argument("--journal", action="append", default=[])
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(f"{args.day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    bus = sorted((one for name in args.files for one in ot.messages(name) if since - BEFORE <= one[0] <= until), key=lambda one: one[0])
    ot.need(bus, ot.MIND)
    ot.need_thoughts(with_me.rows(args.record), since, until)
    kept = set(pathlib.Path(args.kept).read_text().split()) if args.kept else None
    searches = [(one["at"], way.begun(one)) for one in way.rows(args.journal) if one["what"] == SEARCH and one["first"] is not None and since <= one["at"] < until]
    tell(args.record, bus, since, until, kept, searches)


if __name__ == "__main__":
    main()
