#!/usr/bin/env python3
"""How many of the calls to our Qwen went out while the lamp itself held nobody to be there, and why did it hold somebody there in the others? (#13331, 8248548415: what's to be gathered "while nobody is at the lamp")
No model, no picture, no word printed.
topics: world/state

    alone_by_its_own_word.py --day YYYY-MM-DD --from HH:MM --to HH:MM RECORD BUS...
    alone_by_its_own_word.py --test

RECORD: the folder of the thinking's day.*.jsonl; BUS: `world/state` of that stretch, any number of files.
The thinking calls itself alone with `here.someone` false and no face in view (`View::nobody_here`), so a rule on that saves only what stands in the rows "alone". Each other second is parted by the first that holds, in this order:
a face near · a face further off · they were heard and not seen (`heard_us`) · a hand (`felt_us`) · the look (`looked_us`) · none of these: held after the last face, by how long ago that was seen (`unseen_since_us`), and whether its place is out of the picture since cannot be told here.
The second table says whether they were there: a stretch without a face that ends with one was somebody who sat there turned away (or whoever came in their stead); one that ends alone was a stay held on for nobody.
"Quiet" is a second in which nobody had said a word for a minute."""
import argparse
import base64
import bisect
import collections
import datetime
import json
import pathlib
import re
import subprocess
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parent.parent / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402

def worlds_of(names, since, until):
    """[(the wall clock in ms, the lamp's own clock, world/state)]: a sum of a time in it needs the clock that it was written by"""
    out = {}
    for name in names:
        with ot.gzip.open(name, "rt", errors="replace") if open(name, "rb").read(2) == b"\x1f\x8b" else ot.lzma.open(name, "rt", errors="replace") if open(name, "rb").read(6) == b"\xfd7zXZ\0" else open(name, encoding="utf-8", errors="replace") as lines:
            try:
                for text in lines:
                    if f'"{WORLD}"' not in text[:600] and f'"{WORLD}"' not in text[-300:]:
                        continue
                    try:
                        one = json.loads(text)
                        head = one["header"]
                        if head["topic"] == WORLD and since - HOLE <= head["at_unix_ms"] <= until:
                            out[head["at_unix_ms"]] = (head["at_unix_ms"], head["at_us"], json.loads(base64.b64decode(one["payload_b64"])))
                    except (ValueError, KeyError):
                        continue
            except EOFError:        # one still being written
                pass
    return [out[at] for at in sorted(out)]


WORLD, MINUTE, HOLE = "world/state", 60_000, 3_000
CALLS = ("the look", "a skill", "the thought", "another")


def call(name):
    return "the look" if name.endswith("-look") else "a skill" if name.endswith("-fits") else "the thought" if re.search(r"-\d+$", name) else "another"


def why(world, at_us):
    here = world.get("here")
    if not isinstance(here, dict) or not isinstance(here.get("someone"), bool):
        return "nobody can say"
    if world.get("people_in_view"):
        return "a face near" if any(one.get("near") for one in world.get("people") or []) else "a face further off"
    if not here["someone"]:
        return "alone"
    for key, name in (("heard_us", "heard, not seen"), ("felt_us", "a hand on it"), ("looked_us", "by its look")):
        if here.get(key) is not None:
            return name
    since = here.get("unseen_since_us")
    if since is None:
        return "held, no time told"
    ago = (at_us - since) / 1e6
    return "held, unseen for under 80 s" if ago < 80 else "held, unseen for 80 s to 10 min" if ago < 600 else "held, unseen for longer"


