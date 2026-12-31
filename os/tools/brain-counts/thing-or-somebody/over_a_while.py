#!/usr/bin/env python3
"""A thing that moved, a screen, what somebody at the desk does: nobody waits for the lamp to take that up. Can one look over the pictures of a while take the place of three, and name all that they name? 319 looks an hour (the PM, 31 December,
#13331, 8248665660).

    URL=… KEY=… python3 -B over_a_while.py        some 740 calls of our Qwen, four at a time; needs ffmpeg and sips, fetches free pictures
    python3 -B over_a_while.py --from PRINT
    python3 -B over_a_while.py --test

Four pictures of one place, each with a grain of its own, and what happens between them is known, as it's drawn into them: a red box comes, goes, comes and goes, is moved; a screen lights up; somebody passes or stays (six pairs of films).
Forty places with nobody in them, twenty desks and twenty elsewhere (`anywhere.json`), each in two ways, and the six pairs in two.
- **three:** as the lamp looks today, `describe-again.md`: each picture beside the one last written down
- **each:** all four in one ask, `a_while.md`, gone through one after the other: the look's four short lines for each picture beside the one before it, so that what somebody did in between stands there too (Stage, 8248902227)
Written as one story, a line for each thing, is Reviewer 6's `one_look_for_a_while.py`.
Each is asked twice.

**Bar, set on 31 December, 15:20, before any call: zero loss.** What the three looks name both times and the one ask doesn't, both times, is lost, as the lamp asks once (Reviewer 6, 8248980244); none may be. And nothing made up: where nothing happens it finds nothing both times that the three don't. The other way round stands beside it, as a
measure of chance; it excuses nothing. Over 1 of 100 answers missing or unread, no verdict; and none where the three looks themselves name less than half of what happened, for any kind."""
import argparse
import collections
import concurrent.futures
import json
import pathlib
import random
import re
import statistics
import subprocess
import tempfile
import time
import urllib.error

import about_to_hurt as hurt
import apart
import in_fields

WIDE, HIGH, AT_ONCE = 800, 450, 4
WAYS = ("three", "each")
RIGHT = 590
AGO = (45, 30, 15, 0)
ONE = "Four pictures of the same place, the oldest first. The one you last wrote down was taken {} s ago, the next one {} s ago, the next {} s ago, and the one you see now {} s ago."
# What stands in each of the four: a box at the left, at the right or none; a screen at the right that is dark or lit, or none.
KINDS = {
    "nothing": ((None, None),) * 4,
    "comes": ((None, None), ("left", None), ("left", None), ("left", None)),
    "comes last": ((None, None), (None, None), (None, None), ("left", None)),
    "goes": (("left", None), ("left", None), (None, None), (None, None)),
    "comes and goes": ((None, None), ("left", None), (None, None), (None, None)),
    "is moved": (("left", None), ("left", None), ("right", None), ("right", None)),
    "comes, a screen is lit": ((None, "dark"), ("left", "dark"), ("left", "lit"), ("left", "lit")),
    "comes, goes, a screen is lit": ((None, "dark"), ("left", "dark"), (None, "dark"), (None, "lit")),
}
PEOPLE = {"somebody passes": ("without", "with", "without", "without"), "somebody comes": ("without", "without", "with", "with")}
BOX, SCREEN = r"\b(red|box|gift|package|parcel|present|cube)\b", r"\b(screen|monitor|display|laptop|television|tv|computer|light|lit)\b"
LINE = re.compile(r"^(.+?) · (.+?) · (three|each) · ([12]) · (.*?) · ([\d.]+) s$")


def happens(kind):
    """What is to be named: [(how, what)]"""
    if kind in PEOPLE:
        shows = PEOPLE[kind]
        return [("came" if now == "with" else "left", "somebody") for was, now in zip(shows, shows[1:]) if was != now]
    out = []
    for (box, screen), (then, after) in zip(KINDS[kind], KINDS[kind][1:]):
        if box != then:
            out.append(("new" if box is None else "gone" if then is None else "moved", "box"))
        if screen != after:
            out.append(("changed", "screen"))
    return out


