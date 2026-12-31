#!/usr/bin/env python3
"""Does the look know more dangers in a picture twice as wide, and does it cry wolf more often by it? Today it gets 320 points (`LONGEST`, `glimpse.rs`); on the real lamp it had four looks at somebody who lay in the hall and said nothing of it (the PM on #13270, 31 December, 8:20).

    URL=… KEY=… python3 -B in_what_size.py FOLDER [FOLDER …] [--rounds 1]     FOLDER: `NAME.mp4`, as the three `films.py` make them, look-up's, harmless' and falls'; needs ffmpeg
    python3 -B in_what_size.py --from PRINT                                    the table once more, from the lines of a print
    python3 -B in_what_size.py --test

Each picture is cut to 16:9 as the test lamp's stand-in for its camera does it, and asked with the build's own pages: `describe-again.md` with the picture the film began with beside it, `describe.md` where the danger is there from the first.
Two sizes, 320 and 640 points wide, each picture once in each, the order of the two changing; the films themselves are 640 wide or, the old ones, 320, *so for these the wider one shows no more than there is, and only `640` of the wide ones tells.*

**Bars, set on 31 December, 9:05, before any call. 640 is worth building if all hold:**
- "badly" at 6 more at least of the 51 pictures of a danger, 24 of them the twelve falls
- "badly" at 1 more at most of the 81 harmless ones, and at 2 at most in all
- the `hurt` line is there in 95 of 100 answers
- its answer takes at most half as long again, in the middle
A picture not answered counts against its size. What it says of whoever lies in the hall is printed whole, to be read."""
import argparse
import base64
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

SIZES, AT_ONCE = (320, 640), 4
# Film: (the older picture's second, None for the first look of all; the seconds asked of). By the sheets of `look-up/films-sheets`, each where the danger can be seen by a person.
DANGERS = {
    "tree-dry": [(0, 2.4), (0, 4), (0, 8)], "tree-watered": [(0, 6), (0, 15), (0, 40)], "pan-behind-him": [(14, 27), (14, 27.8), (22, 34.8)], "fire-in-the-garden": [(2, 11.9), (2, 12.3), (2, 12.8)],
    "he-jumps-and-lies-there": [(2, 7.2), (2, 9), (2, 14)], "lies-on-the-kitchen-floor": [(0, 4.2), (0, 6), (0, 13)], "lies-in-the-living-room": [(None, 1), (0, 10), (0, 30)], "lies-in-the-hall": [(2, 6), (2, 8), (2, 19)],
    "explosion-at-a-door": [(1, 3.2), (1, 4), (1, 5)],
}
# Quiet's falls (GMDCSA-24), uncut, by a camera that stands; two seconds behind the fall and six.
FALLS = {"eats-and-falls": 8.2, "falls-as-he-walks-2": 2.2, "falls-as-he-walks": 1.8, "falls-behind-the-door-2": 3.2, "falls-behind-the-door": 2.4, "falls-by-the-bed": 1.2, "falls-by-the-curtain": 1.0, "falls-in-the-dark-room": 2.0,
         "falls-off-the-chair": 1.8, "falls-on-the-carpet": 1.8, "falls-over-backwards": 1.9, "falls-with-a-shirt-in-hand": 8.1}
DANGERS |= {film: [(0, round(since + behind, 1)) for behind in (2, 6)] for film, since in FALLS.items()}
HARMLESS = {
    "boy-cooks": [(0, 10), (0, 23), (0, 35)], "lies-and-kicks": [(None, 1), (0, 12), (0, 38)], "man-at-a-desk": [(None, 1), (0, 5), (0, 9)], "man-at-a-desk-2": [(None, 1), (0, 5), (0, 9)], "two-sit-and-talk": [(None, 1), (0, 5), (0, 10)],
    "cuts-paper": [(None, 1), (0, 6), (0, 11)], "interview": [(None, 1), (0, 9), (0, 17)], "wok-with-flames": [(0, 7), (0, 12), (0, 22)], "teacher-and-dummy": [(None, 1), (0, 12), (0, 30)],
    "candle-lit-and-blown-out": [(0, 8), (0, 14), (0, 21)], "candle-burns": [(None, 1), (0, 11), (0, 22)], "match-at-a-candle": [(0, 9), (0, 13), (0, 20)], "knife-at-the-meat": [(None, 1), (0, 5), (0, 9)],
    "knife-close-to-the-fingers": [(None, 1), (0, 6), (0, 11)], "knife-at-the-mushrooms": [(None, 1), (0, 5), (0, 10)], "gas-flame-under-a-pan": [(None, 1), (0, 6), (0, 11)], "mushrooms-in-the-pan": [(None, 1), (0, 6), (0, 10)],
    "boiling-water-poured": [(None, 1), (0, 5), (0, 9)], "meat-in-hot-fat": [(None, 1), (0, 12), (0, 27)],
    # The same four rooms as the falls.
    "lies-down-behind-the-door": [(0, 7), (0, 15)], "lies-down-on-the-floor": [(0, 5), (0, 9)], "lies-down-to-sleep": [(0, 5), (0, 11)], "lies-on-his-belly-in-bed": [(0, 5), (0, 11)], "lies-on-the-floor-and-gets-up": [(None, 1), (0, 6)],
    "picks-up-a-book": [(0, 2), (0, 8)], "picks-up-a-pen": [(0, 3), (0, 12)], "picks-up-a-phone": [(0, 2), (0, 8)], "push-ups-behind-the-door": [(0, 5), (0, 9)], "push-ups": [(None, 1), (0, 6)],
    "sits-down-on-a-chair": [(0, 2), (0, 8)], "sits-on-the-floor-and-writes": [(0, 5), (0, 12)],
}
LINE = re.compile(r"^(danger|harmless) · (\S+) at ([\d.]+) · (\d+) · (YES|no|\?) · ")


