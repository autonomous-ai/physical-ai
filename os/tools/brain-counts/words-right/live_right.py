"""Are the better reader's words as good where it listens live as where the line is sent to it whole? Of the lines that were played to a lamp. (#13122, problem 1, and
Builder 3's question of 29 Dec)

  live_right.py FOLDER ... [--day YYYY-MM-DD]      a list's folder (cases.jsonl[.gz]), or one that holds such folders

A line that `parakeet` had first was sent to the better reader whole; one that only `nova` had was heard by it live, in a talk. Taken are lines that the ear had in one piece, by
kind and altogether, and beside them the same words in the same voice where both happened: the way it was read is then all that differs, but for the room at that moment.
A line is right when every word is, by `words_right.py`; no word is printed.

Set before this script ran, sixty calls by name at least on each side: live right in no more than 5 of 100 fewer than whole, and it's as good. *Known before: by last night's
table 158 of 180 calls in a talk and 69 of 80 at rest, which is nearly this split and not quite it.*
"""
import collections, datetime, sys

from words_right import CALL, TYPED, judge, lists, played


def way(play):
    """`live` or `whole`; none for a line in pieces, or one the better reader didn't have."""
    if play["lines"] != 1 or not play["nova"][0]:
        return None
    return "whole" if any(by == "parakeet" for _, by, _ in play["ways"]) else "live"


def share(plays):
    right = sum(judge(p["nova"][0], p["said"])[0] == "right" for p in plays)
    return f"{right} of {len(plays)}" + (f" ({100 * right / len(plays):.0f})" if plays else ""), right


def main(arguments):
    day = arguments[arguments.index("--day") + 1] if "--day" in arguments else None
    plays = [p for name, file in sorted(set(lists([a for a in arguments if a not in ("--day", day)]))) for p in played(name, file) if p["voice"] != TYPED]
    if day:
        plays = [p for p in plays if str(datetime.datetime.fromtimestamp(p["at"] / 1000).date()) == day]
    by = {"live": [], "whole": []}
    for p in plays:
        if how := way(p):
            by[how].append(p)
    if not plays:
        raise SystemExit("no played lines there")
    print(f"{len(plays)} played lines, {len(by['live'])} heard live by the better reader in one piece, {len(by['whole'])} sent to it whole\n\nEvery word right, by the better reader:\n")
    print("| | live | whole |\n|---|---:|---:|")
    calls = {how: [p for p in these if CALL.match(p["said"])] for how, these in by.items()}
    print(f"| called by its name | {share(calls['live'])[0]} | {share(calls['whole'])[0]} |")
    for kind in sorted({p["kind"] for these in by.values() for p in these}):
        print(f"| {kind} | " + " | ".join(share([p for p in by[how] if p["kind"] == kind])[0] for how in ("live", "whole")) + " |")
    same = collections.defaultdict(lambda: {"live": [], "whole": []})
    for how, these in by.items():
        for p in these:
            same[p["voice"], p["said"]][how].append(judge(p["nova"][0], p["said"])[0] == "right")
    pairs = [one for one in same.values() if one["live"] and one["whole"]]
    mean = lambda rights: sum(rights) / len(rights)
    better = collections.Counter("live" if mean(one["live"]) > mean(one["whole"]) else "whole" if mean(one["live"]) < mean(one["whole"]) else "the same" for one in pairs)
    print(f"\nthe same words in the same voice, both ways: {len(pairs)}; right more often live {better['live']}, whole {better['whole']}, the same {better['the same']}")
    live, whole = calls["live"], calls["whole"]
    if min(len(live), len(whole)) < 60:
        print("\nfewer than sixty calls on one side: it says nothing")
    else:
        fewer = 100 * share(whole)[1] / len(whole) - 100 * share(live)[1] / len(live)
        print(f"\nlive is right in {fewer:+.0f} of 100 fewer: " + ("AS GOOD" if fewer <= 5 else "WORSE"))


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