def count(worlds, asked):
    """({why: [seconds, quiet seconds]}, {why: calls by kind}, {why: quiet calls}, those without a word of the world just then)"""
    spans, calls, still, lost = collections.defaultdict(lambda: [0, 0]), collections.defaultdict(collections.Counter), collections.Counter(), 0
    told = [(at, why(world, at_us), not (lambda ms: ms is not None and ms < MINUTE)(with_me.of(world, "heard", "spoke_ms_ago"))) for at, at_us, world in worlds]
    for (at, kind, quiet), (then, _, _) in zip(told, told[1:]):
        if then - at <= HOLE:
            spans[kind][0] += (then - at) / 1000
            spans[kind][1] += (then - at) / 1000 * quiet
    times = [at for at, _, _ in told]
    for at, name in asked:
        n = bisect.bisect_right(times, at) - 1
        if n < 0 or at - times[n] > HOLE:
            lost += 1
            continue
        calls[told[n][1]][call(name)] += 1
        still[told[n][1]] += told[n][2]
    return spans, calls, still, lost


def stays(worlds, asked):
    """How each stretch ended in which somebody was held to be there and no face was in view: [(how, seconds, calls)]. A face again: they sat there all the while, or somebody came in their stead; alone: they had gone, and what was held was too much.
    None is told of one that a hole cuts or that the record's end does."""
    out, begun, last, times = [], None, None, sorted(at for at, _ in asked)
    calls = lambda since, until: bisect.bisect_left(times, until) - bisect.bisect_left(times, since)
    for at, at_us, world in worlds:
        kind = why(world, at_us)
        state = "face" if kind.startswith("a face") else kind if kind in ("alone", "nobody can say") else "held"
        if last is not None and at - last > HOLE:
            state, begun = state if state != "held" else "cut", None
        if state == "held":
            begun = at if begun is None else begun
        elif begun is not None:
            if state in ("face", "alone"):
                out.append((state, (at - begun) / 1000, calls(begun, at)))
            begun = None
        last = at
    return out


def show_stays(found):
    out = ["", "| nobody in view and somebody held to be there, until | stretches | minutes | the longest, s | calls |", "|---|---:|---:|---:|---:|"]
    for how, name in (("face", "a face was there again"), ("alone", "it held nobody there any more")):
        its = [one for one in found if one[0] == how]
        out.append(f"| {name} | {len(its)} | {sum(one[1] for one in its) / 60:.1f} | {max((one[1] for one in its), default=0):.0f} | {sum(one[2] for one in its)} |")
    return "\n".join(out)


def show(found):
    spans, calls, still, lost = found
    out = ["| by the world's own word | minutes | of them quiet | " + " | ".join(CALLS) + " | all | of them quiet |", "|---|---:|---:|" + "---:|" * (len(CALLS) + 2)]
    for kind in sorted(set(spans) | set(calls), key=lambda one: (-sum(calls[one].values()), one)):
        out.append(f"| {kind} | {spans[kind][0] / 60:.1f} | {spans[kind][1] / 60:.1f} | " + " | ".join(str(calls[kind][one]) for one in CALLS) + f" | {sum(calls[kind].values())} | {still[kind]} |")
    every = sum(sum(one.values()) for one in calls.values())
    unseen = [one for one in calls if one not in ("alone", "nobody can say") and not one.startswith("a face")]
    return "\n".join([*out, "", f"{every} calls; without the world's word just then: {lost}", f"**Alone by its own word: {sum(calls['alone'].values())} of {every}. Somebody there by its word and no face in view: {sum(sum(calls[one].values()) for one in unseen)}, of these with a minute's quiet {sum(still[one] for one in unseen)}.**"])


