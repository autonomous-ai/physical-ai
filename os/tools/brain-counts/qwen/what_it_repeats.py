#!/usr/bin/env python3
"""24 of 100 thoughts are the same as one of the last ten minutes, 1 of 100 the same as the one right before (29 Dec, print 3354). What brings them back? From the lamp's own record; no model is asked.

    what_it_repeats.py RECORD --from "2026-12-29 08:02" --to "2026-12-29 10:02"     # more than forty minutes, or the last row stays empty
    what_it_repeats.py --test

Prints numbers alone, never a word. What a thought is, and when two are the same, is `what_it_sees.py`'s, beside this. Of each repeated thought its *twin* is the newest one that it is the same as.
**The questions are Reviewer 5's** (8196095801 on #13165): the first form of this named the wrong cause on each of three made-up lamps, as a thing it names stands in the same answer as the thought, and "there are so many" was only what was left over.

| cause | asked of the twin, and of any other thought of those ten minutes: that is chance |
|---|---|
| *it stays with a thing* | had it attended to the same **before** both, as each step began? Lost in thought, `nothing`, is no thing and stands apart |
| *it copies* | do the notes it was sent hold that thought, six of ten of its words? Its own records are never sent back |
| *the same goes in* | was the same "What you saw" sent with both, by the measure of two thoughts? *To the letter it was so in 0.3 of 100 by chance, as it is written anew each time: that could show nothing* |

*A stock of its own* is asked otherwise: is a thought as often the same as one of ten minutes that lie **half an hour earlier**? Both windows are cut to as many thoughts. As many there as near by: it has a stock, and neither the room nor a pause brings it. Hardly any: something in those ten minutes does.
**Set before the run,** over fifty repeats and more: a stock if there are at least three quarters as many far as near. Else one of the three, if it holds for at least half of the repeats and one and a half times as often as chance, the one furthest above chance.
None: **we don't know yet.**
**Its own, or the room's?** (Reviewer 5, 8196546602.) Print 3439 had 15 of 100 the same as one half an hour earlier, 23 near by. Half an hour later it's still the same desk. So the same is asked of ten minutes that lie **two hours** back. Set before that run: at least 12 of 100 there, and it's a stock; under 8, it's the room; between them, neither. It wants four hours and more.
**By how many words** a thought has that say something (Reviewer 5, 8196833593): two of two or three words are soon the same. Set before the run: if thoughts of two or three such words make at least half of the repeats and the longer ones are new in 90 of 100, it isn't that it thinks the same so often but that it says so little.
*It can't say* whether the room had changed: the pictures aren't kept, only what it wrote of them."""
import bisect
import collections
import contextlib
import io
import json
import pathlib
import random
import re
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

BACK, AGAINST, FAR, FARTHER, LONG = (5, 20, 60), (10, 30, 100, None), 30 * 60_000, 120 * 60_000, ((2, 3), (4, 5), (6, 99))
STAYS, COPIES, SAME_IN, STOCK, UNKNOWN = "it stays with a thing", "it copies", "the same goes in", "a stock of its own", "we don't know yet"
CAUSES = (STAYS, COPIES, SAME_IN)
Thought = collections.namedtuple("Thought", "at words plain before notes saw")


def plain(words):
    return " ".join(words.lower().replace('"', "'").split())


def attending(text):
    """As `record.rs` reads it: None goes on with what it had."""
    word, which = re.match(r"([a-z]*)(.*)", plain(text), re.S).groups()
    which = which.lstrip(" ,:-").rstrip(". ")
    return "nothing" if word == "nothing" else (word, which) if word == "person" or word == "thing" and which else None


def thoughts(folder, since, until):
    parts, asked, held = {}, {}, None
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            sent = "\n".join(with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or [])
            notes = re.findall(r'Your notes from your last step: "([^"\n]*)"', sent)
            asked[name] = row["at_ms"], held, sees.bag(notes[-1]) if notes else frozenset(), frozenset(sees.bag(one) for one in re.findall(r'^What you saw [^"\n]*: "([^"\n]*)"', sent, re.M))
        elif what == "answered" and name in asked:
            at, before, notes, saw = asked.pop(name)
            text = with_me.of(row, "words", "text") or ""
            if (row.get("facts") or {}).get("ended") != "whole":
                continue
            held = attending(sees.field(text, "attending")) or held
            words = sees.field(text, "thought")
            if since <= at < until:
                yield Thought(at, sees.bag(words), plain(words), before, notes, saw)


def holds(cause, one, past):
    if cause == STAYS:
        return isinstance(one.before, tuple) and one.before == past.before
    if cause == COPIES:
        return len(past.words & one.notes) >= 0.6 * len(past.words)
    return any(sees.alike(now, then) for now in one.saw for then in past.saw)