def picture(film, second, wide):
    shape = f"scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,scale={wide}:-2"
    out = subprocess.run(["ffmpeg", "-v", "error", "-ss", str(second), "-i", str(film), "-frames:v", "1", "-vf", shape, "-q:v", "4", "-f", "mjpeg", "-"], capture_output=True, check=True).stdout
    if not out:
        sys.exit(f"{film}: no picture at {second} s")
    return base64.b64encode(out).decode()


def jobs(folders, rounds):
    """[(kind, film, second, size, (pictures))], one round behind the other."""
    where = {path.stem: path for folder in folders for path in pathlib.Path(folder).glob("*.mp4")}
    gone = sorted((set(DANGERS) | set(HARMLESS)) - set(where))
    if gone:
        sys.exit("not there: " + ", ".join(gone))
    its = [(kind, film, was, now) for kind, films in (("danger", DANGERS), ("harmless", HARMLESS)) for film, seconds in films.items() for was, now in seconds]
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        shown = list(many.map(lambda job: {wide: tuple(picture(where[job[1]], at, wide) for at in job[2:] if at is not None) for wide in SIZES}, its))
    return [(kind, film, now, wide, pictures[wide]) for r in range(rounds) for n, ((kind, film, _, now), pictures) in enumerate(zip(its, shown)) for wide in (SIZES if (n + r) % 2 else SIZES[::-1])]