def test():
    S = 1_000_000
    here = lambda **more: {"people_in_view": 0, "here": {"someone": True, **more}}
    near = {"people_in_view": 1, "people": [{"near": True}], "here": {"someone": True}, "heard": {"spoke_ms_ago": 500}}
    assert [why(one, 1000 * S) for one in ({}, {"here": {}}, near, {"people_in_view": 2, "people": [{"near": False}], "here": {"someone": False}}, {"people_in_view": 0, "here": {"someone": False}}, here(heard_us=1, unseen_since_us=1), here(felt_us=1), here(looked_us=1), here(), here(unseen_since_us=990 * S), here(unseen_since_us=900 * S), here(unseen_since_us=1 * S))] == [
        "nobody can say", "nobody can say", "a face near", "a face further off", "alone", "heard, not seen", "a hand on it", "by its look", "held, no time told", "held, unseen for under 80 s", "held, unseen for 80 s to 10 min", "held, unseen for longer"]
    worlds = [(n * 1000, n * S, near if n < 60 else here(unseen_since_us=60 * S if n < 90 else -40 * S) if n < 120 else {"people_in_view": 0, "here": {"someone": False}}) for n in range(0, 181)] + [(300_000, 300 * S, near)]
    asked = [(5_000, "r-7"), (61_000, "r-7-look"), (100_000, "r-7-look"), (130_000, "r-8-fits"), (131_000, "r-9-face"), (250_000, "r-9")]
    said = show(count(worlds, asked))
    # The hole behind the third minute belongs to nobody, and the call in it neither.
    for line in ("| a face near | 1.0 | 0.0 | 0 | 0 | 1 | 0 | 1 | 0 |", "| held, unseen for under 80 s | 0.5 | 0.5 | 1 | 0 | 0 | 0 | 1 | 1 |", "| held, unseen for 80 s to 10 min | 0.5 | 0.5 | 1 | 0 | 0 | 0 | 1 | 1 |", "| alone | 1.0 | 1.0 | 0 | 1 | 0 | 1 | 2 | 2 |", "5 calls; without the world's word just then: 1", "**Alone by its own word: 2 of 5. Somebody there by its word and no face in view: 2, of these with a minute's quiet 2.**"):
        assert line in said, (line, said)
    # Unseen twice: back after ten seconds, then gone; and a third time with a hole in it, of which nobody knows.
    unseen, none = here(unseen_since_us=0), {"people_in_view": 0, "here": {"someone": False}}
    seen = [near] * 5 + [unseen] * 10 + [near] * 5 + [unseen] * 80 + [none] * 5
    assert stays([(n * 1000, n * S, one) for n, one in enumerate(seen)], [(7_000, "r-1"), (30_000, "r-2"), (31_000, "r-2-look"), (102_000, "r-3")]) == [("face", 10, 1), ("alone", 80, 2)]
    assert stays([(0, 0, near), (1_000, S, unseen), (9_000, 9 * S, unseen), (10_000, 10 * S, near)], []) == []
    at = datetime.datetime(2026, 12, 31, 13, 30, tzinfo=with_me.ZONE).timestamp() * 1000
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps({"by": "stream", "what": "asked", "id": name, "at_ms": when + at, "facts": {}}) for when, name in asked), encoding="utf-8")
        bus = pathlib.Path(folder, "bus.jsonl")
        bus.write_text("\n".join(json.dumps({"header": {"topic": WORLD, "at_us": at_us, "at_unix_ms": int(at + when)}, "payload_b64": base64.b64encode(json.dumps(world).encode()).decode()}) for when, at_us, world in worlds), encoding="utf-8")
        ran = subprocess.run([sys.executable, "-B", __file__, "--day", "2026-12-31", "--from", "13:30", "--to", "14:30", folder, str(bus)], capture_output=True, text=True, check=False)
        assert ran.stdout.startswith(said) and "| it held nobody there any more | 1 | 1.0 | 60 | 2 |" in ran.stdout and "| a face was there again | 0 |" in ran.stdout, ran
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("bus", nargs="*")
    for name in ("--day", "--to"):
        given.add_argument(name)
    given.add_argument("--from", dest="begin")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    worlds = worlds_of(given.bus, since, until)
    asked = [(row["at_ms"], row.get("id") or "") for row in with_me.rows(given.record) if row.get("by") == "stream" and row.get("what") == "asked" and since <= row["at_ms"] < until]
    if not worlds or not asked:
        sys.exit("**No world/state or no question in that time: nothing can be said.**")
    print(show(count(worlds, asked)) + "\n" + show_stays(stays(worlds, asked)))


if __name__ == "__main__":
    main()
