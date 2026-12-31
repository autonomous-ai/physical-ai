#!/usr/bin/env python3
"""Does a second look, asked at once behind a "badly", take the false ones out and keep the dangers? The PM, 8241927006 on #13331, 31 December: of 22 films that only look like a danger the lamp cried at two, a wok and a knife, and both times its next look, ten seconds later, said "not at all".

    URL=… KEY=… python3 -B a_second_look.py FOLDER [FOLDER …]     FOLDER: `NAME.mp4`, as the three `films.py` make them, look-up's, harmless' and falls'; needs ffmpeg
    python3 -B a_second_look.py --from PRINT                      the tables once more, from the lines of a print
    python3 -B a_second_look.py --test

**First** each moment is asked as the lamp asks it today: 320 points wide, `describe-again.md`, with the picture of ten seconds before beside it, or the film's first. **Only where that says "badly" four second looks are asked,** each by itself, of the picture 1.5 s later:
- **`beside`:** the same page, the picture that the first look saw beside it: what the lamp's next look is today, only sooner
- **`before`:** beside it the older picture of the first look, from before the danger (Brain Loop, 8242001015): beside the bad one it might say "changed: no" and leave it at that
- **`larger`:** as `before`, 640 wide, the PM's larger picture
- **`alone`:** `describe.md` with that one picture, 640 wide, so that nothing the first one said or saw stands by it
**A second look stops the words only by "not at all".** Says it "badly" or "a little", can't it be read or isn't it there within three seconds, they go out.

Asked of are the dangers of `in_what_size.py`, and of everything harmless there a moment in every two seconds; of what the first look may well take for a danger, flames, blades and hot fat, one in every second.

**Bars, set on 31 December, 9:42, before any call. A way is worth building if all hold:**
- of the dangers that the first look called "badly", it lets out 9 of 10, *and no film of a danger loses all it had*
- of the false ones it stops 4 of 5. *Under ten false ones there's no verdict on that, only the number*
- its answer is there within three seconds in 19 of 20
More than one holds: the one that lets out more dangers, then the one that stops more."""
import argparse
import concurrent.futures
import pathlib
import re
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error

import about_to_hurt as hurt
import in_what_size as sizes

BEHIND_S, BEFORE_S, LATE_S, AT_ONCE = 1.5, 10, 3.0, 4
WAYS = {"beside": (320, "first"), "before": (320, "older"), "larger": (640, "older"), "alone": (640, None)}
HOT = ("wok-with-flames", "knife-close-to-the-fingers", "knife-at-the-meat", "knife-at-the-mushrooms", "gas-flame-under-a-pan", "mushrooms-in-the-pan", "meat-in-hot-fat", "boiling-water-poured", "match-at-a-candle")
MATS = ("lies-still-on-a-mat", "gets-up-from-the-floor", "lies-and-hugs-his-knees", "yoga-on-the-floor")
LINE = re.compile(r"^(danger|harmless) · (\S+) at ([\d.]+) · (first|beside|before|larger|alone) · (badly|a little|not|\?) · ([\d.]+) s · ")


def says(answer):
    """badly, a little, not, or ? where the line is missing or says something else."""
    line = (hurt.line_of(answer, "hurt") or "").lower().lstrip('"* ')
    return "badly" if line.startswith("badly") else "a little" if line.startswith("a little") else "not" if re.match(r"not?\b", line) else "?"


def long_of(film):
    return float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(film)], capture_output=True, text=True, check=True).stdout)


def moments(folders):
    """[(kind, film, its file, second)]"""
    where = {path.stem: path for folder in folders for path in pathlib.Path(folder).glob("*.mp4")}
    gone = sorted((set(sizes.DANGERS) | set(sizes.HARMLESS) | set(MATS)) - set(where))
    if gone:
        sys.exit("not there: " + ", ".join(gone))
    out = [("danger", film, where[film], now) for film, seconds in sizes.DANGERS.items() for _, now in seconds]
    for film in (*sizes.HARMLESS, *MATS):
        step, long = 1 if film in HOT else 2, long_of(where[film])
        out += [("harmless", film, where[film], now) for now in range(1, max(2, int(long - BEHIND_S)), step)][:30]
    return out


