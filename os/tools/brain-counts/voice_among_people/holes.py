#!/usr/bin/env python3
"""The holes in the middle of what the lamp says: did it stand still for a line, or was the rest of its sound not there yet?

    python3 -B -I holes.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, and the same holes: a tenth of a second and more between two stretches of one ask, with none of its sound missing between them. It prints clocks,
seconds, counts and states: no word, no name.

Of each hole, by what had been told as it began:
  a line       one was open, in whatever state (`hearing/turn`), or over and not settled yet (`call/verdict`): `pai-speak` stands still for those on purpose. That it was so is no
               proof that it was the reason, so where the sound wasn't there either, it says both
  its sound    all of that sentence's sound had come (`voice/saying` with its `to`), or not yet. Only where it hadn't can its maker have been too slow
  where        how far into the ask, and how far into its sentence: at nought the next sentence was begun too late"""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
RATE, HOLE_US = 24_000, 100_000
LASTS_MS = 500          # `HearingTurn::LASTS`: a state not told anew for longer is over


def lines_at(turns, settled, at):
    """The lines that were open at `at`, or over and not settled: (state, whether it had words)."""
    last = {}
    for told, body in turns:
        if told > at:
            break
        last[body["line"]] = (told, body)
    out = []
    for line, (told, body) in last.items():
        judged = settled.get(line, float("inf")) <= at
        if body["state"] == "ended":
            if not judged and at - told < 20_000:
                out.append(("over, not settled", body.get("words")))
        elif at - told <= LASTS_MS:
            out.append((body["state"], body.get("words")))
    return out


def holes(told):
    says, _, _, _, of = V.read(told)
    # The lamp's clock against the wall's, by whatever was told nearest: after a power cut the lamp counts anew.
    clocks = sorted((body["at_us"], at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    near = lambda us: min(clocks, key=lambda clock: abs(clock[0] - us))[1] if clocks else 0
    turns, settled = of["hearing/turn"], {}
    for at, body in of["call/verdict"]:
        if body.get("settled") and body.get("line"):
            settled.setdefault(body["line"], at)
    pieces = collections.defaultdict(list)
    for at, body in of["voice/saying"]:
        pieces[body["of"]].append((at, body))
    out = []
    for one in says:
        for parts in one["asks"]:
            for part, after in zip(parts, parts[1:]):
                gap = after["start_us"] - part["end_us"]
                if gap < HOLE_US or after["from"] != part["to"]:
                    continue
                at, sample = (part["end_us"] + near(part["end_us"])) / 1000, part["to"]
                mine = [body for _, body in pieces[part["of"]] if body["from"] <= sample]
                begin = max((body["from"] for body in mine), default=0)
                came = [told_at for told_at, body in pieces[part["of"]] if body["from"] == begin and body.get("to") is not None and body["to"] > sample]
                out.append({"at": at, "clock": datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M:%S"), "gap": gap / V.S, "kind": one["kind"], "into": (sample - parts[0]["from"]) / RATE,
                            "sentence": (sample - begin) / RATE, "there": bool(came) and min(came) <= at, "told": bool(came), "lines": lines_at(turns, settled, at)})
    return says, out


def cause(hole):
    return ("a line, and its sound wasn't all there" if hole["lines"] else "its sound wasn't all there, no line") if not hole["there"] else "a line" if hole["lines"] else "neither"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    says, found = holes([row for run in args.runs for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])
    print(f"it spoke {len(says)} times; holes of a tenth of a second and more: {len(found)}")
    for why, count in collections.Counter(map(cause, found)).most_common():
        print(f"  {why}: {count}")
    for hole in found:
        lines = ", ".join(f"{state} ({'with words' if words else 'no word' if words is False else 'not known'})" for state, words in hole["lines"]) or "no line"
        there = "all its sound was there" if hole["there"] else "its sound came later" if hole["told"] else "whether its sound was there isn't told"
        print(f"  {hole['clock']}  {hole['gap']:.2f} s, {hole['kind']}, {hole['into']:.1f} s into it, {hole['sentence']:.1f} s into its sentence: {there}; {lines}")


if __name__ == "__main__":
    main()
