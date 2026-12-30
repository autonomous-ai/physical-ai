#!/usr/bin/env python3
"""Settled as called by its name, and no "Lamp" in the words: how often was it a call? (Builder 4 and Light on #13196, 8212926888: may a lamp that was asked down get up for that?)

    called_by_the_sound.py --day 2026-12-30 --from 08:02 --to 14:42 [--played FOLDER]... BUS...      topics: call/verdict world/state
    called_by_the_sound.py --test

It prints times, counts and the sound's own number: no word, no name, no line's id.
A line counts once, by all its settled verdicts: *in the words* if any of them confirmed the name there, *by the sound alone* if none did and `why` is `name`, *by its meaning* for `for_me`. Whether somebody was in view goes by the newest `world/state` before the first of them.
--played: a list's folder, with `cases.jsonl`. Did a case of it with "lamp" in its words begin between the line's beginning, less 1.5 s, and its verdict, a call was played in it: that is known. **All others somebody has to say who was there:** they stand below with their times, for a person who may hear the record.
**Bar, set before the run:** by the sound alone with nobody in view, at least 9 of 10 were calls, of ten at least that are known. `--called "8:54:38,9:18:19"` and `--not "9:22:52"` give what a person has said of the others, to the second."""
import argparse, bisect, collections, datetime, gzip, json, pathlib, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

VERDICT, WORLD = "call/verdict", "world/state"
EARLY = 1_500
WAYS = ("in the words", "by the sound alone", "by its meaning")


def plays(folders):
    """[(when it began, whether "lamp" is in it)]"""
    out = set()
    for folder in folders:
        path = pathlib.Path(folder) / "cases.jsonl"
        with (open(path, encoding="utf-8") if path.exists() else gzip.open(f"{path}.gz", "rt", encoding="utf-8")) as rows:
            for case in map(json.loads, filter(str.strip, rows)):
                for one in case.get("said") or []:
                    if one.get("words") and one.get("from") is not None and "writing" not in str(one.get("voice")):
                        out.add((one["from"], "lamp" in one["words"].lower()))
    return sorted(out)


def lines(rows, played):
    """[{at, way, view, score, played}] one for each line settled as called and spoken"""
    worlds = [(at, (body.get("people_in_view") or 0) > 0) for at, topic, body in rows if topic == WORLD]
    when, said = [at for at, _ in worlds], collections.OrderedDict()
    for at, topic, body in rows:
        called = (body or {}).get("called") or {}
        if topic != VERDICT or not body.get("settled") or not called.get("open") or called.get("why") not in ("name", "for_me") or not body.get("line"):
            continue
        one = said.setdefault(body["line"], {"at": at, "from": at - (body.get("waited_ms") or 0), "words": False, "name": False, "score": 0})
        one["words"] |= bool(body.get("name_confirmed"))
        one["name"] |= called["why"] == "name"
        one["score"] = max(one["score"], body.get("score") or 0)
    out = []
    for one in said.values():
        n = bisect.bisect_right(when, one["at"]) - 1
        near = [lamp for at, lamp in played if one["from"] - EARLY <= at <= one["at"]]
        out.append({"at": one["at"], "way": WAYS[0] if one["words"] else WAYS[1] if one["name"] else WAYS[2], "view": None if n < 0 else worlds[n][1], "score": one["score"], "played": True in near if near else None})
    return out


def clock(ms):
    return datetime.datetime.fromtimestamp(ms / 1000, ot.ZONE).strftime("%H:%M:%S")


