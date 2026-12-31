#!/usr/bin/env python3
"""Several nights of the pair added up: how many quiet hours are there, and only from eight on, how often did it wake for nothing? Numbers, no word and no time of day.

    python3 nights.py NIGHT.txt...                         each: journalctl -u pai-name -o short-unix --since (there.sh said THERE) --until (back.sh was called)
    python3 nights.py NIGHT.txt... --played PLAYED.txt     PLAYED: a line for each list played meanwhile, "FROM TO", as `date +%s` prints it
    python3 nights.py --test

A second counts as quiet if the new ear surely heard it: the minute's own line is there, says that sound came all through it and none of its answers is missing, it didn't rest, its program ran, and nothing was played, nor in the
minute behind that, nor just before, as the player's clock is another. Below eight quiet hours together no number of wakes is told (the Lead, 31 Dec). The nights may be of two builds, but must be of the same pair: the same NUMBER given to there.sh."""
import contextlib
import io
import sys

import count
import rests

ENOUGH_H, BEHIND_S, BEFORE_S = 8, 60, 5
# A lamp's block of sound is 20 ms long (`Audio`, pai-sound), so 3,000 a minute; with less than this share of them it's no minute heard. A feed of our own with longer blocks is no night, and gives none.
BLOCK_S, SOUND = 0.02, 0.95


def quiet(lines, played):
    """Each second of this night in which it surely heard and nothing was played, and the seconds taken away, by why."""
    first, last = int(lines[0][0]), int(lines[-1][0]) + 1
    known, silent, answers = set(), 0,  [line for line in lines if line[1].startswith("pair heard:")]
    begins = [at for at, text in lines if text.startswith(("started ", "the pair listens beside"))]
    before = None
    for at, text in lines:
        if not text.startswith("pair, last minute:"):
            continue
        fresh = before is None or any(before < begin <= at for begin in begins) or at - before > 75
        since = at - 60 if fresh else before
        said = count.number("answers", text) or 0
        sound = (count.number("blocks", text) or 0) * BLOCK_S >= SOUND * (at - since)
        # What the line says itself holds also where the line of the rest was lost.
        silent += 0 if sound or "rests=true" in text else int(at) - max(first, int(since))
        if sound and "rests=true" not in text and sum(since - 1.5 * fresh < when <= at for when, _ in answers) >= said:
            known.update(range(max(first, int(since)), int(at)))
        before = at
    away = {"without sound, or not all of it": silent, "not known or resting by the minute's line": (last - first) - len(known) - silent}
    for why, spans in (("deaf", [(since, until) for since, until, _ in rests.deaf(lines)]), ("played", [(since - BEFORE_S, until + BEHIND_S) for since, until in played])):
        off = {second for since, until in spans for second in range(max(first, int(since)), min(last, int(until) + 1))} & known
        away[why] = len(off)
        known -= off
    return known, away


def nights(texts, played):
    whole, new, today, lost, seen = 0, [], 0, 0, []
    for n, text in enumerate(texts, 1):
        lines = rests.told(text)
        if not any(line.startswith("pair, last minute:") for _, line in lines):
            sys.exit(f"NOT ONE MINUTE of the new ear in night {n}. That is no hour heard.")
        if any(lines[0][0] < until and since < lines[-1][0] for since, until in seen):
            sys.exit(f"Night {n} lies in the same time as one before it. No hour counts twice.")
        seen.append((lines[0][0], lines[-1][0]))
        known, away = quiet(lines, played)
        whole += len(known)
        found = [one for one in count.hearings([line for line in lines if line[1].startswith("pair heard:")]) if not one[3] and int(one[0]) in known]
        new += [one[1] for one in found]
        today += sum(int(at) in known and (count.number("score", line) or 0) >= 0.9 for at, line in lines if count.TODAYS(line))
        old = [at for at, line in lines if count.TODAYS(line)]
        lost += max(0, sum(int(count.number("heard", line) or 0) for _, line in lines if line.startswith("last minute:")) - len(old))
        print(f"night {n}: {len(known) / 3600:.1f} quiet hours of {(lines[-1][0] - lines[0][0]) / 3600:.1f} in the file; taken away: " + ", ".join(f"{why} {seconds / 60:.0f} minutes" for why, seconds in away.items()))
    hours = whole / 3600
    print(f"together: {hours:.1f} quiet hours of the {ENOUGH_H} it needs")
    if hours < ENOUGH_H:
        print("NO ANSWER YET about false wakes: none is told before there are eight.")
        return hours, None
    print("the new ear took for its name: " + ", ".join(f"{sum(score >= mark for score in new)} from {mark} ({sum(score >= mark for score in new) / hours:.2f} an hour)" for mark in (0.5, 0.6, 0.7)))
    print(f"today's ear, sure of it: {today} ({today / hours:.2f} an hour)" + (f"; {lost} of its lines are missing, so it may be more" if lost else ""))
    print("Whether somebody did call is not in it: that only whoever was in the room can say.")
    return hours, len(new)


