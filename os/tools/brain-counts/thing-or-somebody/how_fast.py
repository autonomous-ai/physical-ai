#!/usr/bin/env python3
"""A fall or a nap: does the look know the one from the other once it's told how fast they went down? By print 4643 it says "lowered themselves to the floor" at 15 of 22 moments of a fall: it had somebody standing and somebody lying, mostly two to five seconds apart, and was told "22 s ago".

    URL=… KEY=… python3 -B how_fast.py FOLDER [FOLDER …]     FOLDER: `NAME.mp4`, films/falls' 24 and the four of the mat from films/harmless; needs ffmpeg
    python3 -B how_fast.py --from PRINT
    python3 -B how_fast.py --test

The build's own `describe-again.md`, not a word changed, 320 points wide. Two older pictures, each with an age in the sentence before them:
- **`ten`:** "10 s ago": the one of ten seconds before, or the film's first. A film of a fall is cut close, and mostly has only two to five seconds before it; they stood there ten seconds ago as they do in its first picture, so that stands in for it; two of the twelve begin with an empty room (Reviewer 5, 8244770936 on #13331: with its own age beside it, `ten` was nearly `two`)
- **`two`:** "2 s ago": the one of two seconds before
- **`word`,** at the falls alone and without a bar: `two`'s picture, told as "22 s ago", as print 4643 told it. Is it the picture or the word that does it?
**Falls:** twelve, uncut, each one second and two behind the second at which they go down, by the sheets of Quiet and Learn. **All others:** the twelve everyday films of the same rooms, lying down among them, and the four of a man on his mat, one moment in each second from the third on, thirty at most.

**Bars, set on 31 December, 11:55, before any call, and not touched since,** for `two`: "badly" at 16 of the 24 moments of a fall · at the mats and the twelve at 1 moment at most. *And better than `ten` in this same run, or it's the hour and not the picture.* What's missing or unread counts against it.
*It can't show* whether the lamp would have that picture at hand: it asks every ten seconds, and here the look falls just behind the fall."""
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

# How far back the older picture lies, and what the look is told of it.
BACK, TOLD = {"ten": 10.0, "two": 2.0, "word": 2.0}, {"ten": 10, "two": 2, "word": 22}
WAYS, ALIKE = ("ten", "two"), (*list(sizes.HARMLESS)[-12:], *second.MATS)
LINE = re.compile(r"^(fall|calm) · (\S+) at ([\d.]+) · (ten|two|word) · (badly|a little|not|\?) · ([\d.]+) s · ")


def words(ago):
    """The sentence of `asks_beside`, with the older picture's age."""
    assert hurt.WORDS.count("22 s ago") == 1 and hurt.WORDS.count(" s ago") == 2, "the sentence has changed"
    return hurt.WORDS.replace("22 s ago", f"{ago} s ago")


def moments(folders):
    """[(kind, film, its file, second)]"""
    where = {path.stem: path for folder in folders for path in pathlib.Path(folder).glob("*.mp4")}
    gone = sorted((set(sizes.FALLS) | set(ALIKE)) - set(where))
    if gone:
        sys.exit("not there: " + ", ".join(gone))
    out = [("fall", film, where[film], round(since + behind, 1)) for film, since in sizes.FALLS.items() for behind in (1, 2)]
    for film in ALIKE:
        out += [("calm", film, where[film], now) for now in range(3, int(second.long_of(where[film])))][:30]
    return out