def count(found):
    """The repeats: [(how many thoughts back the twin is, {cause: (does it hold, by chance)}, both lost in thought, thoughts in the window)]; and the rest that `tell` prints."""
    times = []
    past, repeats, of, against, far, start = [], [], 0, collections.Counter(), collections.Counter(), 0
    for one in found:
        if len(one.words) < 2:
            continue
        of += 1
        while start < len(past) and one.at - past[start].at > sees.TEN_MIN:
            start += 1
        late = past[start:]
        same = [n for n, before in enumerate(reversed(late), 1) if sees.alike(one.words, before.words)]
        size = next(size for size in LONG if min(len(one.words), 99) <= size[1])
        against[size, "of"] += 1
        against[size, "same"] += bool(same)
        for most in AGAINST:
            against[most] += bool(same) and (most is None or same[0] <= most)
        if same:
            twin = late[-same[0]]
            repeats.append((same[0], {cause: (holds(cause, one, twin), sum(holds(cause, one, before) for before in late) / len(late)) for cause in CAUSES}, one.before == twin.before == "nothing", len(late)))
        for back in (FAR, FARTHER):
            if past and one.at - past[0].at >= back + sees.TEN_MIN:
                there = past[bisect.bisect_left(times, one.at - back - sees.TEN_MIN):bisect.bisect_right(times, one.at - back)]
                many = min(len(there), len(late))
                if many >= 20:
                    far[back, "of"] += 1
                    far[back, "near"] += any(sees.alike(one.words, before.words) for before in late[-many:])
                    far[back, "far"] += any(sees.alike(one.words, before.words) for before in there[-many:])
        past.append(one)
        times.append(one.at)
    return repeats, of, against, far


def tell(repeats, of, against, far):
    n = len(repeats)
    print(f"{n} of {of} thoughts are the same as one of the last ten minutes\n")
    if not n:
        return None
    print("| of 100 repeats | the twin | any thought of those ten minutes | times chance |\n|---|---:|---:|---:|")
    leads = []
    for cause in CAUSES:
        its, chance = (100 * sum(row[1][cause][part] for row in repeats) / n for part in (0, 1))
        times = its / chance if chance else float("inf") if its else 0.0
        print(f"| {cause} | {its:.0f} | {chance:.1f} | {times:.1f} |")
        if its >= 50 and times >= 1.5:
            leads.append((times, its, cause))
    print(f"| *lost in thought, both times* | {100 * sum(row[2] for row in repeats) / n:.0f} | | |")
    print("\n| how many thoughts back the twin is | repeats |\n|---|---:|")
    edges = (0, *BACK, None)
    for low, high in zip(edges, edges[1:]):
        print(f"| {low + 1} to {high} | " if high else f"| more than {low} | ", sum(low < row[0] and (high is None or row[0] <= high) for row in repeats), " |", sep="")
    print(f"\nIn the middle there were {sorted(row[3] for row in repeats)[n // 2]} thoughts in those ten minutes.\n\n| held against the last | the same | new, of 100 |\n|---|---:|---:|")
    for most in AGAINST:
        print(f"| {most or 'ten minutes'} | {against[most]} of {of} | {100 * (of - against[most]) / of:.0f} |")
    print("\n| a thought of so many words that say something | thoughts | the same as one of the last ten minutes | new, of 100 |\n|---|---:|---:|---:|")
    for size in LONG:
        many, same = against[size, "of"], against[size, "same"]
        if many:
            print(f"| {size[0]} {'and more' if size[1] == 99 else f'or {size[1]}'} | {many} | {same} | {100 * (many - same) / many:.0f} |")
    longer = [sum(against[size, what] for size in LONG[1:]) for what in ("of", "same")]
    if n >= 50 and longer[0] >= 50:
        print(f"\n- short ones: **{'it says so little' if 2 * against[LONG[0], 'same'] >= n and 10 * longer[1] <= longer[0] else 'no cause by this bar'}**")
    print("\n| held against as many thoughts of ten minutes that lie | thoughts | the same as one there | as one near by |\n|---|---:|---:|---:|")
    for back, name in ((FAR, "half an hour back"), (FARTHER, "two hours back")):
        many = far[back, "of"]
        if many:
            print(f"| {name} | {many} | {far[back, 'far']}, {100 * far[back, 'far'] / many:.0f} of 100 | {far[back, 'near']}, {100 * far[back, 'near'] / many:.0f} of 100 |")
    if far[FARTHER, "of"] >= 200:
        share = 100 * far[FARTHER, "far"] / far[FARTHER, "of"]
        print(f"\n- two hours back: **{'a stock of its own' if share >= 12 else 'the room' if share < 8 else 'neither'}**")
    stock = far[FAR, "near"] >= 20 and far[FAR, "far"] >= 0.75 * far[FAR, "near"]
    lead = STOCK if stock else max(leads)[2] if leads else UNKNOWN
    if far[FAR, "near"] < 20:
        print("*Too few for the stock.*")
    print("\n- " + ("fewer than fifty: too few to say" if n < 50 else f"**{lead}**"))
    return None if n < 50 else lead


