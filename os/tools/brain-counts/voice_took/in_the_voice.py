#!/usr/bin/env python3
"""From the first words given to the voice to the first sound somebody hears: where does the time go?

    python3 -B -I in_the_voice.py [--finds] [--from HH:MM] [--to HH:MM] --journal FILE... RUN...

With --finds not the answers to a line, but what it looked up on the web and tells in a turn of its own, as in `ready_and_waits.py`.

FILE: `journalctl -u pai-speak -o short-unix` (or short-iso-precise). RUN: as in `../voice_among_people/voice_among_people.py`; it wants act/progress,
mind/decision, voice/saying and hearing/turn. No model, no sound; it prints counts, times and ids, no word of anybody's.

Of each answer the first of its asks, on the lamp's clock:
  written    -> its first piece is there (four words, or a short sentence) and is asked of the maker
  connected  -> a connection took it
  answered   -> the maker, and the way there and back
  first      -> the first of its sound is here
  in hand    -> 350 ms of it are here (`way.rs`, LEAD). Not told by anything, so reckoned: as if the sound came evenly from its first to its last
  heard      -> it sounds: the way to the card, and what lies ahead there
Those in which somebody spoke meanwhile are told apart: there it stands still on purpose.

What it means, written before the run. `connected`, `answered` and `first` are the maker's and the way's. `written` is the mind's writing and our cut.
`in hand` and `heard` are ours alone. If `in hand` is over 0.1 s in the middle, it is worth a mend; else the 350 ms cost nothing and stay."""
import argparse, bisect, collections, datetime, gzip, importlib.util, os, re, statistics

HERE = os.path.dirname(os.path.abspath(__file__))


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, path))
    found = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(found)
    return found


V, T = module("voice", "../voice_among_people/voice_among_people.py"), module("took", "took.py")
LEAD_MS, RATE = 350, 24
PARTS = ("written", "connected", "answered", "first", "in hand", "heard")
middle = V.middle


def journal(names):
    lines = []
    for name in names:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
            for line in file:
                head = line.split(" ", 1)
                if re.match(r"\d{4}-\d\d-\d\dT", head[0]):
                    line = f"{datetime.datetime.fromisoformat(head[0]).timestamp():.6f} {head[1]}"
                lines.append(line)
    return [one for one in T.read(lines) if one["to_first"] is not None and one["began"]]


def answers(told, asked, finds=False):
    of = collections.defaultdict(list)
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        of[topic].append((at, body))
    lines = {body["id"] for _, body in of["mind/decision"] if body["cause"] == "line"}
    if finds:
        of_find = {say: body["cause_id"] for _, body in of["mind/decision"] if body["cause_id"].startswith("found-") for say in body.get("says", [])}
        lines = set(of_find.values())
    clocks = [(at, at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us")]
    times = [at for at, _ in clocks]
    long = {body["of"]: (body["to"] - body["from"]) / RATE for _, body in of["voice/saying"] if body["at"] == 0 and body.get("to")}
    others, began = V.spoken([body for _, body in of["hearing/turn"]]), [one["began"] * 1000 for one in asked]
    first, out = {}, []
    for at, body in of["act/progress"]:
        cause = of_find.get(body["id"]) if finds else body.get("cause")
        if body["kind"] == "speech" and body["status"] == "started" and cause in lines:
            first.setdefault(cause, (at, body))
    for at, body in first.values():
        here = bisect.bisect(times, at)
        shift = statistics.median(clock for _, clock in clocks[max(0, here - 10):here + 10])
        heard = (body["at_us"] + shift) / 1000
        given = heard - body["took_ms"]
        n = bisect.bisect_left(began, given - 30)
        if n == len(asked) or began[n] > heard:
            out.append(None)
            continue
        one = asked[n]
        parts = {"written": max(began[n] - given, 0), "connected": one["connected"], "answered": one["answered"], "first": one["first sound"]}
        sound, whole = began[n] + one["to_first"], one.get("whole")
        ms = long.get(body["id"])
        parts["in hand"] = min(whole, LEAD_MS * whole / ms) if whole is not None and ms else None
        parts["heard"] = heard - sound - (parts["in hand"] or 0)
        spoke = any(since < body["at_us"] and to > body["at_us"] - body["took_ms"] * 1000 for since, to, _, _ in others)
        out.append({"at": heard, "id": body["id"], "all": body["took_ms"], "spoke": spoke, "letters": one["letters"], "whole": whole, "sound_ms": ms, **parts})
    return out


def tell(some, name):
    print(f"\n## {name}: {len(some)}, all of it the middle {middle([one['all'] for one in some]):.0f} ms, nine in ten {middle([one['all'] for one in some], 0.9):.0f}\n")
    print("| part | middle, ms | nine in ten | mean |\n|---|---:|---:|---:|")
    for part in PARTS:
        have = [one[part] for one in some if one[part] is not None]
        if have:
            print(f"| {part} | {middle(have):.0f} | {middle(have, 0.9):.0f} | {statistics.mean(have):.0f} |")
    fast = [one["sound_ms"] / max(one["whole"], 1) for one in some if one["whole"] is not None and one["sound_ms"]]
    if fast:
        at_once = sum(one["whole"] <= T.AT_ONCE_MS for one in some if one["whole"] is not None)
        print(f"\nits sound comes {middle(fast):.1f} times as fast as it is heard, one in ten under {middle(fast, 0.1):.1f}; all here at once: {at_once} of {len(fast)}")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--finds", action="store_true")
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    told = [row for run in args.runs for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]
    found = answers(told, journal(args.journal), args.finds)
    have = [one for one in found if one]
    print(f"{len(found)} {'finds' if args.finds else 'answers'} heard, {len(have)} with their request in the journal")
    for name, some in (("nobody spoke meanwhile", [one for one in have if not one["spoke"]]), ("somebody spoke meanwhile", [one for one in have if one["spoke"]])):
        if some:
            tell(some, name)


if __name__ == "__main__":
    main()