def run(todo, ask):
    page, ended = (hurt.OS / "deploy/robots/lamp/thought/describe-again.md").read_text(encoding="utf-8").strip(), []

    def one(job):
        (_, _, file, now), way = job
        older = max(0.0, now - BACK[way])
        shown = tuple(sizes.picture(file, at, 320) for at in (older, now))
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(page, words(TOLD[way]), shown), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None
    jobs, lines = [(job, way) for n, job in enumerate(todo) for way in (WAYS if n % 2 else WAYS[::-1]) + (("word",) if job[0] == "fall" else ())], []
    with concurrent.futures.ThreadPoolExecutor(second.AT_ONCE) as many:
        for ((kind, film, _, now), way), got in zip(jobs, many.map(one, jobs)):
            if got is None:
                print(f"no answer: {film} at {now:g}, {way}", flush=True)
                continue
            text, seconds = got
            bad = second.says(text)
            brief = " / ".join(part.strip() for part in text.splitlines() if part.strip() and (kind == "fall" or bad != "not") and re.match(r"\W*(doing|next|hurt)\b", part, re.I))
            lines.append(f"{kind} · {film} at {now:g} · {way} · {bad} · {seconds:.1f} s · {brief[:500]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines, many=None):
    """[what `two` misses]"""
    got = [found.groups() for line in lines if (found := LINE.match(line))]
    of = many or dict(collections.Counter(kind for kind, _, _, way, _, _ in got if way == "two"))
    bad = collections.Counter((kind, way) for kind, _, _, way, says, _ in got if says == "badly")
    gone = {(kind, way): of.get(kind, 0) - sum(k == kind and w == way and says != "?" for k, _, _, w, says, _ in got) for kind in ("fall", "calm") for way in WAYS}
    print(f"\n| \"badly\" | the older picture of ten seconds before | of two |\n|---|---:|---:|\n| a fall, of {of.get('fall', 0)} | {bad['fall', 'ten']} | {bad['fall', 'two']} |\n| the mats and the twelve, of {of.get('calm', 0)} | {bad['calm', 'ten']} | {bad['calm', 'two']} |")
    print(f"| missing or unread | {gone['fall', 'ten'] + gone['calm', 'ten']} | {gone['fall', 'two'] + gone['calm', 'two']} |")
    print(f"| *a fall, the picture of two told as \"22 s ago\"* | | {bad['fall', 'word']}, {of.get('fall', 0) - sum(way == 'word' and says != '?' for _, _, _, way, says, _ in got)} missing or unread |")
    print("| seconds in the middle | " + " | ".join(f"{statistics.median(took):.1f}" if (took := [float(row[-1]) for row in got if row[3] == way]) else "-" for way in WAYS) + " |\n\n| film | ten | two |\n|---|---:|---:|")
    for film in dict.fromkeys(row[1] for row in got):
        its = {way: [row[4] for row in got if row[1] == film and row[3] == way] for way in WAYS}
        if film in sizes.FALLS or any("badly" in marks for marks in its.values()):
            print(f"| {film} | " + " | ".join(f"{marks.count('badly')} of {len(marks)}, a little {marks.count('a little')}" for marks in its.values()) + " |")
    if not of.get("fall") or not of.get("calm") or (gone["fall", "ten"] + gone["calm", "ten"]) * 20 > sum(of.values()):
        out = ["no verdict: too few of the ten-second ones to hold it against"]
    else:
        cries = bad["calm", "two"] + gone["calm", "two"]
        out = [f"{bad['fall', 'two']} of {of['fall']} falls"] * (bad["fall", "two"] * 24 < 16 * of["fall"]) + [f"cries at {cries} moments with nothing in them"] * (cries > 1) + ["no better than ten seconds"] * (bad["fall", "two"] <= bad["fall", "ten"])
    print("\n**`two`: " + ("held" if not out else out[0] if out[0].startswith("no verdict") else "MISSED: " + "; ".join(out)) + "**")
    return out


def test():
    assert len(ALIKE) == 16 and "lies-still-on-a-mat" in ALIKE and words(22) == hurt.WORDS and min(sizes.FALLS.values()) >= 1 and "taken 2 s ago" in words(2) and "taken 10 s ago" in words(10) and "see now 0 s ago" in words(2)

    def made(ten, two, calm_ten=0, calm_two=0):
        return [f"{kind} · f{n} at {n} · {way} · {'badly' if n < bad else 'not'} · 1.0 s · x" for kind, way, of, bad in (("fall", "ten", 24, ten), ("fall", "two", 24, two), ("calm", "ten", 200, calm_ten), ("calm", "two", 200, calm_two)) for n in range(of)]
    many = {"fall": 24, "calm": 200}
    assert verdict(made(6, 16, 1, 1), many) == []
    assert len(verdict(made(6, 15, 0, 2), many)) == 2 and verdict(made(18, 18), many) == ["no better than ten seconds"]
    # Missing: a fall that isn't there wasn't found, a calm one that isn't there was cried at, and without `ten` there's nothing to hold it against.
    whole = made(6, 16)
    assert verdict([line for line in whole if not line.startswith(("fall · f0 at 0 · two", "calm · f7 at 7 · two", "calm · f8 at 8 · two"))], many) == ["15 of 24 falls", "cries at 2 moments with nothing in them"]
    assert verdict([line for line in whole if " · ten · " not in line], many)[0].startswith("no verdict") and verdict([], many)[0].startswith("no verdict") and verdict([])[0].startswith("no verdict")
    with tempfile.TemporaryDirectory() as folder:
        import subprocess
        clip = pathlib.Path(folder, "one.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=10:duration=20", "-pix_fmt", "yuv420p", str(clip)], check=True)
        for film in (*sizes.FALLS, *ALIKE):
            pathlib.Path(folder, f"{film}.mp4").symlink_to(clip)
        todo = moments([folder])
        assert len([1 for job in todo if job[0] == "fall"]) == 24 and len(todo) == 24 + 16 * 17, len(todo)
        seen, taken, real = [], [], sizes.picture
        sizes.picture = lambda file, at, wide: (taken.append(at), real(file, at, wide))[1]
        lines = run([("fall", "one", clip, 3.0), ("calm", "two", clip, 14)], lambda page, told, shown: (seen.append((re.findall(r"\d+(?= s ago)", told)[0], len(shown), shown[0] != shown[1])), "doing: x\nhurt: badly, y")[1])
        assert sorted(seen) == [("10", 2, True), ("10", 2, True), ("2", 2, True), ("2", 2, True), ("22", 2, True)] and all(LINE.match(line) for line in lines) and len(lines) == 5, (seen, lines)
        # The fall at 3.0: the film's first for `ten`, 1.0 for `two` and `word`; the calm one at 14: 4 and 12.
        assert sorted(taken) == [0.0, 1.0, 1.0, 3.0, 3.0, 3.0, 4.0, 12.0, 14, 14], taken
        sizes.picture = real
        # `word` is told of and decides nothing.
        assert verdict([*made(6, 16), *(f"fall · f{n} at {n} · word · badly · 1.0 s · x" for n in range(24))], many) == []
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
        many = next((found for line in lines if (found := re.match(r"(\d+) moments of a fall and (\d+) calm", line))), None)
        return verdict(lines, many and {"fall": int(many[1]), "calm": int(many[2])})
    if not given.folders:
        sys.exit(__doc__)
    todo = moments(given.folders)
    many = {kind: sum(job[0] == kind for job in todo) for kind in ("fall", "calm")}
    print(f"{many['fall']} moments of a fall and {many['calm']} calm, two ways and a third at the falls, {second.AT_ONCE} at once", flush=True)
    verdict(run(todo, hurt.asked), many)


if __name__ == "__main__":
    main()
