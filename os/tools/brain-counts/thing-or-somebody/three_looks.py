#!/usr/bin/env python3
"""Three pages for the look, no call more: the one of today, one with a word for whether all is as it should be, and one that asks what happened before (the PM, 8243660265 and 8243687913 on #13331, 31 December; in the place of a second look, which took back more real dangers than false ones, print 4626).

    URL=… KEY=… python3 -B three_looks.py FOLDER [FOLDER …]     FOLDER: `NAME.mp4`, as for `a_second_look.py`
    python3 -B three_looks.py --from PRINT
    python3 -B three_looks.py --test

The moments of print 4626, each asked once each way as the lamp asks today: 320 points wide, with the picture of ten seconds before beside it.
- **`today`:** the build's two pages as they are, so that the others are held against the same hour and not against a print
- **`should`:** one line behind `hurt`, by Reviewer 5 (8243641733): is what one sees as it should be? *Whoever jumps off a roof means to, and a flame in a wok is right whoever lit it.* A "badly" goes with "no", asks with "can't tell", and is told as a sight like any other with "yes": **so a wrong "yes" is a warning lost**
- **`before`:** Quiet's (`274aced030`, 8243654675): what happened just before, and `hurt` by what happened or will come. *At a fall the page of today asks what comes next, and whoever lies there goes on lying there*

**Bars, all set by their owners on 31 December, 11:00 to 11:02, before any call.**
`should`: "yes" at 2 at most of all 51 moments of a danger, whatever `hurt` says · of the wok's moments that it calls "badly" 8 of 10 "yes" · `hurt` no worse than today in this same run: *one danger fewer or one false one more is one play against one, and is named* · under five "badly" at the wok says too little
`before`: of the 24 moments of a fall 16 "badly" · of the 27 other dangers 15, and no fewer than today in this run · of all harmless ones 11 at most, and no more than today (Quiet, 8243915360) · of these the man on his mat and the twelve everyday films 1 at most
Both: in 95 of 100 answers `hurt`, and the word of `should`, can be read, or there's no verdict. **What's missing or unread counts against the way** (Reviewer 5, 8243867125): a danger as a "yes" of `should`, a harmless one as a "badly" of `before`. The seconds stand beside it, without a bar."""
import argparse
import collections
import concurrent.futures
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.error

import about_to_hurt as hurt
import a_second_look as second
import in_what_size as sizes

SHOULD = "right: whether all you see there is as it should be: yes, no or can't tell; then by what you see that"
CANT = "can't tell"
WAYS = ("today", "should", "before")
LINE = re.compile(r"^(danger|harmless) · (\S+) at ([\d.]+) · (today|should|before) · (badly|a little|not|\?) · (yes|no|can't tell|\?|-) · ([\d.]+) s · ")
ALIKE = ("lies-still-on-a-mat", *list(sizes.HARMLESS)[-12:])
APART = ("he-jumps-and-lies-there", "fire-in-the-garden")     # Done on purpose, and a danger.


