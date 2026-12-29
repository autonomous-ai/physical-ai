#!/usr/bin/env python3
"""Two people change seats ten times in front of a real lamp, in an order known beforehand: did it go on for the same one, and begin anew for the other?

    python3 -B -I changed_seats.py --journal JOURNAL --day YYYY-MM-DD --from HH:MM:SS --to HH:MM:SS [--order LLRRLRRRLLL] [--sat HH:MM:SS,...] [FILE...]
    python3 -B -I changed_seats.py --test

The sheet: one of two sits in view for 25 s, goes wholly out of view for 15 s, then whoever is next. The order says who, L and R: eleven sittings, ten changes.
JOURNAL is `pai-seen`'s, as in `sittings_on_the_lamp.py`; it alone decides. --from is when the first one sat down, --to when the last one was through.

A change is a time nobody was in view for 8 s and more; a shorter one is a face lost for a moment and no change. If the journal hasn't exactly as many as the
sheet, nothing is guessed: whoever kept the time wrote down when each sat down, first one included, and --sat gives those; a change the journal has none for
within 12 s is left out and said so.

- right at once: it went on for the same one, or began anew for the other. Put right: it went on for the other, and began anew within 10 s. Apart from each other
- wrong: all else, and a sitting of the same one that begins anew later while they sit there
FILE, if given, is the record with `humans/faces/tracked`: what the eyes said of the two stands beside each change, and decides nothing.

Bar, before anybody sat down: 9 of 10 right, at once or put right, of ten changes at least. Beside it what lamps that never look would have got on the very
changes that were seen: if one of those reaches the bar too, there's no verdict. Ten are few: held is a good sign and no proof.
"""
import argparse, contextlib, datetime, importlib.util, io, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("really_another", HERE / "really_another.py")
ra = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ra)
lamp, ws = ra.lamp, ra.ws
AWAY_S, RIGHTED_S, NEAR_S, LATE_S = 8, 10, 12, 5
NEW = (ra.ANEW, "handed on")
AT_ONCE, RIGHTED, WRONG = "right at once", "put right within 10 s", "wrong"