def tell(found, yes=(), no=()):
    for one in found:
        # What a person said goes before what was played: they may have heard both.
        one["call"] = True if clock(one["at"]) in yes else False if clock(one["at"]) in no else True if one["played"] else None
    print(f"{len(found)} lines settled as said to it\n\n| | somebody in view | nobody in view | not known |\n|---|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | " + " | ".join(str(sum(one["way"] == way and one["view"] is view for one in found)) for view in (True, False, None)) + " |")
    its = [one for one in found if one["way"] == WAYS[1]]
    print("\n| by the sound alone | in all | a call | no call | not known |\n|---|---:|---:|---:|---:|")
    for name, view in (("somebody in view", True), ("nobody in view", False)):
        some = [one for one in its if one["view"] is view]
        print(f"| {name} | {len(some)} | " + " | ".join(str(sum(one["call"] is call for one in some)) for call in (True, False, None)) + " |")
    open_ones = [one for one in its if one["call"] is None]
    if open_ones:
        print("\nNobody has said of these yet whether somebody called:\n" + "\n".join(f"- {clock(one['at'])} · sound {one['score']:.2f} · {'somebody' if one['view'] else 'nobody'} in view" + (" · a line without \"lamp\" was played in it" if one["played"] is False else "") for one in open_ones))
    known = [one["call"] for one in its if one["view"] is False and one["call"] is not None]
    verdict = None if len(known) < 10 else 10 * sum(known) >= 9 * len(known)
    print(f"\n- by the sound alone, nobody in view: {sum(known)} of {len(known)} known were calls · bar 9 of 10, of ten at least: **{'too few' if verdict is None else 'held' if verdict else 'missed'}**")
    return verdict


def test():
    base = datetime.datetime(2026, 12, 30, 9, tzinfo=ot.ZONE).timestamp() * 1000

    def verdict(at, line, why="name", confirmed=False, settled=True, opened=True, score=0.93):
        return (base + at, VERDICT, {"line": line, "called": {"open": opened, "why": why}, "settled": settled, "name_confirmed": confirmed, "score": score, "waited_ms": 2_000})
    rows = [(base, WORLD, {"people_in_view": 0})]
    for n in range(12):
        rows.append(verdict(10_000 * (n + 1), f"s{n}"))
    rows += [verdict(200_000, "late"), verdict(203_000, "late", confirmed=True), verdict(210_000, "early", settled=False), verdict(220_000, "no", opened=False), verdict(230_000, "typed", why="typed"), (base + 240_000, WORLD, {"people_in_view": 1}), verdict(250_000, "seen"), verdict(260_000, "meant", why="for_me")]
    with tempfile.TemporaryDirectory() as folder:
        said = [{"from": base + 10_000 * (n + 1) - 2_500, "words": "Hey Lamp." if n < 10 else "Hey man.", "voice": "x"} for n in range(11)] + [{"from": base + 119_000, "words": "Lamp?", "voice": "in writing"}]
        pathlib.Path(folder, "cases.jsonl").write_text(json.dumps({"id": "a", "said": said}))
        found = lines(rows, plays([folder]))
    ways = collections.Counter((one["way"], one["view"]) for one in found)
    assert ways == {(WAYS[1], False): 12, (WAYS[0], False): 1, (WAYS[1], True): 1, (WAYS[2], True): 1}, ways
    assert [one["played"] for one in found[:12]] == [True] * 10 + [False, None]
    assert tell(found) is True and tell(found, no={"09:01:50", "09:02:00"}) is False and tell(found, yes={"09:01:50"}, no={"09:02:00"}) is True
    assert tell(found[:5]) is None
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("--played", action="append", default=[])
    ask.add_argument("--called", default="")
    ask.add_argument("--not", dest="no", default="")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(f"{args.day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    until += 86_400_000 * (until < since)     # past midnight
    rows = ot.need(sorted((one for name in args.files for one in ot.messages(name, (VERDICT, WORLD)) if since <= one[0] <= until), key=lambda one: one[0]), VERDICT, WORLD)
    of = lambda text: {part.strip().rjust(8, "0") for part in text.split(",") if part.strip()}  # noqa: E731
    tell(lines(rows, plays(args.played)), of(args.called), of(args.no))


if __name__ == "__main__":
    main()
