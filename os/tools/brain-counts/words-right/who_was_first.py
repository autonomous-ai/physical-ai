"""Since `8803fb67ff` a called line is read whole and as it is said at once, and whoever has words first gives them. Which was it, line by line, and were they right?
(#13080, 29 Dec: on the third build words came broken; is that the beep in the room, or this piece?)

  who_was_first.py --journal JOURNAL ... LIST ... [--day 2026-12-29]     `pai-hear`'s journal as text, packed or not; the lists' folders

In the journal a whole reading that somebody else was quicker than ends as `given up`, one that was first as read. Each better reading of a played line is held against
what ended within a second and a half of it. "both" and "neither" are said and belong to nobody. The clocks of the two machines have to agree to a second, and how far
they are apart is printed. No heard word is printed; the played ones that were lost are.
"""
import collections, datetime, statistics, sys

from whole_took import clock, readings
from words_right import CALL, cases, judge, lists, lost, plain

NEAR = 1.5


def first_of(at, wholes):
    """By the second of the day: `live`, `whole`, `both` or `neither`, and how far off the nearest one ended."""
    near = [r for r in wholes if abs(r["end"] - at) <= NEAR and r["ended"] in ("read", "given up")]
    how = {r["ended"] for r in near}
    apart = min((r["end"] - at for r in near), key=abs, default=None)
    return ({frozenset(["read"]): "whole", frozenset(["given up"]): "live", frozenset(["read", "given up"]): "both"}.get(frozenset(how), "neither"), apart)


def better(case):
    """Of each line played in it: what was said, and when its better words came, with what they and the last words were."""
    said = [s for s in case["said"] if s.get("from") and s.get("to") and s.get("words")]
    lines = sorted((e for e in case.get("events", []) if e["t"] == "hearing/line" and e["b"].get("line")), key=lambda e: e["at"])
    for k, s in enumerate(said):
        upto = said[k + 1]["from"] if k + 1 < len(said) else s["to"] + 6_000
        old = {e["b"]["line"] for e in lines if e["at"] < s["from"] - 300}
        mine = {e["b"]["line"] for e in lines if s["from"] - 300 <= e["at"] < upto} - old
        told = [e for e in lines if e["b"]["line"] in mine and e["at"] < s["to"] + 9_000 and e["b"].get("again") == "better" and e["b"].get("words")]
        if len(mine) == 1 and told:
            last = told[-1]["b"]["words"]
            yield s, next(e["at"] for e in told if plain(e["b"]["words"]) == plain(last)), last


def main(arguments):
    day = arguments[arguments.index("--day") + 1] if "--day" in arguments else None
    rest = [a for a in arguments if a not in ("--day", day)]
    at = rest.index("--journal")
    behind = rest[at + 1:]
    # Journals are files and lists are folders.
    import os
    journals = [a for a in behind if os.path.isfile(a)]
    wholes = list({(r["end"], r["long"], r["took"]): r for r in readings(journals)}.values())
    if not wholes:
        raise SystemExit("no whole reading in these journals: it proves nothing")
    rows, apart = [], []
    for name, file in sorted(set(lists(a for a in rest if os.path.isdir(a)))):
        for case in cases(file):
            for s, when, words in better(case):
                then = datetime.datetime.fromtimestamp(when / 1000)
                if day and str(then.date()) != day:
                    continue
                second = then.hour * 3600 + then.minute * 60 + then.second + then.microsecond / 1e6
                who, off = first_of(second, wholes)
                apart += [] if off is None else [off]
                rows.append((name, str(case.get("id")), s, who, judge(words, s["words"])[0], lost(words, s["words"]), (when - s["to"]) / 1000, second))
    if not rows:
        raise SystemExit("no played line with a better reading in these lists: it proves nothing")
    print(f"{len(rows)} played lines with a better reading; the journal's end of it {statistics.median(apart) if apart else 0:+.2f} s from its words in the middle, {min(apart, default=0):+.2f} to {max(apart, default=0):+.2f}")
    print("\n| who had it first | lines | every word right | words missing | another word | more words | behind the last word, s |\n|---|---:|---:|---:|---:|---:|---:|")
    for who in ("live", "whole", "both", "neither"):
        some = [row for row in rows if row[3] == who]
        if some:
            how = collections.Counter(row[4] for row in some)
            print(f"| {who} | {len(some)} | {how['right']} ({100 * how['right'] // len(some)}) | {how['words missing']} | {how['another word']} | {how['more words']} | {statistics.median(row[6] for row in some):.2f} |")
    print("\n| wrong | at | called | who | what | played words lost | others there |\n|---|---|---|---|---|---|---:|")
    for name, case, s, who, how, (gone, more), _, second in rows:
        if how != "right":
            print(f"| {name} {case} | {clock(second)} | {'yes' if CALL.match(s['words']) else 'no'} | {who} | {how} | {gone} | {more} |")


if __name__ == "__main__":
    main(sys.argv[1:])