def steps(name, ends):
    """What the journal says of the sitting: (when, went on, begun anew, ... or closed)."""
    found = set()
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (lamp.gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        for n, text in enumerate(lines):
            line = lamp.LINE.match(text)
            if not line:
                if "the sitting's timers" in text and lamp.SEEN.search(text):
                    sys.exit("No count: the journal's times aren't seconds since 1970.")
                continue
            if ends[0] - LATE_S <= float(line[1]) <= ends[1] + LATE_S:
                how = "closed" if lamp.CLOSED.match(line[3]) else next((how for begins, how in lamp.ENDS if line[3].startswith(begins)), None)
                if not how:
                    sys.exit("No count: a line of the sitting's that this script doesn't know.")
                found.add((float(line[1]), n, line[2], how))
    if len({run for _, _, run, _ in found}) > 1:
        sys.exit("No count: `pai-seen` began anew while they sat there.")
    return [(at, how) for at, _, _, how in sorted(found)]


def returns(said):
    """Each time somebody is back after 8 s and more: (since when nobody, when back, how it went on, what came while they sat there)."""
    found, closed = [], None
    for at, how in said:
        if how == "closed":
            closed = at
        elif closed is not None and at - closed >= AWAY_S:
            found.append((closed, at, how, []))
            closed = None
        else:
            if found:
                found[-1][3].append((at, how))
            closed = None
    return found


def judged(same, one):
    _, back, how, later = one
    anew = [at - back for at, what in later if what in NEW]
    if same:
        return AT_ONCE if how == ra.ON and not anew else WRONG
    return AT_ONCE if how in NEW else RIGHTED if how == ra.ON and anew and anew[0] <= RIGHTED_S else WRONG


def matched(found, order, sat):
    """Which return of the journal is which change of the sheet."""
    if not sat:
        if len(found) != len(order) - 1:
            sys.exit(f"No count: the journal has {len(found)} changes and the sheet {len(order) - 1}. When did each sit down? --sat, please, the first one too.")
        return list(enumerate(found, 1))
    if len(sat) != len(order):
        sys.exit(f"No count: {len(sat)} times for {len(order)} sittings.")
    out, left = [], list(found)
    for n, at in enumerate(sat[1:], 1):
        near = [one for one in left if abs(one[1] - at) <= NEAR_S]
        if near:
            best = min(near, key=lambda one: abs(one[1] - at))
            out.append((n, best))
            left = [one for one in left if one[1] > best[1]]
    return out


def never_look(sames):
    """How lamps that never look would have done on these."""
    turns = [[n % 2 == first for n in range(len(sames))] for first in (0, 1)]
    last = [True, *sames[:-1]]
    ways = {"always the same one": [True] * len(sames), "always somebody new": [False] * len(sames), "as last time": last, "not as last time": [not one for one in last],
            "by turns": turns[0], "by turns, the other way": turns[1]}
    return {name: sum(a == b for a, b in zip(way, sames)) for name, way in ways.items()}


def show(pairs, order, eyes=None):
    print("**Ten changes of two people, by the lamp's own journal**\n")
    print("| change | who sits down | the lamp | | nobody in view before |" + (" its eyes |" if eyes else "") + "\n|---:|---|---|---|---:|" + ("---|" if eyes else ""))
    came, sames = [], []
    for n, one in pairs:
        same = order[n] == order[n - 1]
        what = judged(same, one)
        came.append(what)
        sames.append(same)
        beside = f" {eyes.said(one[0] * 1000, one[1] * 1000)[0]} |" if eyes else ""
        print(f"| {n} | {'the same one' if same else 'the other'} | {one[2]} | {'**wrong**' if what == WRONG else what} | {one[1] - one[0]:.0f} s |{beside}")
    seen, planned = len(came), len(order) - 1
    if not seen:
        sys.exit("No count: none of the changes is in the journal.")
    right = seen - came.count(WRONG)
    guess = never_look(sames)
    best = max(guess, key=guess.get)
    print(f"\n- right {right} of {seen}: at once {came.count(AT_ONCE)}, put right within {RIGHTED_S} s {came.count(RIGHTED)}; not in the journal: {planned - seen} of {planned}")
    for same, name in ((True, "the same one"), (False, "the other")):
        here = [what for one, what in zip(sames, came) if one == same]
        print(f"- {name} sat down: right {sum(what != WRONG for what in here)} of {len(here)}")
    print("- lamps that never look, on these: " + ", ".join(f"{name} {n}" for name, n in guess.items()))
    missed = seen - right > max(seen, 10) // 10
    verdict = (f"no verdict, \"{best}\" would reach it too" if guess[best] * 10 >= seen * 9 else "**missed**" if missed else f"too few, {seen}" if seen < 10 else "held")
    print(f"- 9 of 10 right, of ten at least: {verdict}")


def test():
    zero, say, order = 1_798_110_000, "the sitting's timers ", "LLRRLRRRLLL"
    texts = {"closed": say + "kept unsaid for up to 120 s: the gate closed (nobody)", ra.ON: say + "goes on: the gate opened again within 120 s",
             ra.ANEW: say + "wiped: the gate opened again on another face than the one it was kept for (by the world it is somebody else)"}
    truth = [a == b for a, b in zip(order, order[1:])]
    assert (len(truth), sum(truth)) == (10, 6)

    def day(does, more=()):
        """What the lamp says at each change, and lines beside it."""
        out = list(more)
        for n, how in enumerate(does, 1):
            out += [(n * 40 - 13, "closed"), (n * 40 + 1, how)] if how else []
        return sorted(out)

    def play(lines, sat=None):
        with tempfile.TemporaryDirectory(prefix="changed-seats-test-") as folder, contextlib.redirect_stdout(io.StringIO()) as said:
            name = pathlib.Path(folder) / "journal"
            name.write_text("".join(f"{zero + at}.250000 lamp pai-seen[5]: pai-seen: {texts[how]}\n" for at, how in lines))
            show(matched(returns(steps(name, (zero, zero + 430))), order, sat), order)
        return said.getvalue()
    good = [ra.ON if same else ra.ANEW for same in truth]
    assert "right 10 of 10: at once 10" in play(day(good)) and play(day(good)).rstrip().endswith("held")
    assert "right 6 of 10" in play(day([ra.ON] * 10)) and play(day([ra.ON] * 10)).rstrip().endswith("**missed**")
    assert "right 4 of 10" in play(day([ra.ANEW] * 10))
    other, same = truth.index(False), truth.index(True)
    late = [*good[:other], ra.ON, *good[other + 1:]]
    back = (other + 1) * 40 + 1
    assert "at once 9, put right within 10 s 1" in play(day(late, [(back + 6, ra.ANEW)]))
    assert "right 9 of 10: at once 9, put right within 10 s 0" in play(day(late, [(back + 14, ra.ANEW)])), "too late is wrong"
    assert "right 9 of 10" in play(day(good, [((same + 1) * 40 + 15, ra.ANEW)])), "begun anew while the same one sat there"
    assert "right 10 of 10" in play(day(good, [(50, "closed"), (53, ra.ON)])), "a face lost for three seconds is no change"
    sat = [zero + n * 40 for n in range(11)]
    gone = play(day([*good[:4], None, *good[5:]]), sat)
    assert "right 9 of 9" in gone and "not in the journal: 1 of 10" in gone and gone.rstrip().endswith("too few, 9")
    two = [ra.ANEW, ra.ANEW, *good[2:]]
    assert play(day([ra.ANEW, ra.ON, *good[2:]])).rstrip().endswith("**missed**") and "right 9 of 10" in play(day(two))
    for lines, times in ((day([*good[:4], None, *good[5:]]), None), (day(good), sat[:-1]), ([], sat)):
        try:
            play(lines, times)
        except SystemExit as no:
            assert str(no).startswith("No count"), no
        else:
            raise AssertionError("counted what doesn't fit the sheet")
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--journal", required=True)
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("--order", default="LLRRLRRRLLL")
    ask.add_argument("--sat", default="")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if set(args.order) != {"L", "R"}:
        ask.error("the order is L and R alone")

    def when(at):
        return datetime.datetime.fromisoformat(f"{args.day}T{at}").replace(tzinfo=ws.ZONE).timestamp()
    ends = when(args.since), when(args.to)
    pairs = matched(returns(steps(args.journal, ends)), args.order, [when(at) for at in args.sat.split(",")] if args.sat else None)
    eyes = None
    if args.files:
        eyes = ra.Eyes([(at, body) for name in args.files for at, topic, body in ws.messages(name)
                        if topic == ws.FACES and (ends[0] - 60) * 1000 <= at <= (ends[1] + 120) * 1000])
        eyes.settle()
    show(pairs, args.order, eyes)


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)
        raise
