#!/usr/bin/env python3
"""When was the new ear deaf, and how soon after a call? Out of the same journal as count.py: numbers, no word and no time of day.

    python3 rests.py night.txt            the totals. night.txt: journalctl -u pai-name -o short-unix --since ... --until ...
    python3 rests.py --each night.txt     and each time by itself: not for others, from a lamp somebody lives with
    python3 rests.py --test

Deaf is what lies between its going and its coming back: a rest (hot, or nobody says how warm the board is), and a time in which its program was gone. Today's ear hears on through both.
Each is told with the hour of the journal it began in, its length, and how long after the last call: one that either ear took for its name, today's only if sure of it (0.9). A rest right after
a call matters more than one in an empty hour. What isn't in the journal at all is count.py's to tell."""
import contextlib
import io
import sys

import count

GOES = ("the pair rests", "the pair is gone", "the pair has no thread", "started ")
COMES = ("the board is cool: the pair hears", "the pair listens beside")
SOON_S = 300


def told(text):
    return [(float(m[1]), m[2]) for m in map(count.LINE.match, text.splitlines()) if m]


def deaf(lines):
    """(from, until, why) of each time it didn't hear. The journal may begin when it has long been listening, or in the middle of a rest: its first minute line tells which."""
    first = next((text for _, text in lines if text.startswith(GOES + COMES + ("pair, last minute:",))), "")
    out, since, why = [], None, ""
    if first.startswith("pair, last minute:") and "rests=true" in first:
        since, why = lines[0][0], "resting as the journal begins"
    for at, text in lines:
        if text.startswith(COMES):
            if since is not None and at > since:
                out.append((since, at, why))
            since = None
        elif text.startswith(GOES):
            reason = text.split(": ")[-1] if text.startswith("the pair rests") else "starting" if text.startswith("started") else "its program was gone"
            since, why = (at if since is None else since), reason if since is None else why
    if since is not None and lines[-1][0] > since:
        out.append((since, lines[-1][0], why + ", till the end"))
    return out


def rests(text, each=False):
    lines = told(text)
    if not lines:
        sys.exit("No line of pai-name in it. It wants: journalctl -u pai-name -o short-unix")
    if not any(line.startswith(("pair, last minute:", *COMES)) for _, line in lines):
        sys.exit("NOT ONE LINE of the new ear in it: it didn't run, or couldn't listen. That is no hour heard.")
    begin, whole = lines[0][0], lines[-1][0] - lines[0][0]
    sure = [at for at, line in lines if count.TODAYS(line) and (count.number("score", line) or 0) >= 0.9]
    new = [one[0] for one in count.hearings([line for line in lines if line[1].startswith("pair heard:")]) if not one[3]]
    calls, found = sorted(sure + new), deaf(lines)
    lost = sum(until - since for since, until, _ in found)
    print(f"the new ear heard in {60 * (1 - lost / whole):.1f} of each 60 minutes, over {whole / 3600:.1f} hours; deaf {len(found)} times, {lost / 60:.1f} minutes in all")
    soon, missed, reasons, single = 0, 0, {}, []
    for n, (since, until, why) in enumerate(found, 1):
        last = max((at for at in calls if at <= since), default=None)
        inside = sum(since < at < until for at in sure)
        after = "no call before it" if last is None else f"{(since - last) / 60:.1f} minutes after the last call"
        soon += last is not None and since - last <= SOON_S
        missed += inside
        reasons.setdefault(why, []).append(until - since)
        single.append(f"   {n}: in hour {int((since - begin) // 3600) + 1}, {until - since:.0f} s long, {after}; today's ear was sure of its name {inside} times meanwhile: {why}")
    for why, long in reasons.items():
        print(f"   {len(long)} times {why}: {sum(long) / 60:.1f} minutes, the longest {max(long):.0f} s")
    print(f"begun within {SOON_S // 60} minutes after a call: {soon} of {len(found)}; names it was deaf to, by today's ear: {missed}")
    hours = [(n, sum(max(0, min(until, begin + 3600 * (n + 1)) - max(since, begin + 3600 * n)) for since, until, _ in found)) for n in range(int(whole // 3600))]
    if hours:
        n, most = max(hours, key=lambda one: one[1])
        print(f"its worst whole hour: hour {n + 1}, it heard in {60 - most / 60:.1f} of 60 minutes")
    if each:
        print("each by itself, NOT FOR OTHERS from a lamp somebody lives with:", *single, sep="\n")
    return 60 * (1 - lost / whole), soon, missed, len(found)


def test():
    say = lambda at, text: f"{1000 + at}.0 lamp pai-name[7]: pai-name: {text}"
    night = [say(0, "started models=/x"), say(6, "the pair listens beside, silently: x"), say(6, "the board is cool: the pair hears"),
             say(1000, 'pair heard: word="lamp" verdict=yes score=0.950 lamp=quiet own=false to=-'), say(1060, "the pair rests, the ear hears alone: the board is hot"),
             say(1100, "heard its name: score=0.970 began_ms_ago=600"), say(1110, "heard its name: score=0.610 began_ms_ago=600"), say(1360, "the board is cool: the pair hears"),
             say(5000, "the pair is gone, the ear goes on alone: signal: 9; again in 5 s"), say(5010, "the pair listens beside, silently: x"), say(7000, "the pair rests, the ear hears alone: the board is hot"), say(7200, "last minute: steps=750")]
    with contextlib.redirect_stdout(io.StringIO()) as totals:
        rests("\n".join(night))
    assert "in hour" not in totals.getvalue() and "last call" not in totals.getvalue(), "no single line unasked"
    share, soon, missed, times = rests("\n".join(night), each=True)
    assert (soon, missed, times) == (1, 1, 4) and abs(share - 60 * (1 - (6 + 300 + 10 + 200) / 7200)) < 0.01, (share, soon, missed, times)
    late = lambda resting: [say(0, "last minute: steps=750"), say(1, f"pair, last minute: blocks=3000 rests={resting}"), say(300, "the board is cool: the pair hears"), say(3601, "pair, last minute: blocks=3000 rests=false")]
    listening = [line for line in late("false") if "cool" not in line]
    assert rests("\n".join(listening))[0] == 60, "a journal that begins late, with no rest in it"
    share, _, _, times = rests("\n".join(late("true")))
    assert times == 1 and abs(share - 60 * (1 - 300 / 3601)) < 0.01, "a journal that begins in a rest"
    try:
        rests("\n".join(line for line in listening if "pair" not in line.split("pai-name: ")[1]))
    except SystemExit as why:
        assert "NOT ONE LINE" in str(why)
    else:
        raise AssertionError("no line of the new ear isn't an hour heard")
    print("--- TEST RIGHT")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) in (2, 3) and not sys.argv[-1].startswith("-") and sys.argv[1:-1] in ([], ["--each"]):
        with open(sys.argv[-1], errors="replace") as journal:
            rests(journal.read(), each=len(sys.argv) == 3)
    else:
        sys.exit(__doc__)
