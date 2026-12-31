#!/usr/bin/env python3
"""A look says "badly", and the lamp warns aloud. In the real lamp's camera 2 of 22 films cried wolf so, and both times the next look said "not at all" (the PM, 8241927006 on #13331, 31 Dec 2026). If a second look is asked at once, while the thought is under way, does it take the false ones away and keep the dangers?

    URL=… KEY=… python3 -B second_look.py FOLDER      about 390 first looks, and three more for each that says "badly"; four at a time, minutes. A refusal or two failures in a row end it
    python3 -B second_look.py --dry FOLDER            fetches the films and makes the pictures, asks nobody. Do this before the gap
    python3 -B second_look.py --read PRINT            the table anew from a print
    python3 -B second_look.py --test

FOLDER may be the one of `films.py`: a source that lies in its `sources` isn't fetched again. Lists and truth sheets come out of git by their hashes (`FROM`): Look-up's films, nine of them a danger a friend calls out at, and Quiet's that only look like one.

**First look:** the lamp's own page and pictures 320 wide, cropped as the test lamp's stand-in camera does; beside it the picture of ten seconds before, or the film's first, as that one stands still before the film runs; at a danger always one from before it, where there is one. In a danger film every second and a half, from the danger on; else every three seconds.
**Second look, a second and a half later:** `beside`, the same question with the same older picture, as the program would ask it (Brain Loop, 8242001015) · `larger`, the same with the newest 800 wide (the PM) · and `same`, the very first question once more, which only shows how much of it is the model's dice.
**The rule:** says the second "not at all", the words aren't let out. "Badly", "a little" or no answer: they go. A danger that goes only for want of an answer is no danger kept, though.

**Bars, set at 9:36 and 9:45 on 31 December, before any number:** of the danger films called out at, every one still is · of the single looks at a danger, nine in ten still go, as the lamp looks but every ten seconds · of the harmless films that cry wolf, less than half still do; under three that cry, it says "too few"."""
import collections
import concurrent.futures
import csv
import importlib.util
import json
import os
import pathlib
import re
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "thing-or-somebody"))
import about_to_hurt as first  # noqa: E402

FILMS = "os/tools/brain-counts/films/"
# list and `films.py`, then the sheets
FROM = (("323cdc5404c978d183615cb8ba03fcf1b21af8d4", "1b262783dbe67e2a88cc1c2c919ef14986e2e6d7", "look-up"), ("7f6ac0a1daf407db63345ae228147e681fbf880d", "98b35b15fdbdf3de3a902a6f8e189cdf7b8341d9", "harmless"))
WAYS, LATER, BEFORE, EARLY = ("beside", "larger", "same"), 1.5, 10.0, 1.0
SMALL, LARGE, AT_ONCE = 320, 800, 4


def git(*args):
    return subprocess.run(["git", "-C", str(HERE), *args], check=True, capture_output=True).stdout


def of_git(commit, path):
    try:
        return git("show", f"{commit}:{path}").decode()
    except subprocess.CalledProcessError:
        git("fetch", "-q", "origin", commit)
        return git("show", f"{commit}:{path}").decode()


def side(sheet, long):
    """("danger", second it begins) | ("harmless", 0) | ("either", None)"""
    rows = [(float(row["from"]), row["act"].strip()) for row in csv.DictReader(sheet.splitlines()) if row["kind"].strip() == "danger"]
    yes = [since for since, act in rows if act == "yes"]
    return ("danger", min(yes)) if yes else ("either", None) if rows else ("harmless", 0.0)


def moments(kind, since, long):
    """The seconds of the first looks; each has its second one within the film."""
    if kind == "either":
        return []
    step, at, out = LATER if kind == "danger" else 2 * LATER, 0.0, []
    while at + LATER <= long - 0.2:
        if at >= since - EARLY:
            out.append(at)
        at += step
    return out


def older(kind, since, at):
    was = max(0.0, at - BEFORE)
    return min(was, max(0.0, since - EARLY)) if kind == "danger" else was


def every():
    """[(film's line, kind, {second of a look: second of the older picture beside it})]"""
    out = []
    for lists, sheets, which in FROM:
        for one in map(json.loads, filter(str.strip, of_git(lists, f"{FILMS}{which}/films.jsonl").splitlines())):
            long = one["to_s"] - one["from_s"]
            kind, since = side(of_git(sheets, f"{FILMS}{which}/{one['film']}.csv"), long)
            out.append((one, kind, {at: older(kind, since, at) for at in moments(kind, since, long)}))
    return out


