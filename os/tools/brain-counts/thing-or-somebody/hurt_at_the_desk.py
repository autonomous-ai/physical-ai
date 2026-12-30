#!/usr/bin/env python3
"""How often does the lamp's look cry wolf at a real desk? The witness (`crates/thought/examples/witness.rs`) asks the lamp's own page of a picture every few seconds and tells nobody; since that page has `next` and `hurt`, its file says so, before the lamp calls out for the first time.
On free pictures it said "badly" of none of 677 where nothing was a danger (31 December, `about_to_hurt.py`). By that alone it could still be one look in 230, more than one an hour at one desk, and behind the look no door sorts a false one out.

    python3 -I hurt_at_the_desk.py FILE [FILE ...]      # on the lamp, reads alone; one file for each hour
    python3 -I hurt_at_the_desk.py --test

It prints numbers. The words of a "badly" are printed only where the eyes *said* that there was no face and no body, at each look for ten minutes before and behind it: a face is lost in one look, and on the build of 31 December nobody says anything of bodies at all (Pipeline, 8235783024), so there no word is printed. Of the others it prints the line's number in the file, and
somebody who may read there says whether it was one. Nobody's clock time is printed.

**Bars, set before any hour (Look-up, 31 December):**
- "badly", in stretches: one after the other with no other answer in between, as the lamp calls out at the first, and anew once a look has said no (`Hurt::anew`). It looks a third as often as this, so it's no fewer than the lamp would. **At most one stretch an hour that
  was no danger, over all hours played, and never three in one hour (Reviewer 6); none that goes on where no face has been in view for a minute.** An hour is one of looks: where more than 30 s lie between two, only 30 count
- a `hurt` line in 95 of 100 answers, else the count says nothing
- under 1,000 answers there is no verdict"""
import contextlib
import io
import json
import re
import sys

MOST_APART_MS, GONE_MS, LONG_GONE_MS = 30_000, 60_000, 600_000


def said(text, label):
    found = re.findall(rf"^\W*{label}\W*?:[ *]*(.*)$", text or "", re.I | re.M)
    return found[-1].strip().strip('"* ') if found else None


def looks(lines):
    """[(its line, when, the text, whether the eyes had anybody, whether they said that nobody was there: no face and no body)] of the answers alone."""
    out = []
    for number, line in enumerate(lines, 1):
        try:
            one = json.loads(line)
        except ValueError:
            continue
        text = one.get("text") or ""
        if not text or text.startswith("(") and "seen" not in text.lower():
            continue
        many = [one.get("faces"), one.get("bodies")]
        out.append((number, one["at_ms"], text, None if many == [None, None] else any(many), many == [0, 0]))
    return out


def is_bad(look):
    return bool(re.match(r"\W*badly\b", said(look[2], "hurt") or "", re.I))


def stretches(every):
    """[the looks of each stretch]"""
    out, before = [], False
    for look in every:
        if is_bad(look):
            out.append([]) if not before else None
            out[-1].append(look)
        # One without the line says neither.
        before = is_bad(look) or before and not said(look[2], "hurt")
    return out


def nobody_near(every, at_ms, near_ms):
    """Whether the eyes had nobody at all so near to it. Where they said nothing the whole time, nobody knows."""
    had = [look[3] for look in every if abs(look[1] - at_ms) <= near_ms]
    return True not in had and False in had


def surely_nobody(every, at_ms, near_ms):
    """Whether they said so at each look so near to it."""
    return all(look[4] for look in every if abs(look[1] - at_ms) <= near_ms)


def count(files):
    """{what: its number} over all files, printed as it goes."""
    sums = {"answers": 0, "with the line": 0, "badly": 0, "stretches": 0, "in an empty room": 0, "hours": 0.0, "most in one hour": 0}
    print('| hour | answers | with a `hurt` line | "badly" | stretches | of these with no face in view for a minute |\n|---:|---:|---:|---:|---:|---:|')
    told = []
    for hour, lines in enumerate(files, 1):
        every = looks(lines)
        has = [look for look in every if said(look[2], "hurt")]
        bad = [look for look in has if is_bad(look)]
        apart = stretches(every)
        empty = [one for one in apart if any(nobody_near(every, look[1], GONE_MS) for look in one)]
        took = sum(min(MOST_APART_MS, max(0, new[1] - old[1])) for old, new in zip(every, every[1:])) / 3_600_000
        for key, many in zip(sums, (len(every), len(has), len(bad), len(apart), len(empty), took)):
            sums[key] += many
        sums["most in one hour"] = max(sums["most in one hour"], len(apart))
        print(f"| {hour} | {len(every)} | {len(has)} | {len(bad)} | {len(apart)} | {len(empty)} |")
        for one in apart:
            free = next((look for look in one if surely_nobody(every, look[1], LONG_GONE_MS)), None)
            where = "" if one not in empty else "no face in view for a minute · "
            told.append(f"- hour {hour}, line {one[0][0]}, {len(one)} looks: {where}" + (f"next: {said(free[2], 'next')} · hurt: {said(free[2], 'hurt')}" if free else "somebody may have been in view within ten minutes: to be read there"))
    print("\n" + "\n".join(told or ["No \"badly\" at all."]))
    return sums