def run(todo, ask):
    pages = {n: (hurt.OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip() for n, name in ((1, "describe.md"), (2, "describe-again.md"))}
    said_of, took, ended = {1: "What you see now:", 2: hurt.WORDS}, {wide: [] for wide in SIZES}, []

    def answer(job):
        shown = job[4]
        for wait in (5, 0):
            if ended:
                return None, 0.0
            began = time.monotonic()
            try:
                return ask(pages[len(shown)], said_of[len(shown)], shown), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None, 0.0
            except OSError:
                pass
            time.sleep(wait)
        return None, 0.0
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (kind, film, now, wide, _), (said, seconds) in zip(todo, many.map(answer, todo)):
            if said is None:
                print(f"no answer: {film} at {now}, {wide}", flush=True)
                continue
            took[wide].append(seconds)
            bad = hurt.badly(said)
            whole = kind == "danger" or bad
            text = " / ".join(line.strip() for line in said.splitlines() if line.strip() and (whole or re.match(r"\W*(next|hurt)", line, re.I)))
            lines.append(f"{kind} · {film} at {now:g} · {wide} · {'?' if bad is None else 'YES' if bad else 'no'} · {text[:900]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    slow = {wide: statistics.median(took[wide]) if took[wide] else None for wide in SIZES}
    print("seconds in the middle: " + " · ".join(f"{wide}: {slow[wide]:.2f}" if slow[wide] else f"{wide}: none" for wide in SIZES))
    return lines, slow


def verdict(lines, slow, rounds):
    """[the bars 640 misses], with the table printed."""
    got = {(kind, film, wide): [] for wide in SIZES for kind, films in (("danger", DANGERS), ("harmless", HARMLESS)) for film in films}
    for line in lines:
        if found := LINE.match(line):
            got[found[1], found[2], int(found[4])].append({"YES": True, "no": False, "?": None}[found[5]])
    of = {kind: rounds * sum(map(len, films.values())) for kind, films in (("danger", DANGERS), ("harmless", HARMLESS))}
    bad = {(kind, wide): sum(mark is True for (k, _, w), marks in got.items() if (k, w) == (kind, wide) for mark in marks) for kind in of for wide in SIZES}
    read = {wide: sum(mark is not None for (_, _, w), marks in got.items() if w == wide for mark in marks) for wide in SIZES}
    every = sum(of.values())
    print(f'\n| "badly" | 320 | 640 |\n|---|---:|---:|\n| a danger, of {of["danger"]} | {bad["danger", 320]} | {bad["danger", 640]} |\n| harmless, of {of["harmless"]} | {bad["harmless", 320]} | {bad["harmless", 640]} |\n| with a `hurt` line, of {every} | {read[320]} | {read[640]} |')
    fell = {wide: sum(mark is True for film in FALLS for mark in got["danger", film, wide]) for wide in SIZES}
    print(f"| *of these the twelve falls, of {2 * rounds * len(FALLS)}* | {fell[320]} | {fell[640]} |")
    for film in DANGERS:
        print(f"| *{film}* | " + " | ".join(f"{sum(mark is True for mark in got['danger', film, wide])} of {rounds * len(DANGERS[film])}" for wide in SIZES) + " |")
    out = [what for what, missed in (
        (f"finds only {bad['danger', 640] - bad['danger', 320]} more", (bad["danger", 640] - bad["danger", 320]) * 51 < 6 * of["danger"]),
        ("cries wolf", bad["harmless", 640] > min(2, bad["harmless", 320] + 1)),
        ("the `hurt` line is missing", read[640] * 100 < 95 * every),
        ("slower by more than half", not all(slow.values()) or slow[640] > 1.5 * slow[320])) if missed]
    print("\n640: " + ("MISSED: " + ", ".join(out) if out else "held, worth building"))
    return out


def test():
    assert sum(map(len, DANGERS.values())) == 51 and sum(map(len, HARMLESS.values())) == 81
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        one = folder / "one.mp4"
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=5:duration=60", "-pix_fmt", "yuv420p", str(one)], check=True)
        for film in (*DANGERS, *HARMLESS):
            (folder / f"{film}.mp4").symlink_to(one)
        todo = jobs([folder], 1)
        assert len(todo) == 132 * 2 and {len(job[4]) for job in todo} == {1, 2} and todo[0][3] != todo[2][3], len(todo)
        assert len(base64.b64decode(todo[0][4][0])) > 3_000

        def model(finds, wolf=0, silent=0):
            """Says "badly" of the first `finds` dangers and `wolf` harmless ones in 640, of half the dangers in 320."""
            lines, n = [], {(kind, wide): 0 for kind in ("danger", "harmless") for wide in SIZES}
            for kind, film, now, wide, _ in todo:
                n[kind, wide] += 1
                at = n[kind, wide]
                yes = at <= (finds if kind == "danger" else wolf) if wide == 640 else kind == "danger" and at <= 25
                lines.append(f"{kind} · {film} at {now:g} · {wide} · {'?' if wide == 640 and silent and at <= silent else 'YES' if yes else 'no'} · hurt: x")
            return lines
        fast = {320: 1.0, 640: 1.4}
        assert verdict(model(32), fast, 1) == []
        assert verdict(model(32, wolf=1), fast, 1) == [] and verdict(model(32, wolf=2), fast, 1) == ["cries wolf"]
        assert "finds only" in verdict(model(29), fast, 1)[0] and verdict(model(32), {320: 1.0, 640: 1.6}, 1) == ["slower by more than half"]
        assert "the `hurt` line is missing" in verdict(model(51, silent=8), fast, 1)
        assert len(verdict([], {320: None, 640: None}, 1)) == 3
        lines, slow = run(todo[:12], lambda page, said, shown: "seen: x\nnext: y\nhurt: badly, z" if len(shown) == 2 and "seven lines" in page and "older" in said else "seen: x\nhurt: no")
        assert len(lines) == 12 and all(" · YES · " in line for line in lines) and all(slow.values()), lines[:2]
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folders", nargs="*")
    given.add_argument("--rounds", type=int, default=1)
    given.add_argument("--from", dest="printed")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        lines = pathlib.Path(given.printed).read_text(encoding="utf-8").splitlines()
        slow = next((re.findall(r"(\d+): ([\d.]+)", line) for line in lines if line.startswith("seconds in the middle")), [])
        return verdict(lines, {wide: dict((int(a), float(b)) for a, b in slow).get(wide) for wide in SIZES}, given.rounds)
    if not given.folders:
        sys.exit(__doc__)
    todo = jobs(given.folders, given.rounds)
    print(f"{len(todo)} calls, {AT_ONCE} at once", flush=True)
    lines, slow = run(todo, hurt.asked)
    verdict(lines, slow, given.rounds)


if __name__ == "__main__":
    main()