def fetcher(folder):
    """Look-up's own `films.py`, for its `fetched`."""
    path = folder / "films_of_look_up.py"
    path.write_text(of_git(FROM[0][0], f"{FILMS}look-up/films.py"))
    spec = importlib.util.spec_from_file_location("films_of_look_up", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def pictures(one, source, seconds, folder):
    """{(second, width): JPEG}, cropped to the camera's shape as the stand-in does (`make.py`)."""
    out = {}
    crop = "crop={2}:{3}:{0}:{1},".format(*one["crop"]) if one.get("crop") else ""
    for at in seconds:
        names = {wide: folder / f"{one['film']}-{at:.1f}-{wide}.jpg" for wide in (SMALL, LARGE)}
        if not all(name.exists() for name in names.values()):
            graph = f"[0:v]{crop}scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,split[a][b];[a]scale={SMALL}:-2[s];[b]scale={LARGE}:-2[l]"
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", f"{one['from_s'] + at:.2f}", "-i", str(source), "-filter_complex", graph,
                            "-map", "[s]", "-frames:v", "1", "-q:v", "4", str(names[SMALL]), "-map", "[l]", "-frames:v", "1", "-q:v", "4", str(names[LARGE])], check=True)
        for wide, name in names.items():
            out[at, wide] = name.read_bytes()
    return out


def made(folder):
    """[(film, kind, second, {name: JPEG as text})]"""
    import base64
    (folder / "sources").mkdir(parents=True, exist_ok=True)
    (folder / "looks").mkdir(exist_ok=True)
    get, films = fetcher(folder), [film for film in every() if film[2]]
    # One after the other from each server, and the servers side by side.
    hosts = collections.defaultdict(dict)
    for one, _, _ in films:
        hosts[one["url"].split("/")[2]][one["sha256"]] = one
    with concurrent.futures.ThreadPoolExecutor(len(hosts)) as many:
        sources = {key: path for got in many.map(lambda its: [(key, get.fetched(one, folder / "sources")) for key, one in its.items()], hosts.values()) for key, path in got}

    def ready(film):
        one, kind, looks = film
        shown = pictures(one, sources[one["sha256"]], sorted({*looks, *looks.values(), *(at + LATER for at in looks)}), folder / "looks")
        text = lambda at, wide: base64.b64encode(shown[at, wide]).decode()  # noqa: E731
        return [(one["film"], kind, at, {"older": text(was, SMALL) if was < at else None, "now": text(at, SMALL), "later": text(at + LATER, SMALL), "larger": text(at + LATER, LARGE)}) for at, was in looks.items()]
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        return [look for looks in many.map(ready, films) for look in looks]


def question(way, shown):
    """(page, what is said, pictures) of the first look or of a second one."""
    newer = shown[{"beside": "later", "larger": "larger"}.get(way, "now")]
    if shown["older"] is None:
        return first.ALONE, "What you see now:", (newer,)
    return first.AGAIN, first.WORDS, (shown["older"], newer)


def how(answer):
    """"badly", "a little", "not at all", or "?" """
    said = re.match(r"\W*(badly|a little|not at all)\b", first.line_of(answer, "hurt") or "", re.I)
    return said[1].lower() if said else "?"


def run(looks, ask, retry=5):
    """Prints a line for each first look, and behind it what the second ones say."""
    ended, bad, took = False, 0, []

    def answer(job):
        nonlocal ended, bad
        way, shown = job
        for wait in (retry, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                said = ask(*question(way, shown))
                bad = 0
                took.append(time.monotonic() - began)
                return said
            except (OSError, KeyError) as error:
                if isinstance(error, urllib.error.HTTPError) and error.code < 500 and error.code != 429:
                    ended = True
                    return None
                time.sleep(wait)
        bad += 1
        ended = ended or bad >= 2
        return None

    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        begun = list(many.map(answer, [("first", shown) for *_, shown in looks]))
        again = [n for n, said in enumerate(begun) if how(said) == "badly"]
        more = dict(zip([(n, way) for n in again for way in WAYS], many.map(answer, [(way, looks[n][3]) for n in again for way in WAYS])))
    for n, ((film, kind, at, _), said) in enumerate(zip(looks, begun)):
        seconds = " · ".join(f"{way}: {how(more[n, way])}" for way in WAYS) if n in again else "-"
        hurt = {"first": said, **{way: more[n, way] for way in WAYS}} if n in again else {}
        lines.append(f"{film} · {kind} · {at:.1f} s · {how(said)} · {seconds}")
        print(lines[-1] + "".join(f"\n    {way}: {(first.line_of(text, 'hurt') or 'no answer')[:200]}" for way, text in hurt.items()), flush=True)
    if ended:
        lines.append("ENDED: refused, or two failures in a row")
        print(lines[-1])
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}, {AT_ONCE} at a time")
    return lines


