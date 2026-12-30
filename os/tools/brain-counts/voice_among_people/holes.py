#!/usr/bin/env python3
"""The holes in the middle of what the lamp says: did it stand still for a line, or was the rest of its sound not there yet?

    python3 -B -I holes.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, and the same holes: a tenth of a second and more between two stretches of one ask, with none of its sound missing between them. It prints clocks,
seconds, counts and states: no word, no name.

Of each hole, by what had been told as it began:
  a line       one was open, in whatever state (`hearing/turn`), or over and not settled yet (`call/verdict`): `pai-speak` stands still for those on purpose. That it was so is no
               proof that it was the reason, so where the sound wasn't there either, it says both
  its sound    all of that sentence's sound had come (`voice/saying` with its `to`), or not yet. Only where it hadn't can its maker have been too slow
  where        how far into the answer the gap began and whether the previous piece ended a sentence.
               A pause after the first four words requires a four-word piece starting at character zero
               (`voice/saying.at`). A later piece can have four words too. Missing pieces stay unknown."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
RATE, HOLE_US = 24_000, 100_000
SENTENCE_ENDS = tuple(".!?。！？")          # `Cut::sentence_end`
FIRST_WORDS = 4         # `cut.rs`: the first piece goes once this many have come, where no sentence ended before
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
                # Keep the words and their character offset from the same completed piece.
                before = next((body for body in reversed(mine) if body.get("to") == sample and body["from"] < sample), None)
                following = next((body for body in mine if body["from"] == sample), None)
                sizes = [len(body["words"].split()) if body else None for body in (before, following)]
                came = [told_at for told_at, body in pieces[part["of"]] if body["from"] == begin and body.get("to") is not None and body["to"] > sample]
                out.append({"at": at, "of": part["of"], "sample": sample, "clock": datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M:%S"), "gap": gap / V.S, "kind": one["kind"], "into": (sample - parts[0]["from"]) / RATE,
                            "sentence": (sample - begin) / RATE, "there": bool(came) and min(came) <= at, "told": bool(came),
                            "ended": before["words"].rstrip().endswith(SENTENCE_ENDS) if before else None,
                            "offset": before["at"] if before else None, "new": begin == sample or bool(before), "sizes": sizes, "lines": lines_at(turns, settled, at)})
    return says, out


def cause(hole):
    if not hole["told"]:
        return "a line, and whether its sound was there isn't told" if hole["lines"] else "whether its sound was there isn't told, no line"
    return ("a line, and its sound wasn't all there" if hole["lines"] else "its sound wasn't all there, no line") if not hole["there"] else "a line" if hole["lines"] else "neither"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    # Each run by itself: two can have an ask of the same id, and the lamp's clock starts anew (Rebrand on #13165, 29 December, 23:57).
    says, found = [], []
    for run in args.runs:
        some, more = holes([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])
        says, found = says + some, found + more
    print(f"it spoke {len(says)} times; holes of a tenth of a second and more: {len(found)}")
    for why, count in collections.Counter(map(cause, found)).most_common():
        print(f"  {why}: {count}")
    new = [hole for hole in found if hole["new"]]
    for name, some in (("its sound came later and no line was there", [hole for hole in new if hole["told"] and not hole["there"] and not hole["lines"]]),
                       ("a line was there, or its sound, or that isn't told", [hole for hole in new if hole["lines"] or hole["there"] or not hole["told"]])):
        ended = [hole["ended"] for hole in some]
        if some:
            print(f"  before a new piece, {name}: {len(some)}; in the middle of a sentence {ended.count(False)}, behind a whole one {ended.count(True)}, not told {ended.count(None)}")
    middle = [hole for hole in new if hole["ended"] is False]
    if middle:
        four = [hole for hole in middle if hole["offset"] == 0 and hole["sizes"][0] == FIRST_WORDS]
        print(f"  in the middle of a sentence, behind exactly its first {FIRST_WORDS} words: {len(four)} of {len(middle)}")
        late = sum(hole["told"] and not hole["there"] and not hole["lines"] for hole in four)
        print(f"    of these, {late} had late sound and no open line")
    for hole in found:
        where = {False: ", in the middle of a sentence", True: ", behind a whole sentence", None: ""}[hole["ended"]] if hole["new"] else ""
        if hole["new"]:
            where += " ({} words, then {})".format(*("?" if size is None else size for size in hole["sizes"]))
            where += f", preceding piece starts at character {hole['offset'] if hole['offset'] is not None else '?'}"
        lines = ", ".join(f"{state} ({'with words' if words else 'no word' if words is False else 'not known'})" for state, words in hole["lines"]) or "no line"
        there = "all its sound was there" if hole["there"] else "its sound came later" if hole["told"] else "whether its sound was there isn't told"
        print(f"  {hole['clock']}  {hole['gap']:.2f} s, {hole['kind']}, {hole['into']:.1f} s into it, {hole['sentence']:.1f} s into its sentence{where}: {there}; {lines}")


if __name__ == "__main__":
    main()
