#!/usr/bin/env python3
"""A voice begins while the lamp answers, and the line before was somebody else's. What if the lamp then said the sentence it's in to its end, and only then stood still?

    python3 -B -I to_the_sentences_end.py [--from HH:MM] [--to HH:MM] RUN...

RUN as a_voice_begins_into_it.py reads it; its facts "the line before" and "a person's before" are taken from there. The PM's question on #13270 (30 December, 23:39).

  spoken over   of the voices that had the fact and meant the lamp in the end: how long the lamp would have gone on, till the sentence's end or till it was known, whichever came first
  gone          of the holes of 0.7 s and more in an answer: those within a sentence, with the fact for every line that was open or not judged yet, and with nothing left to wait for at the
                sentence's end: no such line any more, or no further sentence. One that only moves to the sentence's end is told apart: it is still a hole

Bars, set before any run: at least half of the holes gone; whoever meant the lamp is spoken over for at most 1.5 s in nine of ten. The sentence's end is that of a piece as `voice/saying` tells it:
where a piece holds two sentences it is the second's, so what is spoken over may be less than is said here. Clocks and seconds only: no word, no name."""
import argparse, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("into", os.path.join(HERE, "a_voice_begins_into_it.py"))
A = importlib.util.module_from_spec(spec)
spec.loader.exec_module(A)
H, V = A.H, A.V
FACTS, HOLE_S, OVER_S = A.FACTS[:2], 0.7, 1.5


def sentence_end(pieces, sample):
    """The sample at which the sentence that `sample` lies in ends. None where a piece of it wasn't told whole."""
    whole = sorted({(body["from"], body["to"], body["words"]) for _, body in pieces if body.get("to") is not None})
    at = sample
    for begins, ends, words in whole:
        if ends <= at:
            continue
        if begins > at:
            return None
        if words.rstrip().endswith(H.SENTENCE_ENDS):
            return ends
        at = ends
    return None


def where(parts, wall, at):
    """The ask that sounds at `at`, or stands still then, and the sample it is at. None between two asks."""
    for part, after in zip(parts, [*parts[1:], None]):
        begins, ends = wall(part["start_us"]), wall(part["end_us"])
        if begins <= at < ends:
            return part["of"], part["from"] + int((at - begins) * H.RATE / 1000)
        if after and ends <= at < wall(after["start_us"]):
            return part["of"], part["to"]
    return None


def looked(told):
    says, holes = H.holes(told)
    _, _, _, _, of = V.read(told)
    clocks = sorted((body["at_us"], at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    wall = lambda us: (us + (min(clocks, key=lambda clock: abs(clock[0] - us))[1] if clocks else 0)) / 1000
    lines, pieces, voices, found = A.lines(of), {}, [], []
    for _, body in of["voice/saying"]:
        pieces.setdefault(body["of"], []).append((0, body))
    for one in says:
        if one["kind"] != "an answer":
            continue
        begins, ends, asked = wall(one["begins"]), wall(one["ends"]), set(one["answers"])
        facts = {}
        for name, line in lines.items():
            if name in asked or not begins < line["began"] < ends:
                continue
            told_so = A.behind_a_no(name, lines, asked), A.behind_a_persons(name, lines, asked)
            facts[name] = {fact for fact, so in zip(FACTS, told_so) if so}
            here = next(filter(None, (where(parts, wall, line["began"]) for parts in one["asks"])), None)
            end = sentence_end(pieces.get(here[0], []), here[1]) if here else None
            rest = 0.0 if here is None else None if end is None else (end - here[1]) / H.RATE
            settled = [opened for _, is_settled, opened, _ in line["verdicts"] if is_settled]
            known = min((at for at, _, opened, _ in line["verdicts"] if opened), default=None)
            voices.append({"at": line["began"], "facts": facts[name], "for_lamp": bool(settled and settled[-1]), "rest": rest,
                           "over": None if rest is None else min(rest, (known - line["began"]) / 1000) if known else rest})
        asks = [parts[0]["of"] for parts in one["asks"]]
        for hole in holes:
            if hole["kind"] != "an answer" or hole["gap"] < HOLE_S or hole["of"] not in asks or not begins <= hole["at"] <= ends:
                continue
            mine = pieces.get(hole["of"], [])
            end = sentence_end(mine, hole["sample"])
            within = "not told" if hole["ended"] is None and hole["new"] or end is None else "between two" if hole["ended"] else "within one"
            row = {"where": within, "gone": set(), "moved": set()}
            if within == "within one":
                open_ones = lambda at: [name for name, line in lines.items() if name not in asked and A.open_at(line, at)]
                there, after = open_ones(hole["at"]), open_ones(hole["at"] + (end - hole["sample"]) * 1000 / H.RATE)
                more = end < max(body["to"] for _, body in mine if body.get("to") is not None) or hole["of"] != asks[-1]
                for fact in FACTS:
                    if there and all(fact in facts.get(name, ()) for name in there):
                        row["moved" if more and after else "gone"].add(fact)
            found.append(row)
    return voices, found


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at, form="%H:%M": datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime(form)
    voices, holes = [], []
    # Each run by itself: two lists may use the same ids.
    for run in args.runs:
        some, found = looked([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])
        voices, holes = voices + some, holes + found
    count = lambda name: sum(hole["where"] == name for hole in holes)
    print(f"holes of {HOLE_S} s and more in an answer: {len(holes)}; within a sentence {count('within one')}, between two {count('between two')}, not told {count('not told')}")
    for fact in FACTS:
        mine = [one for one in voices if fact in one["facts"]]
        rests = [one["rest"] for one in mine if one["rest"] is not None]
        print(f"\n{fact}: {len(mine)} such voices began into an answer; the rest of the sentence, in the middle {V.middle(rests):.1f} s, at nine in ten {V.middle(rests, 0.9):.1f} s; not told {len(mine) - len(rests)}")
        gone, moved = (sum(fact in hole[name] for hole in holes) for name in ("gone", "moved"))
        print(f"  holes gone {gone} of {len(holes)}: {'held' if holes and 2 * gone >= len(holes) else 'MISSED'} (bar: half); only moved to the sentence's end {moved}")
        meant = [one for one in mine if one["for_lamp"]]
        told = [one for one in meant if one["over"] is not None]
        long = [one for one in told if one["over"] > OVER_S]
        print(f"  meant the lamp {len(meant)}, not told {len(meant) - len(told)}; spoken over for more than {OVER_S} s {len(long)}: "
              + ("nobody to judge it by" if not told else "held" if 10 * len(long) <= len(told) else "MISSED") + " (bar: one in ten)")
        for one in sorted(told, key=lambda one: one["at"]):
            print(f"    {clock(one['at'], '%H:%M:%S')}, spoken over for {one['over']:.1f} s")


if __name__ == "__main__":
    main()