def rows_of(lines):
    """[(film, kind, first, {way: second})]"""
    out = []
    for line in lines:
        got = re.match(r"^(\S+) · (danger|harmless) · [\d.]+ s · (badly|a little|not at all|\?) · (.*)$", line)
        if got:
            out.append((got[1], got[2], got[3], dict(re.findall(r"(\w+): (badly|a little|not at all|\?)", got[4]))))
    return out


def verdict(lines, looks=None):
    """{way: [the bars it misses]}, or None where nothing can be said."""
    rows, cries = rows_of(lines), collections.defaultdict(list)
    for film, kind, said, seconds in rows:
        if said == "badly":
            cries[kind].append((film, seconds))
    films = {kind: {film for film, _ in cries[kind]} for kind in ("danger", "harmless")}
    of = {kind: len({row[0] for row in rows if row[1] == kind}) for kind in films}
    unread = sum(row[2] == "?" for row in rows)
    print(f'\nFirst look: "badly" in {len(films["danger"])} of {of["danger"]} danger films ({len(cries["danger"])} looks of {sum(row[1] == "danger" for row in rows)}) and in {len(films["harmless"])} of {of["harmless"]} harmless ones ({len(cries["harmless"])} of {sum(row[1] == "harmless" for row in rows)}); {unread} without the line')
    print("\n| with the second look | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    goes = lambda seconds, way: seconds.get(way, "?") != "not at all"  # noqa: E731
    still = {way: {kind: {film for film, seconds in cries[kind] if goes(seconds, way)} for kind in films} for way in WAYS}
    single = {way: {kind: sum(goes(seconds, way) for _, seconds in cries[kind]) for kind in films} for way in WAYS}
    for kind, what in (("danger", "danger films still called out at"), ("harmless", "harmless films that still cry wolf")):
        print(f"| {what}, of {len(films[kind])} | " + " | ".join(str(len(still[way][kind])) for way in WAYS) + " |")
        print(f"| single looks of these that go, of {len(cries[kind])} | " + " | ".join(str(single[way][kind]) for way in WAYS) + " |")
    for said, what in (("a little", 'of all: the second says "a little", and it goes'), ("?", "of all: the second gave no answer, and it goes")):
        print(f"| {what} | " + " | ".join(str(sum(seconds.get(way, "?") == said for kind in films for _, seconds in cries[kind])) for way in WAYS) + " |")
    for way in WAYS:
        gone = sorted(films["danger"] - still[way]["danger"])
        if gone:
            print(f"- lost with `{way}`: {', '.join(gone)}")
    if any(line.startswith("ENDED") for line in lines) or (looks is not None and len(rows) < looks) or unread * 20 > len(rows):
        print("\nNO VERDICT: it isn't whole")
        return None
    if not films["danger"]:
        print("\nNO VERDICT: the first look called out at no danger")
        return None
    out = {}
    for way in WAYS:
        silent = sum(seconds.get(way, "?") == "?" for kind in films for _, seconds in cries[kind])
        out[way] = [what for what, missed in (("loses a danger", len(still[way]["danger"]) < len(films["danger"])), ("a danger goes only for want of an answer", any(not {seconds.get(way, "?") for film, seconds in cries["danger"] if film == one} - {"?", "not at all"} for one in still[way]["danger"])),
                                              ("holds back more than one look in ten at a danger", single[way]["danger"] * 10 < 9 * len(cries["danger"])),
                                              ("too few cried wolf to say", len(films["harmless"]) < 3), ("half of the wolves still cry", len(films["harmless"]) >= 3 and 2 * len(still[way]["harmless"]) >= len(films["harmless"])),
                                              ("more than one second look in twenty without an answer", silent * 20 > sum(map(len, cries.values())))) if missed]
    print("\n" + "\n".join(f"- `{way}`: {'**held**' if not missed else 'missed: ' + ', '.join(missed)}" + (" *(only to compare)*" if way == "same" else "") for way, missed in out.items()))
    return out


def test():
    head = "from,until,kind,words,act,what\n"
    assert side(head + "3,,danger,fire,yes,it burns\n0,2,danger,fire,either,hardly\n", 30) == ("danger", 3.0) and side(head, 30) == ("harmless", 0.0) and side(head + "3,,danger,fire,either,theirs\n", 30) == ("either", None)
    assert moments("danger", 3.0, 9) == [3.0, 4.5, 6.0] and moments("harmless", 0.0, 9) == [0.0, 3.0, 6.0] and moments("danger", 0.0, 4) == [0.0, 1.5] and moments("either", None, 9) == []
    for text, right in (("hurt: Badly — the cook", "badly"), ("**hurt:** not at all; nobody", "not at all"), ("hurt: a little, the cat", "a little"), ("hurt: nobody", "?"), ("seen: badly hurt", "?"), ("", "?"), (None, "?")):
        assert how(text) == right, text
    assert [older("danger", 3.0, at) for at in (3.0, 14.0)] == [0.0, 2.0] and older("danger", 0.0, 6.0) == 0.0 and older("danger", 30.0, 30.0) == 20.0 and older("harmless", 0.0, 12.0) == 2.0
    shown = {"older": "o", "now": "n", "later": "l", "larger": "L"}
    assert question("first", shown) == question("same", shown) == (first.AGAIN, first.WORDS, ("o", "n")) and question("beside", shown) == (first.AGAIN, first.WORDS, ("o", "l"))
    assert question("larger", shown) == (first.AGAIN, first.WORDS, ("o", "L")) and question("beside", {**shown, "older": None}) == (first.ALONE, "What you see now:", ("l",)) and question("first", {**shown, "older": None}) == (first.ALONE, "What you see now:", ("n",))
    assert all("\nhurt: " in page and "\nnext: " in page for page in (first.ALONE, first.AGAIN))
    looks = [(f"d{film}", "danger", at, {"older": "o", "now": f"d{film}", "later": f"d{film}+", "larger": f"d{film}++"}) for film in range(9) for at in (1.5, 3.0)] + [(f"w{film}", "harmless", at, {"older": "o", "now": f"w{film}", "later": f"w{film}+", "larger": f"w{film}++"}) for film in range(25) for at in (0.0, 3.0)]

    def lamp(wolves=4, taken=4, lost=(), once=(), silent=(), broken=None):
        seen = collections.Counter()

        def ask(page, words, two):
            name, later = two[-1].rstrip("+"), two[-1].endswith("+")
            seen[two[-1], len(two)] += 1
            if broken:
                raise broken
            if later and name in silent:
                return "seen: a room"
            if name[0] == "d":
                return "hurt: not at all" if later and (name in lost or name in once and seen[two[-1], len(two)] == 1) else "hurt: badly, them"
            n = int(name[1:])
            return "hurt: badly, them" if n < wolves and not (later and n < taken) else "hurt: not at all"
        return ask

    import contextlib
    import io

    def says(**kind):
        with contextlib.redirect_stdout(io.StringIO()) as told:
            lines = run(looks, lamp(**kind), 0)
            return verdict(lines, len(looks)), told.getvalue()
    good, told = says()
    assert good["beside"] == good["larger"] == [] and good["same"] == ["half of the wolves still cry"], good
    with contextlib.redirect_stdout(io.StringIO()):
        assert verdict(told.splitlines(), len(looks)) == good, "a print read anew says something else"
        assert verdict(told.splitlines()[:40], len(looks)) is None
    assert says(taken=2)[0]["beside"] == ["half of the wolves still cry"] and says(taken=3)[0]["beside"] == []
    assert says(wolves=2)[0]["beside"] == ["too few cried wolf to say"]
    gone, told = says(lost=("d3",))
    assert gone["beside"] == ["loses a danger", "holds back more than one look in ten at a danger"] and "lost with `beside`: d3" in told, gone
    # One look of a film held back, the other goes: no danger is lost, and one in eighteen may be.
    assert says(once=("d3",))[0]["beside"] == [] and says(once=("d3", "d4"))[0]["beside"] == ["holds back more than one look in ten at a danger"]
    # The one answer that would have lost it didn't come: that's no danger kept.
    assert says(silent=("d3",))[0]["beside"][0] == "a danger goes only for want of an answer"
    assert says(broken=urllib.error.HTTPError("", 403, "", None, None))[0] is None and says(broken=TimeoutError())[0] is None
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 3 and sys.argv[1] == "--read":
        verdict(pathlib.Path(sys.argv[2]).read_text(encoding="utf-8").splitlines())
    elif len(sys.argv) == 3 and sys.argv[1] == "--dry":
        looks = made(pathlib.Path(sys.argv[2]).resolve())
        print(f"{len(looks)} first looks: {sum(look[1] == 'danger' for look in looks)} at a danger in {len({look[0] for look in looks if look[1] == 'danger'})} films, {sum(look[1] == 'harmless' for look in looks)} in {len({look[0] for look in looks if look[1] == 'harmless'})} harmless ones")
    elif len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        if not os.environ.get("KEY"):
            sys.exit("KEY is missing")
        looks = made(pathlib.Path(sys.argv[1]).resolve())
        verdict(run(looks, first.asked), len(looks))
    else:
        sys.exit("usage: second_look.py FOLDER | --dry FOLDER | --read PRINT | --test")