def spans(text):
    out = [tuple(float(one) for one in line.split()[:2]) for line in text.splitlines() if line.strip() and not line.startswith("#")]
    if any(len(one) != 2 or not 1e9 < one[0] < one[1] < 1e10 for one in out):
        sys.exit('PLAYED wants "FROM TO" in seconds since 1970 (date +%s), a line for each list, FROM before TO.')
    return out


def test():
    def night(begin, minutes, calls=(), rest=None, lost=None, blocks=3000, rests="false"):
        say = lambda at, text: f"{begin + at:.1f} lamp pai-name[7]: pai-name: {text}"
        out = [say(0, "the pair listens beside, silently: x"), say(0, "the board is cool: the pair hears")]
        for n in range(1, minutes + 1):
            here = [at for at in calls if 60 * (n - 1) < at <= 60 * n]
            out += [say(at, 'pair heard: word="lamp" verdict=yes score=0.950 lamp=quiet own=false to=-') for at in here if at != lost]
            for at, text in ((rest or (0, 0))[0], "the pair rests, the ear hears alone: the board is hot"), ((rest or (0, 0))[1], "the board is cool: the pair hears"):
                if rest and 60 * (n - 1) < at <= 60 * n:
                    out.append(say(at, text))
            out.append(say(60 * n, f"pair, last minute: blocks={blocks} answers={len(here)} rests={rests}"))
        return "\n".join(out)

    def told(*args):
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            got = nights(*args)
        return *got, printed.getvalue()

    base = 1_798_000_000
    one, two = night(base, 180, [1000, 5000]), night(base + 86_400, 360, [2000])
    hours, new, print_1 = told([one], [])
    assert abs(hours - 3) < 0.01 and new is None and "NO ANSWER YET" in print_1 and "took" not in print_1, print_1
    hours, new, _ = told([one, two], [])
    assert abs(hours - 9) < 0.01 and new == 3, "the day between the nights is no hour heard"
    hours, new, _ = told([one, two], [(base + 86_400 + 1900, base + 86_400 + 2100)])
    assert abs(hours - (9 - 266 / 3600)) < 0.01 and new == 2, "what was played counts for nobody"
    hours, new, _ = told([one, night(base + 86_400, 360, [2000], rest=(3000, 3300))], [])
    assert abs(hours - (9 - 301 / 3600)) < 0.01 and new == 3, "a rest is no quiet hour"
    hours, new, _ = told([one, night(base + 86_400, 360, [2000], lost=2000)], [])
    assert abs(hours - (9 - 60 / 3600)) < 0.01 and new == 2, "a minute with a line missing isn't known"
    for deaf in ({"blocks": 0}, {"blocks": 1500}, {"rests": "true"}):
        *got, printed = told([night(base, 540, **deaf)], [])
        assert got == [0, None], f"nine hours of nothing are no quiet hour: {deaf}"
        assert ("not all of it 540 minutes" in printed) == ("blocks" in deaf), printed
    assert told([night(base, 540)], [])[1] == 0, "nine hours heard, and nobody called"
    old = night(base, 540) + f"\n{base + 32_400.5:.1f} lamp pai-name[7]: pai-name: last minute: steps=750 heard=2 stops=0"
    assert "2 of its lines are missing" in told([old], [])[2]
    assert str(base)[:6] not in print_1
    try:
        told([two, two], [])
    except SystemExit as why:
        assert "twice" in str(why)
    else:
        raise AssertionError("the same night twice is one night")
    print("--- TEST RIGHT")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--test"]:
        test()
    else:
        played = []
        if "--played" in args[:-1]:
            at = args.index("--played")
            with open(args[at + 1]) as file:
                played = spans(file.read())
            del args[at : at + 2]
        if not args or any(one.startswith("-") for one in args):
            sys.exit(__doc__)
        texts = []
        for name in args:
            with open(name, errors="replace") as file:
                texts.append(file.read())
        nights(texts, played)