def verdict(sums, dangers=0):
    """The word on it; `dangers`: how many of the stretches were one, by whoever read them."""
    if sums["answers"] < 1_000:
        return "no verdict: too few answers"
    if sums["with the line"] * 100 < 95 * sums["answers"]:
        return "no verdict: the line is missing too often"
    return "held" if sums["stretches"] - dangers <= sums["hours"] and sums["most in one hour"] - dangers < 3 and not sums["in an empty room"] else "missed, unless whoever reads them says that they were dangers"


def test():
    def hour(n, bad=(), faces=1, line=True, since=1_000_000, bodies=0, shut_ms=0):
        of = lambda what, at: what(at) if callable(what) else what  # noqa: E731
        return [json.dumps({"at_ms": since + 3_500 * at + shut_ms * (at > n // 2), "faces": of(faces, at), "bodies": of(bodies, at), "text": "seen: Somebody types.\nnext: they go on\n" + (f"hurt: {'**badly**, a child' if at in bad else 'not at all'}" if line else ""), "took_ms": 9}) for at in range(n)]

    def printed(lines):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            sums = count([lines])
        return sums, "a child" in out.getvalue()
    held = count([hour(1_030)])
    assert held["answers"] == 1_030 and held["badly"] == 0 and verdict(held) == "held"
    one = count([hour(1_030, (5, 6, 7))])
    assert (one["badly"], one["stretches"]) == (3, 1) and verdict(one) == "held"
    two = count([hour(1_030, (5, 60))])
    assert two["stretches"] == 2 and verdict(two).startswith("missed") and verdict(two, 1) == "held"
    assert verdict(count([hour(1_030, (5,), faces=0)])).startswith("missed"), "none in an empty room"
    # Yes and no by turns: the lamp calls out anew behind each no.
    assert count([hour(1_030, range(100, 150, 2))])["stretches"] == 25
    # The slide shut for three hours is no hour of looks.
    shut = count([hour(1_030, (5, 60, 200, 400), shut_ms=10_800_000)])
    assert shut["hours"] < 1.1 and verdict(shut).startswith("missed")
    # A face lost for one look, or somebody by their body alone, is no empty room, and no word of theirs is printed. Nor where they left three minutes ago, though the room is empty by then.
    for faces, bodies, empty in ((lambda at: int(at != 5), None, 0), (0, lambda at: int(at % 10 == 0), 0), (None, None, 0), (lambda at: int(at < 5), None, 0)):
        sums, words = printed(hour(1_030, (5,), faces=faces, bodies=bodies))
        assert (sums["in an empty room"], words) == (empty, False)
    left, words = printed(hour(1_030, range(100, 140), faces=lambda at: int(at < 101), bodies=None))
    assert (left["stretches"], left["in an empty room"], words) == (1, 1, False) and verdict(left).startswith("missed")
    assert printed(hour(1_030, (5,), faces=0))[1], "in a free room its words are told"
    # Nobody says anything of bodies: who looks away for ten minutes is there all the same. It counts against the look, and none of its words is printed.
    sums, words = printed(hour(1_030, (5,), faces=0, bodies=None))
    assert (sums["in an empty room"], words) == (1, False)
    assert not printed(hour(1_030, (5,), faces=0, bodies=lambda at: None if at == 90 else 0))[1], "once unsaid is unsaid"
    # Three in one of four hours are few on the average, and too many for whoever sat there then.
    assert verdict(count([hour(1_030, (5, 60, 200)), *[hour(1_030)] * 3])).startswith("missed") and verdict(count([hour(1_030, (5, 60)), *[hour(1_030)] * 3])) == "held"
    assert verdict(count([hour(500)])).startswith("no verdict") and verdict(count([hour(1_100, line=False)])).startswith("no verdict")
    odd = ["{", json.dumps({"at_ms": 1, "text": "(no answer)"}), json.dumps({"at_ms": 2, "text": "(no picture)"}), json.dumps({"at_ms": 3, "text": "seen: x\nhurt: not badly", "faces": None, "bodies": None})]
    assert [look[0] for look in looks(odd)] == [4] and count([odd])["badly"] == 0 and looks(odd)[0][3] is None
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit("usage: hurt_at_the_desk.py FILE [FILE ...]")
    else:
        opened = []
        for path in sys.argv[1:]:
            with open(path, encoding="utf-8", errors="replace") as file:
                opened.append(file.read().splitlines())
        print(f"\n**{verdict(count(opened))}**")