def test():
    def day(steps):
        """Steps of (thought, attending, notes sent, what it saw), 5 s apart."""
        rows = []
        for n, (words, on, notes, saw) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n * 5_000}
            sent = f'Your notes from your last step: "{notes}"\nWhat you saw 3 s ago: "{saw}"\nWhat now?'
            rows += [{**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": sent}]}},
                     {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: x\nthought: {words}\nattending: {on}\nactions: none"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(thoughts(folder, 0, 10**13))

    word = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    new = lambda n, kind="w": f"{kind}{word(n)}q {kind}{word(n)}w {kind}{word(n)}e {kind}{word(n)}r"  # noqa: E731
    many = range(1_000)
    # Reviewer 5's three lamps. Forty favourites, each with a thing of its own, come back each fourth time.
    picks = random.Random(7).choices(range(40), k=len(many))
    favourite = lambda n: new(picks[n], "f") if n % 4 == 0 else new(n)  # noqa: E731
    assert tell(*day([(favourite(n), f"thing, {favourite(n)[:5]}", "nothing", new(n, "s")) for n in many])) == STOCK
    # One and the same scene for three minutes, and what one can think of it.
    scene = lambda n: new(n // 36 * 100 + n % 12, "c") if n % 3 == 0 else new(n)  # noqa: E731
    assert tell(*day([(scene(n), "still", "nothing", new(n // 36, "s")) for n in many])) == SAME_IN
    # From its notes, in other words around it.
    back = [(new(n - 8) if n % 3 == 0 and n > 8 else new(n), "still", f"well, {new(n - 8)} so be it" if n % 3 == 0 and n > 8 else "nothing", new(n, "s")) for n in many]
    assert tell(*day(back)) == COPIES
    # It stays with a thing for four minutes, and has the same thoughts of it.
    stays = [(new(n // 48 * 100 + n % 12, "c") if n % 3 == 0 else new(n), f"thing, {word(n // 48)}cup.", "nothing", new(n, "s")) for n in many]
    assert tell(*day(stays)) == STAYS
    # Half of them two everyday words, the others long and its own.
    few, picks = ("nice cup", "quiet room", "they type", "red cup", "grey sky", "good chair"), random.Random(9).choices(range(6), k=len(many))
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(*day([(few[picks[n]] if n % 2 else new(n), "still", "nothing", new(n, "s")) for n in many]))
        tell(*day([(new(picks[n], "f") if n % 2 else new(n), "still", "nothing", new(n, "s")) for n in many]))
    assert re.findall(r"short ones: \*\*([^*]*)", out.getvalue()) == ["it says so little", "no cause by this bar"], out.getvalue()
    # Two hours back: favourites are there all day; what one thinks of a desk goes with the desk, which another takes the place of each hour.
    long, picks = range(1_800), random.Random(8).choices(range(40), k=1_800)
    for lamp, says in ((lambda n: new(picks[n], "f"), "- two hours back: **a stock"), (lambda n: new(n // 720 * 100 + picks[n], "f"), "- two hours back: **the room")):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            tell(*day([(lamp(n) if n % 4 == 0 else new(n), "still", "nothing", new(n, "s")) for n in long]))
        assert says in out.getvalue(), out.getvalue()
    # The same come back in ten minutes and nothing of this brings them; and lost in thought is no thing.
    none = [(new(n - 40) if n % 3 == 0 and n > 40 else new(n), "Nothing.", "nothing", new(n, "s")) for n in many]
    assert tell(*day(none)) == UNKNOWN
    assert attending("Still.") is None and attending("thing: the mug") == attending("Thing, the mug.") == ("thing", "the mug") and attending("nothing") == "nothing" and attending("thing") is None
    # What the step before had said is what it attended to as this one began.
    repeats = day([("a red cup", "thing, the mug", "", "a"), ("a grey sky", "still", "", "b"), ("a red cup", "nothing", "", "c")])[0]
    assert [(row[0], row[1][STAYS][0]) for row in repeats] == [(2, False)]
    assert tell(*day([])) is None
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(thoughts(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"))))