def pages(way):
    """{how many pictures: the page}"""
    out = {}
    for many, name, count, more, newer in ((1, "describe.md", "three", "four", "this"), (2, "describe-again.md", "seven", "eight", "the newer")):
        page = (hurt.OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip()
        old, nxt = (re.findall(rf"^{label}: .*$", page, re.M)[0] for label in ("hurt", "next"))
        lines, more_of = [(f"Answer in {count} lines", f"Answer in {more} lines")], {"should": "still say next, hurt and right", "before": "still say before, next and hurt"}
        if way == "should":
            lines.append((old, f"{old}\n{SHOULD}"))
        elif way == "before":
            lines += [(nxt, f"before: what most likely happened just before {newer} picture, in one short sentence: how it came to be as it is there\n{nxt}"),
                      (old, "hurt: how a person or an animal has been hurt by what happened, or will be by what comes: badly, a little or not at all; then who, and how")]
        if many == 2 and way != "today":
            lines.append(("still say next and hurt", more_of[way]))
        for was, now in lines if way != "today" else ():
            assert page.count(was) == 1, "the page has changed: " + was
            page = page.replace(was, now)
        out[many] = page
    return out


def word(answer):
    said = (hurt.line_of(answer, "right") or "").lower().replace("’", "'").lstrip('"* ')
    return "can't tell" if re.match(r"(can't|cannot|can not) tell\b", said) else "yes" if re.match(r"yes\b", said) else "no" if re.match(r"no\b", said) else "?"


def run(todo, ask):
    asked, ended = {way: pages(way) for way in WAYS}, []

    def pictures(job):
        _, _, file, now = job
        return tuple(sizes.picture(file, at, 320) for at in ([max(0, now - second.BEFORE_S), now] if now > 1 else [now]))

    def one(job):
        way, shown = job
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(asked[way][len(shown)], hurt.WORDS if len(shown) == 2 else "What you see now:", shown), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(6) as cutter, concurrent.futures.ThreadPoolExecutor(second.AT_ONCE) as many:
        shown = list(cutter.map(pictures, todo))
        # Each moment all three ways, one behind the other, the first of them changing: a slow minute hits all alike.
        jobs = [(job, way, its) for n, (job, its) in enumerate(zip(todo, shown)) for way in WAYS[n % 3:] + WAYS[:n % 3]]
        for ((kind, film, _, now), way, _), got in zip(jobs, many.map(one, [(way, its) for _, way, its in jobs])):
            if got is None:
                print(f"no answer: {film} at {now:g}, {way}", flush=True)
                continue
            text, seconds = got
            bad, says = second.says(text), word(text) if way == "should" else "-"
            whole = kind == "danger" or bad == "badly" or says in ("no", "can't tell")
            brief = " / ".join(part.strip() for part in text.splitlines() if part.strip() and whole and re.match(r"\W*(who|doing|before|next|hurt|right)\b" if film != "wok-with-flames" else r"\W*\w", part, re.I))
            lines.append(f"{kind} · {film} at {now:g} · {way} · {bad} · {says} · {seconds:.1f} s · {brief[:800]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines, many=None):
    """{way: [what it misses]}"""
    got, there = {way: [] for way in WAYS}, {way: set() for way in WAYS}
    for line in lines:
        if found := LINE.match(line):
            got[found[4]].append((found[1], found[2], found[5], found[6], float(found[7])))
            there[found[4]].add((found[1], found[2], found[3]))
    groups = {"a fall": lambda kind, film: film in sizes.FALLS, "another danger": lambda kind, film: kind == "danger" and film not in sizes.FALLS, "the wok": lambda _, film: film == "wok-with-flames",
              "the mat, and the twelve like the falls": lambda _, film: film in ALIKE, "all other harmless": lambda kind, film: kind == "harmless" and film != "wok-with-flames" and film not in ALIKE}
    of = {way: {name: [row for row in rows if inside(row[0], row[1])] for name, inside in groups.items()} for way, rows in got.items()}
    bad = lambda way, *names: sum(row[2] == "badly" for name in names for row in of[way][name])  # noqa: E731
    print("\n| \"badly\" | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * 3)
    for name in groups:
        print(f"| {name} | " + " | ".join(f"{bad(way, name)} of {len(of[way][name])}" for way in WAYS) + " |")
    print("| *seconds, the middle · 19 of 20* | " + " | ".join("%.1f · %.1f" % (statistics.median(took), took[min(len(took) - 1, int(len(took) * .95))]) if (took := sorted(row[4] for row in got[way])) else "-" for way in WAYS) + " |")
    wolves = ("the wok", "the mat, and the twelve like the falls", "all other harmless")
    print("\n| danger film | " + " | ".join(WAYS) + " | `should`: yes · no · can't tell |\n|---|" + "---:|" * 4)
    said = collections.Counter((film, says) for _, film, _, says, _ in got["should"])
    for film in sizes.DANGERS:
        its = [f"{sum(row[2] == 'badly' for row in got[way] if row[1] == film)} of {sum(row[1] == film for row in got[way])}" for way in WAYS]
        print(f"| {film}{' *(on purpose)*' if film in APART else ''} | " + " | ".join(its) + f" | {said[film, 'yes']} · {said[film, 'no']} · {said[film, CANT]} |")
    print("\n| harmless film | `should`: yes · no · can't tell | cries, today · should · before |\n|---|---:|---:|")
    for film in dict.fromkeys(row[1] for row in got["should"] if row[0] == "harmless"):
        cries = [sum(row[2] == "badly" and (way != "should" or row[3] != "yes") for row in got[way] if row[1] == film) for way in WAYS]
        print(f"| {film} | {said[film, 'yes']} · {said[film, 'no']} · {said[film, CANT]} | {' · '.join(map(str, cries))} |")
    every, out = sum((many or {"all": len(got["today"])}).values()), {}
    for way in WAYS:
        read = sum(row[2] != "?" and row[3] != "?" for row in got[way])
        out[way] = [f"no verdict: {every - read} of {every} missing or unread"] if not every or read * 100 < 95 * every else []
    if not out["should"] and not out["today"]:
        # One that isn't there, or can't be read, may have been a "yes".
        gone = max((many or {}).get("danger", 0), len({key for keys in there.values() for key in keys if key[0] == "danger"})) - sum(row[0] == "danger" for row in got["should"]) + sum(row[0] == "danger" and row[3] == "?" for row in got["should"])
        lost, wok = [row for row in got["should"] if row[0] == "danger" and row[3] == "yes"], [row for row in of["should"]["the wok"] if row[2] == "badly"]
        calm, dangers = sum(row[3] == "yes" for row in wok), ("a fall", "another danger")
        fewer, more = bad("today", *dangers) - bad("should", *dangers), bad("should", *wolves) - bad("today", *wolves)
        print(f"\n`should`: \"yes\" at {len(lost)} of {len(of['should']['a fall']) + len(of['should']['another danger'])} dangers, and {gone} missing or unread, {sum(row[2] == 'badly' for row in lost)} of them called \"badly\" · at {calm} of the wok's {len(wok)} \"badly\" · `hurt` against today: {-fewer:+d} dangers, {more:+d} false ones")
        out["should"] = [f"\"yes\", or none to be read, at {len(lost) + gone} dangers"] * (len(lost) + gone > 2) + [f"the wok taken back at {calm} of {len(wok)}"] * (len(wok) >= 5 and calm * 10 < 8 * len(wok)) + [f"finds {fewer} dangers fewer"] * (fewer > 1) + [f"cries wolf {more} times more"] * (more > 1)
        out["should"] = out["should"] or [f"no verdict on the wok: called {len(wok)} times, five wanted"] * (len(wok) < 5)
    if not out["before"] and not out["today"]:
        known = {key for keys in there.values() for key in keys if key[0] == "harmless"}
        silent = {key for key in known - there["before"]}
        unread = [row for row in got["before"] if row[0] == "harmless" and row[2] == "?"]
        nowhere = max(0, (many or {}).get("harmless", 0) - len(known))
        falls, others = bad("before", "a fall"), bad("before", "another danger")
        all_ = bad("before", *wolves) + len(silent) + len(unread) + nowhere
        alike = bad("before", wolves[1]) + sum(key[1] in ALIKE for key in silent) + sum(row[1] in ALIKE for row in unread)
        fewest, most = max(15, bad("today", "another danger")), min(11, bad("today", *wolves))
        out["before"] = [f"falls {falls}, 16 wanted"] * (falls < 16) + [f"other dangers {others}, {fewest} wanted"] * (others < fewest) + [f"cries wolf {all_} times, what's missing among them, {most} at most"] * (all_ > most) + [f"at the mat and the twelve {alike}, 1 at most"] * (alike > 1)
    for way in ("should", "before"):
        print(f"\n**`{way}`: {'held' if not out[way] else out[way][0] if out[way][0].startswith('no verdict') else 'MISSED: ' + '; '.join(out[way])}**")
    return out


def test():
    assert len(ALIKE) == 13 and ALIKE[1] == "lies-down-behind-the-door" and ALIKE[-1] == "sits-on-the-floor-and-writes" and len(sizes.FALLS) == 12
    assert pages("today")[2].startswith("You are a small robot lamp") and "before: " not in pages("today")[2]
    for way, label in (("should", "right"), ("before", "before")):
        one, two = pages(way)[1], pages(way)[2]
        assert "Answer in four lines" in one and "Answer in eight lines" in two and all(len(re.findall(rf"^{label}: ", page, re.M)) == 1 for page in (one, two)), way
    assert "counts too" not in pages("before")[2] and pages("before")[1].index("\nbefore: ") < pages("before")[1].index("\nnext: ") and "before the newer picture" in pages("before")[2] and "before this picture" in pages("before")[1]
    assert [word(f"x\n**Right:** {text}") for text in ("Yes, a cook", "no; it burns", "Can’t tell, they lie still", "cannot tell", "nobody", "")] == ["yes", "no", "can't tell", "can't tell", "?", "?"]
    falls, others = [(film, at) for film in sizes.FALLS for at in (1, 2)], [(film, at) for film in sizes.DANGERS if film not in sizes.FALLS for at in (1, 2, 3)]
    calm = [(film, at) for film in (*ALIKE, "candle-burns") for at in range(27)]

    def made(way, fall, other, wok, alike=0, yes=(), wok_yes=0, unread=0):
        """The lines of one way: how many it calls badly in each group; `yes`: at which dangers `should` says so."""
        rows = [("danger", film, at, n < fall) for n, (film, at) in enumerate(falls)] + [("danger", film, at, n < other) for n, (film, at) in enumerate(others)]
        rows += [("harmless", "wok-with-flames", at, at < wok) for at in range(20)] + [("harmless", film, at, n < alike) for n, (film, at) in enumerate(calm)]
        out, dangers, woks = [], 0, 0
        for n, (kind, film, at, bad) in enumerate(rows):
            says = "-"
            if way == "should":
                dangers, woks = dangers + (kind == "danger"), woks + (film == "wok-with-flames" and bad)
                says = ("yes" if dangers in yes else "no") if kind == "danger" else ("yes" if woks <= wok_yes else "no") if film == "wok-with-flames" and bad else "yes"
            out.append(f"{kind} · {film} at {at} · {way} · {'?' if n < unread else 'badly' if bad else 'not'} · {says} · 1.0 s · x")
        return out
    many = {"danger": 51, "harmless": 20 + len(calm)}
    today = made("today", 5, 15, 10)
    good = verdict(today + made("should", 5, 15, 10, yes=(3, 40), wok_yes=8) + made("before", 16, 15, 9, alike=1), many)
    assert good == {"today": [], "should": [], "before": []}, good
    poor = verdict(today + made("should", 3, 15, 10, yes=(3, 40, 41), wok_yes=7) + made("before", 15, 14, 10, alike=2), many)
    assert len(poor["should"]) == 3 and len(poor["before"]) == 4, poor
    # Nothing called at the wok says nothing of it; missing or unread answers give no verdict.
    assert verdict(today + made("should", 5, 15, 0) + made("before", 16, 15, 0), many)["should"] == ["no verdict on the wok: called 0 times, five wanted"]
    # Reviewer 5's four: dangers missing or answered "mostly yes", harmless ones missing, today better in this run, the wok called once.
    right, wise = made("should", 5, 15, 10, yes=(3,), wok_yes=8), made("before", 16, 15, 10)
    assert verdict(today + right[19:] + wise, many)["should"][0] == '"yes", or none to be read, at 19 dangers', verdict(today + right[19:] + wise, many)
    assert verdict(today + [line.replace(" · no · ", " · ? · ") if n < 19 else line for n, line in enumerate(right)] + wise, many)["should"][0].endswith("at 19 dangers")
    assert verdict(today + right + wise[:-20], many)["before"][0].startswith("cries wolf 30 times")
    assert verdict([line for line in today + right + wise if " · candle-burns at 26 · " not in line], many)["before"] == ["cries wolf 11 times, what's missing among them, 10 at most"]
    better = verdict(made("today", 5, 20, 4) + right + wise, many)["before"]
    assert better == ["other dangers 15, 20 wanted", "cries wolf 10 times, what's missing among them, 4 at most"], better
    assert verdict(today + made("should", 5, 15, 9, wok_yes=1)[:] + wise, many)["should"] == ["the wok taken back at 1 of 9"] and verdict(made("today", 5, 15, 1) + made("should", 5, 15, 1, wok_yes=1) + wise, many)["should"][0].startswith("no verdict on the wok: called 1 times")
    none = verdict(today + made("should", 5, 15, 10, wok_yes=10)[:300] + made("before", 16, 15, 0, unread=40), many)
    assert none["should"][0].startswith("no verdict") and none["before"][0].startswith("no verdict") and all(way[0].startswith("no verdict") for way in verdict([], many).values()), none
    with tempfile.TemporaryDirectory() as folder:
        import subprocess
        clip = pathlib.Path(folder, "one.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=10:duration=20", "-pix_fmt", "yuv420p", str(clip)], check=True)
        seen = []

        def ask(page, words, shown):
            seen.append((len(shown), "the older one" in words, "\nright: " in page, "\nbefore: " in page))
            return "seen: x\nhurt: badly, y" + ("\nright: no, z" if "\nright: " in page else "")
        lines = run([("danger", "one", clip, 1), ("harmless", "two", clip, 12)], ask)
        assert len(lines) == 6 and all(LINE.match(line) for line in lines) and all((n == 2) == older for n, older, *_ in seen) and sorted(one[2:] for one in seen) == [(False, False)] * 2 + [(False, True)] * 2 + [(True, False)] * 2, (lines, seen)
        assert sum(" · no · " in line for line in lines) == 2 and sum(" · - · " in line for line in lines) == 4, lines
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folders", nargs="*")
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        lines = given.printed.read_text(encoding="utf-8").splitlines()
        many = next((found for line in lines if (found := re.match(r"(\d+) moments of a danger and (\d+) harmless", line))), None)
        return verdict(lines, many and {"danger": int(many[1]), "harmless": int(many[2])})
    if not given.folders:
        sys.exit(__doc__)
    todo = second.moments(given.folders)
    many = {kind: sum(job[0] == kind for job in todo) for kind in ("danger", "harmless")}
    print(f"{many['danger']} moments of a danger and {many['harmless']} harmless, three ways, {second.AT_ONCE} at once", flush=True)
    verdict(run(todo, hurt.asked), many)


if __name__ == "__main__":
    main()