def lines_of(text):
    """[(how, what stands behind it)] of every `thing:` and `who:` line; None where the answer has no `changed`."""
    changed = [word.lower() for word in re.findall(r"^\W*changed\W*?:\W*(yes|no)\b", text, re.I | re.M)]
    if not changed:
        return None
    if "yes" not in changed:
        return []
    out = []
    for rest in re.findall(r"^\W*(?:thing|who)\W*?:[ *\"]*(.*)$", text, re.I | re.M):
        how = re.match(r"(new|gone|moved|changed|came|left)\b\W*(.*)", rest, re.I)
        if how:
            out.append((how[1].lower(), how[2]))
    return out


def named(kind, said):
    """(which of what happened is named, how many finds are none of it)"""
    left, has = list(said), []
    for how, what in happens(kind):
        fits = lambda one: one[0] == how and (what == "somebody" or re.search(BOX if what == "box" else SCREEN, one[1], re.I))  # noqa: E731,B023
        # A lit screen may be called new, as may one that is moved: gone here and new there.
        near = lambda one: what == "screen" and one[0] in ("changed", "new") and re.search(SCREEN, one[1], re.I) or how == "moved" and one[0] in ("new", "gone") and re.search(BOX, one[1], re.I)  # noqa: E731,B023
        found = next((one for one in left if fits(one)), None) or next((one for one in left if near(one)), None)
        if found:
            left.remove(found)
            has.append(f"{what} {how}")
    return has, len(left)


def sequences():
    """[(place, kind)]"""
    every = json.loads((hurt.HERE / "anywhere.json").read_text(encoding="utf-8"))
    places = [one["name"] for pair in zip(every["desks"], every["elsewhere"]) for one in pair]
    kinds = list(KINDS)
    return [(place, kinds[(n + turn * 3) % len(kinds)]) for turn in (0, 1) for n, place in enumerate(places)] + [(f"w{n}", kind) for n in range(1, 7) for kind in PEOPLE]