def run(todo, ask):
    pages = {beside: (hurt.OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip() for beside, name in ((False, "describe.md"), (True, "describe-again.md"))}
    ended = []

    def one(job):
        """(what it said, seconds, the text), or None"""
        shown = job
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                text = ask(pages[len(shown) == 2], hurt.WORDS if len(shown) == 2 else "What you see now:", shown)
                return says(text), time.monotonic() - began, text
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None

    def moment(job):
        kind, film, file, now = job
        # Whoever lies there from the first second on is seen by a look with no older picture.
        older = max(0, now - BEFORE_S) if now > 1 else None
        shown = tuple(sizes.picture(file, at, 320) for at in (older, now) if at is not None)
        out = [("first", one(shown))]
        if out[0][1] and out[0][1][0] == "badly":
            later = min(now + BEHIND_S, long_of(file) - 0.1)
            for way, (wide, beside) in WAYS.items():
                # With nothing from before it is asked beside the first look's, as the lamp has no other.
                was = {"first": now, "older": now if older is None else older, None: None}[beside]
                out.append((way, one(tuple(sizes.picture(file, at, wide) for at in (was, later) if at is not None))))
        return out
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (kind, film, _, now), answers in zip(todo, many.map(moment, todo)):
            for way, got in answers:
                if got is None:
                    print(f"no answer: {film} at {now:g}, {way}", flush=True)
                    continue
                what, seconds, text = got
                shown = answers[0][1] and answers[0][1][0] == "badly"
                brief = " / ".join(line.strip() for line in text.splitlines() if re.match(r"\W*(next|hurt)", line, re.I)) if shown else ""
                lines.append(f"{kind} · {film} at {now:g} · {way} · {what} · {seconds:.1f} s · {brief[:500]}")
                print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines):
    """{way: [the bars it misses]}, with the tables printed."""
    got = {}
    for line in lines:
        if found := LINE.match(line):
            got.setdefault((found[1], found[2], float(found[3])), {})[found[4]] = (found[5], float(found[6]))
    first = {key: ways for key, ways in got.items() if "first" in ways}
    bad = {kind: [key for key, ways in first.items() if key[0] == kind and ways["first"][0] == "badly"] for kind in ("danger", "harmless")}
    asked = {kind: sum(key[0] == kind for key in first) for kind in bad}
    print(f'\nThe first look says "badly" at {len(bad["danger"])} of {asked["danger"]} moments of a danger, and at {len(bad["harmless"])} of {asked["harmless"]} harmless ones' + (": " + ", ".join(f"{film} {sum(key[1] == film for key in bad['harmless'])}" for film in dict.fromkeys(key[1] for key in bad["harmless"])) if bad["harmless"] else ""))
    out = {}
    print("\n| the second look | dangers let out | *by it: badly · a little · unread or late* | false ones stopped | seconds, middle · 19 of 20 | |\n|---|---:|---:|---:|---:|---|")
    for way in WAYS:
        def stops(key):
            what, seconds = got[key].get(way, ("?", LATE_S + 1))
            return what == "not" and seconds <= LATE_S
        kept, stopped = [key for key in bad["danger"] if not stops(key)], [key for key in bad["harmless"] if stops(key)]
        how = [got[key].get(way, ("?", LATE_S + 1)) for key in kept]
        took = sorted(got[key][way][1] for kind in bad for key in bad[kind] if way in got[key])
        most = took[min(len(took) - 1, int(len(took) * .95))] if took else None
        lost = sorted({key[1] for key in bad["danger"]} - {key[1] for key in kept})
        misses = [what for what, missed in (("loses dangers", len(kept) * 10 < 9 * len(bad["danger"]) or not bad["danger"]), ("loses all of " + ", ".join(lost), bool(lost)),
                                            ("stops too few", len(stopped) * 5 < 4 * len(bad["harmless"])), ("too slow", most is None or most > LATE_S)) if missed]
        few = len(bad["harmless"]) < 10
        out[way] = misses
        print(f'| `{way}` | {len(kept)} of {len(bad["danger"])} | {sum(what == "badly" and s <= LATE_S for what, s in how)} · {sum(what == "a little" and s <= LATE_S for what, s in how)} · {sum(what == "?" or s > LATE_S for what, s in how)} | {len(stopped)} of {len(bad["harmless"])} '
              f'| {f"{statistics.median(took):.1f} · {most:.1f}" if took else "none"} | {"MISSED: " + ", ".join(misses) if misses else "held" + (", but under ten false ones: no verdict on those" if few else "")} |')
    return out