def shown(folder):
    """{(place, kind): four pictures}"""
    every = json.loads((hurt.HERE / "anywhere.json").read_text(encoding="utf-8"))
    its = [one for kind in ("desks", "elsewhere") for one in every[kind]]
    with concurrent.futures.ThreadPoolExecutor(8) as many:
        files = dict(zip((one["name"] for one in its), many.map(lambda one: hurt.pictures.fetched(one, folder), its)))
    stills = json.loads((hurt.HERE / "pictures.json").read_text(encoding="utf-8"))["stills"]
    people = []
    # As the last ones of `in_fields.rooms`, without the forty-five before them.
    for number, still in enumerate((one for one in stills if one.get("came") or one.get("wall")), 1):
        first = in_fields.still(still, 0, folder)
        two = (first, in_fields.still(still, 1, folder)) if still.get("came") else (apart.without(first), first)
        people.append({name: in_fields.jpeg(rows, folder, f"w{number}-{name}") for name, rows in zip(("without", "with"), two)})
    shape = f"scale={WIDE}:{HIGH}:force_original_aspect_ratio=increase,crop={WIDE}:{HIGH}"

    def make(it):
        n, (place, kind) = it
        if kind in PEOPLE:
            return tuple(people[int(place[1:]) - 1][which] for which in PEOPLE[kind])
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(files[place]), "-frames:v", "1", "-vf", shape, "-f", "rawvideo", "-pix_fmt", "bgr24", "-"], capture_output=True, check=True).stdout
        plain, out = [raw[at:at + WIDE * 3] for at in range(0, len(raw), WIDE * 3)], []
        for turn, (box, screen) in enumerate(KINDS[kind]):
            rows = plain
            if screen:
                rows = apart.drawn(rows, in_fields.beside(apart.DARK if screen == "dark" else apart.LIT, RIGHT))
            if box:
                rows = apart.drawn(rows, apart.BOX_DRAWN if box == "left" else in_fields.beside(apart.BOX_DRAWN, RIGHT))
            grain = f"noise=alls=9:all_seed={10 * n + turn},eq=brightness={random.Random(10 * n + turn).uniform(-.03, .03):.3f}"
            jpeg = subprocess.run(["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "bgr24", "-s", f"{WIDE}x{HIGH}", "-i", "-", "-vf", f"{grain},scale=320:-2", "-frames:v", "1", "-q:v", "4", "-f", "mjpeg", "-"], input=b"".join(rows), capture_output=True, check=True)
            out.append(hurt.base64.b64encode(jpeg.stdout).decode())
        return tuple(out)
    todo = sequences()
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        return dict(zip(todo, many.map(make, enumerate(todo))))


def pages():
    again = (hurt.OS / "deploy/robots/lamp/thought/describe-again.md").read_text(encoding="utf-8").strip()
    return {"three": again, "each": (hurt.HERE / "a_while.md").read_text(encoding="utf-8").strip()}


def beside(kind):
    """The pairs that three looks are asked of: each picture beside the one last written down, which is the last that showed something else."""
    shows, written, out = PEOPLE.get(kind) or KINDS[kind], 0, []
    for now in (1, 2, 3):
        out.append((written, now))
        if shows[now] != shows[written]:
            written = now
    return out


def run(four, ask):
    page, ended, lines = pages(), [], []
    its = [(it, way, turn) for turn in (1, 2) for n, it in enumerate(four) for way in (WAYS if (n + turn) % 2 else WAYS[::-1])]

    def call(page, words, pictures):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(page, words, pictures)
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None

    def one(it):
        (place, kind), way, _ = it
        pictures, began = four[place, kind], time.monotonic()
        if way != "three":
            texts = [call(page[way], ONE.format(*AGO), pictures)]
        else:
            texts = [call(page[way], hurt.WORDS, (pictures[was], pictures[now])) for was, now in beside(kind)]
        return texts, time.monotonic() - began
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((place, kind), way, turn), (texts, seconds) in zip(its, many.map(one, its)):
            said = [None if text is None else lines_of(text) for text in texts]
            if None in said:
                mark = "?"
            else:
                has, more = named(kind, [line for part in said for line in part])
                mark = "; ".join(has + [f"+{more}"] * bool(more))
            lines.append(f"{kind} · {place} · {way} · {turn} · {mark} · {seconds:.1f} s")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines):
    got, took = {}, collections.defaultdict(list)
    for line in lines:
        if found := LINE.match(line):
            kind, place, way, turn, mark, seconds = found.groups()
            got[place, kind, way, turn] = mark
            took[way].append(float(seconds))
    every, silent, table = sequences(), 0, collections.defaultdict(collections.Counter)
    lost, won, made = ({way: [] for way in WAYS[1:]} for _ in range(3))
    for place, kind in every:
        has = {}
        for way in WAYS:
            marks = [got.get((place, kind, way, turn), "?") for turn in ("1", "2")]
            silent += marks.count("?")
            has[way] = [(set(filter(lambda one: one and one[0] not in "+?", mark.split("; "))), "+" in mark) for mark in marks]
        both = {way: two[0][0] & two[1][0] for way, two in has.items()}
        ever = {way: two[0][0] | two[1][0] for way, two in has.items()}
        more = {way: all(one for _, one in two) for way, two in has.items()}
        table[kind]["all"] += len(happens(kind))
        table[kind]["times"] += 1
        for way in WAYS:
            table[kind][way] += len(both[way])
            table[kind][way + " more"] += more[way]
        for way in WAYS[1:]:
            lost[way] += [f"{kind}, {place}: {what}" + (" (once in two)" if what in ever[way] else "") for what in sorted(both["three"] - both[way])]
            won[way] += [f"{kind}, {place}: {what}" + (" (once in two)" if what in ever["three"] else "") for what in sorted(both[way] - both["three"])]
            if kind == "nothing" and more[way] and not any(one for _, one in has["three"]):
                made[way].append(place)
    print("\n| what happens | times | to be named | by three looks, both times | each | something else besides, both times: three · each |\n|---|---:|---:|---:|---:|---:|")
    for kind, row in table.items():
        print(f"| {kind} | {row['times']} | {row['all']} | " + " | ".join(str(row[way]) for way in WAYS) + " | " + " · ".join(str(row[way + " more"]) for way in WAYS) + " |")
    print(f"\nmissing or unread: {silent} of {len(every) * 4} · seconds in the middle: " + ", ".join(f"{way} {statistics.median(took[way] or [0]):.1f}" for way in WAYS))
    if silent * 100 > len(every) * 4:
        print("\n**no verdict: too much is missing or unread**")
        return {way: ["no verdict"] for way in WAYS[1:]}
    thin = [kind for kind, row in table.items() if row["three"] * 2 < row["all"]]
    if thin:
        print("\n**no verdict: the three looks themselves name less than half where " + ", ".join(thin) + "**")
    for way in WAYS[1:]:
        print(f"\n`{way}` lost: " + ("; ".join(lost[way]) or "none") + "\nwon: " + ("; ".join(won[way]) or "none") + "\nmade up where nothing happens: " + (", ".join(made[way]) or "none"))
        print(f"**`{way}`: {'held, nothing lost' if not lost[way] and not made[way] and not thin else 'nothing lost, and no verdict' if not lost[way] and not made[way] else f'MISSED, {len(lost[way])} lost, {len(made[way])} made up'}**")
    return {way: lost[way] + made[way] for way in WAYS[1:]}


def test():
    every = sequences()
    assert len(every) == len(set(every)) == 92 and set(collections.Counter(kind for _, kind in every).values()) == {10, 6}
    assert happens("comes, goes, a screen is lit") == [("new", "box"), ("gone", "box"), ("changed", "screen")] and happens("somebody passes") == [("came", "somebody"), ("left", "somebody")] and not happens("nothing")
    assert beside("comes and goes") == [(0, 1), (1, 2), (2, 3)] and beside("comes last") == [(0, 1), (0, 2), (0, 3)] and beside("goes") == [(0, 1), (0, 2), (2, 3)]
    text = 'changed: yes\nthing: "new, a red gift box, at the left"\n**thing:** gone, the red box\nthing: changed, the monitor is lit\nwho: no\ndoing: no\nseen: a desk'
    assert named("comes, goes, a screen is lit", lines_of(text)) == (["box new", "box gone", "screen changed"], 0) and named("comes", lines_of(text)) == (["box new"], 2) and named("nothing", lines_of("changed: no")) == ([], 0)
    assert lines_of("seen: a desk") is None and named("is moved", [("gone", "the red box"), ("new", "a cup")]) == (["box moved"], 1) and named("somebody passes", [("came", "a man"), ("left", "a man")])[0] == ["somebody came", "somebody left"]
    page = pages()
    assert "two pictures" in page["three"] and all("four pictures" in page[way] for way in WAYS[1:]) and "Answer in thirteen lines" in page["each"] and "desk" not in page["each"]
    # Gone through one by one: a "no" in front doesn't end it.
    each = "changed: no\nthing: no\nwho: no\nchanged: yes\nthing: new, a red box\nwho: no\nchanged: yes\nthing: gone, the red box\nwho: no\ndoing: no\nseen: a desk"
    assert named("comes and goes", lines_of(each)) == (["box new", "box gone"], 0)

    def told(way, without=(), more=()):
        out = []
        for place, kind in every:
            for turn in (1, 2):
                mark = [f"{what} {how}" for how, what in happens(kind) if not {(place, kind, f"{what} {how}", turn), (place, kind, f"{what} {how}", 0)} & set(without)] + ["+1"] * ((place, kind) in more)
                out.append(f"{kind} · {place} · {way} · {turn} · {'; '.join(mark)} · 2.0 s")
        return out
    place = next(place for place, kind in every if kind == "comes")
    good, gone = told("three"), {(place, "comes", "box new", 0)}
    assert verdict(good + told("each")) == {"each": []} and verdict(good + told("each", {(place, "comes", "box new", 1)}))["each"] == [f"comes, {place}: box new (once in two)"]
    assert verdict(good + told("each", gone))["each"] == [f"comes, {place}: box new"] and verdict(told("three", {(place, "comes", "box new", 1)}) + told("each", gone))["each"] == []
    calm = next((place, kind) for place, kind in every if kind == "nothing")
    assert verdict(good + told("each", more={calm})) == {"each": [calm[0]]} and verdict(told("three", more={calm}) + told("each", more={calm}))["each"] == []
    assert verdict(good)["each"] == ["no verdict"]
    seen = []
    lines = run({every[0]: "abcd", ("w1", "somebody passes"): "abcd"}, lambda page, words, pictures: (seen.append((len(pictures), "Four pictures" in words, "four pictures" in page)), "changed: no")[1])
    assert len(lines) == 8 and all(LINE.match(line) for line in lines) and collections.Counter(seen) == {(4, True, True): 4, (2, False, False): 12}, seen
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    with tempfile.TemporaryDirectory() as made:
        four = shown(pathlib.Path(made))
    print(f"{len(four)} times four pictures, {len(four) * 8} calls, {AT_ONCE} at once", flush=True)
    return verdict(run(four, hurt.asked))


if __name__ == "__main__":
    main()