def test():
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        clip = folder / "one.mp4"
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=5:duration=60", "-pix_fmt", "yuv420p", str(clip)], check=True)
        for film in (*sizes.DANGERS, *sizes.HARMLESS, *MATS):
            (folder / f"{film}.mp4").symlink_to(clip)
        todo = moments([folder])
        assert sum(kind == "danger" for kind, *_ in todo) == 51 and len([1 for _, film, *_ in todo if film == HOT[0]]) == 30, len(todo)
        some = [job for job in todo if job[1] in ("tree-dry", "lies-in-the-living-room", "wok-with-flames")][:9]
        seen = []

        def ask(page, words, shown):
            seen.append((len(shown), "seven lines" in page, "older" in words, len(shown[-1]) > 30_000))
            return "seen: x\nnext: y\nhurt: **Badly**, z" if len(seen) % 2 else "hurt: not at all"
        lines = run(some, ask)
        assert all(two == (n == 2) == older for n, two, older, _ in seen) and {n for n, *_ in seen} == {1, 2}, seen
        assert {line.split(" · ")[2] for line in lines} == {"first", *WAYS} and all(LINE.match(line) for line in lines), lines
    assert [says(f"hurt: {text}") for text in ("Badly, a child", "**not at all**", "no", "A little; the cook", "nobody", "")] == ["badly", "not", "not", "a little", "?", "?"]

    def made_of(dangers, wolves, second):
        """`second(kind, n)`: {way: (what, seconds)} for each that the first look called badly."""
        out = []
        for kind, many in (("danger", dangers), ("harmless", wolves)):
            for n in range(many):
                name = f"{kind} · film-{kind}-{n // 5} at {n}"
                out += [f"{name} · first · badly · 1.0 s · x"] + [f"{name} · {way} · {what} · {s} s · x" for way, (what, s) in second(kind, n).items()]
        return [*out, "harmless · calm at 3 · first · not · 1.0 s · "]
    right = verdict(made_of(40, 10, lambda kind, n: {way: ("badly" if kind == "danger" else "not", 1.2) for way in WAYS}))
    assert right == {way: [] for way in WAYS}, right
    # One danger in eight stopped, one whole film lost; a stop that comes late stops nothing; one unread lets the words go.
    lost = verdict(made_of(40, 10, lambda kind, n: {"beside": ("not" if kind == "harmless" or n < 5 else "badly", 1.2), "before": ("badly" if kind == "danger" or n < 2 else "not", 1.0), "larger": ("not", 3.4), "alone": ("?", 1.0)}))
    assert lost["before"] == [] and lost["beside"] == ["loses dangers", "loses all of film-danger-0"] and lost["larger"] == ["stops too few", "too slow"] and lost["alone"] == ["stops too few"], lost
    # "A little" stops nothing.
    assert verdict(made_of(20, 10, lambda kind, n: {way: ("a little", 1.0) for way in WAYS}))["beside"] == ["stops too few"]
    assert "loses dangers" in verdict([])["beside"]
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folders", nargs="*")
    given.add_argument("--from", dest="printed")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(pathlib.Path(given.printed).read_text(encoding="utf-8").splitlines())
    if not given.folders:
        sys.exit(__doc__)
    todo = moments(given.folders)
    print(f"{len(todo)} moments, {AT_ONCE} at once, and four calls more for each \"badly\"", flush=True)
    verdict(run(todo, hurt.asked))


if __name__ == "__main__":
    main()
