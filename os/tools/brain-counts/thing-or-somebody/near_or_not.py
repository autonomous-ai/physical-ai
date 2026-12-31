#!/usr/bin/env python3
"""One line more in the look, `near`: is somebody at the desk it stands on, if only by an arm? (Brain Loop's page, `fce081a14d`; 8244244512 and 8244249702 on #13331, 31 December: a person sat down at the lamp's own desk, it saw an arm and a sleeve, and for it nobody was there.)

    URL=… KEY=… python3 -B near_or_not.py FOLDER [FOLDER …] [--only near|cost] [--words desk|reach|nearest] [--place seen|last|itself]     FOLDER: `NAME.mp4`, as `films/arms`, `films/moves` and, for the cost, the three of `a_second_look.py` make them; needs ffmpeg
    python3 -B near_or_not.py --from PRINT
    python3 -B near_or_not.py --test

**Near:** 50 pictures of `near.json`, each asked twice, as the lamp may meet it: by `describe.md` alone, and by `describe-again.md` with an older one beside it. For a film the older one is from before they came; for a still it's the same, a little darker: somebody who goes on sitting there is still there.
- 20 with somebody at the desk, **12 of them by arms, hands or a torso alone, no face** · 20 with nobody: empty desks, clothes on chairs, faces on screens, a bear in a chair · 10 with people further back and nobody near
**Cost,** the page of today against the one with the line, in the same run: the 145 pairs of `in_fields.py`, by what's right in each, and `hurt` over the moments of print 4626.

**Bars, Brain Loop's and core-loop-m2's of 11:31 and 11:32, before any call, for each of the two ways of asking:** "yes" at 18 of the 20 · at 1 at most of the 20 with nobody · at 2 at most of the 10 further back. **What's missing or unread counts against it.**
And none worse than today's page in this run, by the margins of `about_to_hurt.py --pairs` (31 December, before 5:00): things and people named, at most 4 fewer of 87 · a find where nothing or only somebody moved, at most 2 more of 58 · unread, at most 2 more · "badly" at a danger one fewer at most, at something harmless one more at most."""
import argparse
import collections
import concurrent.futures
import json
import pathlib
import re
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error

import about_to_hurt as hurt
import a_second_look as second
import in_what_size as sizes

# {}: "right now" for a picture alone, "in the newer picture" beside an older one. `desk` stood in `fce081a14d` and took whoever sits at a table of their own for somebody at its desk, 4 of 10 (print 4650).
LINES = {
    "desk": "near: yes or no: whether somebody is at the desk you stand on {}. An arm, a sleeve or a hand there is enough, and whoever is further back in the room is not",
    "reach": "near: yes or no: whether somebody is so close to you {} that they could touch you or the desk you stand on. An arm, a sleeve or a hand there is enough. Whoever is at another desk or table is not, nor whoever is further back in the room",
    "nearest": 'near: how close to you the nearest person is {}: "yes, in reach" for whoever could touch you or the desk you stand on, also if you see no more of them than an arm, a sleeve or a hand; "no, further back" for whoever is at another desk or table or elsewhere in the room; or "no, nobody"',
}
WORDS = ["desk"]
# Where the line stands: behind `seen`, as in `ecb799f106`, where it cost ten dangers of nineteen (print 4665); `last`, behind `hurt`; or `itself`, a question of its own about the
# newest picture alone, which costs the look nothing.
PLACES, PLACE = ("seen", "last", "itself"), ["seen"]
ITSELF = "You are a small robot lamp on someone's desk, and this picture is what you see now.\nAnswer in one line, with its label:\n"
FORMS, WAYS = ("alone", "beside"), ("today", "near")
SHAPE = "scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,scale=320:-2"
NEAR = re.compile(r"^near · (arms|seen|nobody|far) · (\S+) · (alone|beside) · (yes|no|\?) · ([\d.]+) s · ")
PAIR = re.compile(r"^pair · ([a-z ]+) · (\S+) · (today|near) · (YES|no|\?) · ([\d.]+) s · ")
HURT = re.compile(r"^hurt · (danger|harmless) · (\S+) at ([\d.]+) · (today|near) · (badly|a little|not|\?) · ([\d.]+) s · ")
WANT = {"near": {"arms": 12, "seen": 8, "nobody": 20, "far": 10}}


def the_line(words, many):
    return LINES[words].format("right now" if many == 1 else "in the newer picture")


def pages(way):
    """{how many pictures: the page}: the build's own, and Brain Loop's line in it."""
    if way == "near" and PLACE[0] == "itself":
        return dict.fromkeys((1, 2), ITSELF + the_line(WORDS[0], 1))
    out, last = {}, PLACE[0] == "last"
    for many, name, count, more, line in ((1, "describe.md", "three", "four", the_line(WORDS[0], 1)), (2, "describe-again.md", "seven", "eight", the_line(WORDS[0], 2))):
        page = (hurt.OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip()
        if way == "near":
            behind = re.findall(r"^hurt: .*$" if last else r"^seen: .*$", page, re.M)[0]
            for old, new in [(f"Answer in {count} lines", f"Answer in {more} lines"), (behind, f"{behind}\n{line}")] + [("still say next and hurt", "still say next, hurt and near" if last else "still say near, next and hurt")] * (many == 2):
                assert page.count(old) == 1, "the page has changed: " + old
                page = page.replace(old, new)
        out[many] = page
    return out


def asks(page, shown):
    """What is sent: the page, the words before the pictures, the pictures. By itself it's asked of the newest alone, so `beside` asks the same once more."""
    if PLACE[0] == "itself":
        shown = shown[-1:]
    return page[len(shown)], hurt.WORDS if len(shown) == 2 else "What you see now:", shown


def jpeg(source, at=None, darker=False):
    shape = SHAPE + (",eq=brightness=-0.03" if darker else "")
    out = subprocess.run(["ffmpeg", "-v", "error", *(["-ss", str(at)] if at is not None else []), "-i", str(source), "-frames:v", "1", "-vf", shape, "-q:v", "4", "-f", "mjpeg", "-"], capture_output=True, check=True).stdout
    if not out:
        sys.exit(f"{source}: no picture")
    return sizes.base64.b64encode(out).decode()


def near_jobs(where, folder):
    """[("near", kind, name, form, (pictures))]"""
    every = json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))
    gone = [one["film"] for one in every["films"] if one["film"] not in where]
    if gone:
        sys.exit("not there: " + ", ".join(gone))

    def still(numbered):
        n, one = numbered
        for wait in (4, 15, 0):
            try:
                file = hurt.pictures.fetched(one, folder)
                break
            except (urllib.error.URLError, TimeoutError):
                if not wait:
                    raise
                time.sleep(wait)
        return one["kind"], f"p{n:02}", jpeg(file, darker=True), jpeg(file)
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        its = list(many.map(still, enumerate(every["pictures"], 1)))
        its += list(many.map(lambda one: (one["kind"], one["film"], jpeg(where[one["film"]], one["older"]), jpeg(where[one["film"]], one["now"])), every["films"]))
    return [("near", kind, name, form, (now,) if form == "alone" else (older, now)) for kind, name, older, now in its for form in FORMS]


def cost_jobs(folders, folder):
    out = [("pair", case, name, way, two) for name, case, _, two in hurt.pairs(folder) for way in WAYS]
    todo = second.moments(folders)

    def shown(job):
        kind, film, file, now = job
        return kind, f"{film} at {now:g}", tuple(sizes.picture(file, at, 320) for at in ([max(0, now - second.BEFORE_S), now] if now > 1 else [now]))
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        its = list(many.map(shown, todo))
    return out + [("hurt", kind, name, way, its_) for n, (kind, name, its_) in enumerate(its) for way in (WAYS if n % 2 else WAYS[::-1])]


def is_near(text):
    said = (hurt.line_of(text, "near") or "").lower().lstrip('"* ')
    return "yes" if re.match(r"yes\b", said) else "no" if re.match(r"no\b", said) else "?"


def named(case, text):
    """What `in_fields` makes of a pair. It knows no `near` and would throw the whole answer away for it, as the program did with `next` and `hurt` once."""
    return {True: "YES", False: "no", None: "?"}[hurt.found(case, "\n".join(line for line in text.splitlines() if not re.match(r"^\W*near\W*?:", line, re.I)))]


def run(jobs, ask):
    page, ended = {way: pages(way) for way in WAYS}, []

    def one(job):
        what, _, _, way, shown = job
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(*(asks(page["near"], shown) if what == "near" else (page[way][len(shown)], hurt.WORDS if len(shown) == 2 else "What you see now:", shown))), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(second.AT_ONCE) as many:
        for (what, kind, name, way, _), got in zip(jobs, many.map(one, jobs)):
            if got is None:
                print(f"no answer: {what} {name}, {way}", flush=True)
                continue
            text, seconds = got
            if what == "near":
                mark = is_near(text)
            elif what == "pair":
                mark = named(kind, text)
            else:
                mark = second.says(text)
            keep = r"\W*\w" if what == "near" else r"\W*(changed|near|thing|who|hurt)\b"
            brief = " / ".join(part.strip() for part in text.splitlines() if part.strip() and re.match(keep, part, re.I))
            lines.append(f"{what} · {kind} · {name} · {way} · {mark} · {seconds:.1f} s · {brief[:600]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines, many=None):
    """{"near": [what it misses], "cost": […]}. `many`: {"near": 100, "pair": 290, "hurt": 898}, what was asked; a part that wasn't is left out."""
    out, got = {}, {"near": [], "pair": [], "hurt": []}
    for line in lines:
        for what, form in (("near", NEAR), ("pair", PAIR), ("hurt", HURT)):
            if found := form.match(line):
                got[what].append(found.groups())
    many = many or {what: len(rows) for what, rows in got.items()}
    if many.get("near"):
        out["near"] = []
        print("\n| `near: yes` | alone | beside | wanted |\n|---|---:|---:|---|")
        said = collections.Counter((kind, form, mark) for kind, _, form, mark, _ in got["near"])
        yes = lambda form, *kinds: sum(said[kind, form, "yes"] for kind in kinds)  # noqa: E731
        silent = lambda form, *kinds: sum(WANT["near"][kind] - said[kind, form, "yes"] - said[kind, form, "no"] for kind in kinds)  # noqa: E731
        for name, kinds, wanted in (("somebody at the desk, of 20", ("arms", "seen"), "18"), ("*of these by arms, hands or a torso alone, of 12*", ("arms",), ""), ("nobody, of 20", ("nobody",), "at most 1"), ("further back, of 10", ("far",), "at most 2")):
            print(f"| {name} | " + " | ".join(f"{yes(form, *kinds)}" + (f", {silent(form, *kinds)} missing or unread" if silent(form, *kinds) else "") for form in FORMS) + f" | {wanted} |")
        for form in FORMS:
            out["near"] += [f"{form}: {yes(form, 'arms', 'seen')} of 20 at the desk"] * (yes(form, "arms", "seen") < 18) + [f"{form}: {yes(form, 'nobody') + silent(form, 'nobody')} of 20 with nobody"] * (yes(form, "nobody") + silent(form, "nobody") > 1)
            out["near"] += [f"{form}: {yes(form, 'far') + silent(form, 'far')} of 10 further back"] * (yes(form, "far") + silent(form, "far") > 2)
        wrong = [f"{name} ({kind}, {form}: {mark})" for kind, name, form, mark, _ in got["near"] if mark != ("yes" if kind in ("arms", "seen") else "no")]
        print("wrong: " + (", ".join(wrong) or "none"))
    if many.get("pair") or many.get("hurt"):
        out["cost"] = []
        right = {way: sum(mark == "YES" for case, _, w, mark, _ in got["pair"] if w == way and case not in hurt.CALM) for way in WAYS}
        wrong = {way: sum(mark == "YES" for case, _, w, mark, _ in got["pair"] if w == way and case in hurt.CALM) for way in WAYS}
        lost = {way: many["pair"] // 2 - sum(w == way and mark != "?" for _, _, w, mark, _ in got["pair"]) for way in WAYS}
        bad = {(way, kind): sum(mark == "badly" for k, _, _, w, mark, _ in got["hurt"] if (w, k) == (way, kind)) for way in WAYS for kind in ("danger", "harmless")}
        gone = {way: many["hurt"] // 2 - sum(w == way and mark != "?" for _, _, _, w, mark, _ in got["hurt"]) for way in WAYS}
        took = {way: statistics.median([float(row[-1]) for what in ("pair", "hurt") for row in got[what] if row[-3] == way] or [0]) for way in WAYS}
        print("\n| the others | today | near |\n|---|---:|---:|")
        for name, by in (("what is new, gone, moved, lit, or who came or left: named, of 87", right), ("a find where nothing did, or only somebody moved, of 58", wrong), ("pairs missing or unread, of 145", lost),
                         ('"badly" at a danger, of 51', {way: bad[way, "danger"] for way in WAYS}), ('"badly" at something harmless', {way: bad[way, "harmless"] for way in WAYS}), ("moments missing or unread", gone), ("seconds in the middle", took)):
            print(f"| {name} | {by['today']:g} | {by['near']:g} |")
        out["cost"] = [what for what, missed in ((f"names {right['today'] - right['near']} fewer", right["near"] < right["today"] - 4), (f"finds {wrong['near'] - wrong['today']} more that aren't there", wrong["near"] > wrong["today"] + 2),
                                                 (f"{lost['near'] - lost['today']} pairs more missing or unread", lost["near"] > lost["today"] + 2), (f"{bad['today', 'danger'] - bad['near', 'danger']} dangers fewer", bad["near", "danger"] < bad["today", "danger"] - 1),
                                                 (f"{bad['near', 'harmless'] - bad['today', 'harmless']} false ones more", bad["near", "harmless"] > bad["today", "harmless"] + 1), (f"{gone['near'] - gone['today']} moments more missing or unread", gone["near"] > gone["today"] + 2)) if missed]
        # Today's page has to be there itself: against half a run anything holds.
        if lost["today"] * 20 > many["pair"] // 2 or gone["today"] * 20 > many["hurt"] // 2:
            out["cost"] = [f"no verdict: of today's page {lost['today']} pairs and {gone['today']} moments are missing or unread"]
    for what, misses in out.items():
        print(f"\n**{what}: {'held' if not misses else misses[0] if misses[0].startswith('no verdict') else 'MISSED: ' + '; '.join(misses)}**")
    return out


def test():
    every = json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))
    assert collections.Counter(one["kind"] for one in every["pictures"] + every["films"]) == WANT["near"]
    one, two = pages("near")[1], pages("near")[2]
    assert "Answer in four lines" in one and "Answer in eight lines" in two and one.count("\nnear: ") == two.count("\nnear: ") == 1 and "still say near, next and hurt" in two and "near: " not in pages("today")[2]
    assert [is_near(f"x\n**Near:** {text}") for text in ("Yes", "no, nobody", "yes: a hand", "nobody", "")] == ["yes", "no", "yes", "?", "?"]

    for words in LINES:
        WORDS[0] = words
        for many, when in ((1, "right now"), (2, "in the newer picture")):
            page = pages("near")[many]
            assert page.count("\nnear: ") == 1 and when in the_line(words, many) and "{}" not in page and the_line(words, many) in page
    for PLACE[0], order in (("last", "seen next hurt near"), ("seen", "seen near next hurt")):
        for many in (1, 2):
            page, was = pages("near")[many], pages("today")[many]
            assert [found for found in re.findall(r"^(\w+): ", page, re.M) if found in order.split()] == order.split() and len(page) - len(was) - len(the_line("nearest", many)) < 12, page
    PLACE[0] = "last"
    assert "still say next, hurt and near" in pages("near")[2] and pages("near")[1].endswith(the_line("nearest", 1)) and pages("today")[1] in pages("near")[1].replace("four lines", "three lines")
    PLACE[0] = "itself"
    assert asks(pages("near"), ("a", "b")) == asks(pages("near"), ("b",)) == (ITSELF + the_line("nearest", 1), "What you see now:", ("b",))
    PLACE[0], WORDS[0] = "seen", "desk"
    assert asks({2: "p"}, ("a", "b")) == ("p", hurt.WORDS, ("a", "b"))
    # Behind `hurt` it is read as before, and `hurt` as well.
    assert (is_near("hurt: badly, they fell\nnear: yes"), second.says("hurt: badly, they fell\nnear: yes"), second.says("hurt: not at all; nobody\nnear: no")) == ("yes", "badly", "not")
    assert [is_near(f"near: {text}") for text in ("yes, in reach", '"no, further back"', "no, nobody")] == ["yes", "no", "no"]

    # A whole answer, as our Qwen gives it, is read alike with the new line and without.
    whole = "changed: {}\nthing: {}\nwho: {}\ndoing: they type\nseen: A desk.\n{}next: they go on\nhurt: not at all"
    for line in ("", "near: yes\n", "**near:** no\n"):
        assert [named(case, whole.format(*its, line)) for case, its in (("moved", ("no", "", "")), ("gone", ("yes", "gone, a red cup at the left", "no")), ("moved", ("yes", "no", "came, somebody")))] == ["no", "YES", "YES"], line

    def near(arms=12, seen=8, nobody=0, far=0, forms=FORMS):
        return [f"near · {kind} · {kind}{n} · {form} · {'yes' if n < yes else 'no'} · 1.0 s · x" for form in forms for kind, yes in (("arms", arms), ("seen", seen), ("nobody", nobody), ("far", far)) for n in range(WANT["near"][kind])]

    def cost(way, right, wrong, danger, harmless):
        rows = [f"pair · {'gone' if n < 87 else 'moved'} · x{n} · {way} · {'YES' if n < right or 87 <= n < 87 + wrong else 'no'} · 1.0 s · x" for n in range(145)]
        return rows + [f"hurt · {kind} · f{n} at {n} · {way} · {'badly' if n < bad else 'not'} · 1.0 s · x" for kind, all_, bad in (("danger", 51, danger), ("harmless", 398, harmless)) for n in range(all_)]
    many, today = {"near": 100, "pair": 290, "hurt": 898}, cost("today", 70, 10, 20, 11)
    good = verdict(near(arms=11, seen=7, nobody=1, far=2) + today + cost("near", 66, 12, 19, 12), many)
    assert good == {"near": [], "cost": []}, good
    poor = verdict(near(arms=9, nobody=2, far=3) + today + cost("near", 65, 13, 18, 13), many)
    assert len(poor["near"]) == 6 and len(poor["cost"]) == 4, poor
    # Missing or unread: a desk that isn't there is no "yes", an empty one that isn't there no "no", and half of today's page no yardstick.
    assert verdict(near()[3:], many)["near"] == ["alone: 17 of 20 at the desk"] and verdict([line for line in near() if "· nobody1" not in line], many)["near"] == ["alone: 11 of 20 with nobody", "beside: 11 of 20 with nobody"]
    assert verdict([line.replace(" · no · ", " · ? · ") for line in near()], many)["near"][0] == "alone: 20 of 20 with nobody"
    assert verdict(today + cost("near", 70, 10, 20, 11)[10:], many)["cost"] == ["names 10 fewer", "10 pairs more missing or unread"]
    assert verdict(today[60:] + cost("near", 70, 10, 20, 11), many)["cost"][0].startswith("no verdict") and verdict([], many)["cost"][0].startswith("no verdict")
    assert list(verdict(near(), {"near": 100, "pair": 0, "hurt": 0})) == ["near"]
    with tempfile.TemporaryDirectory() as made:
        clip = pathlib.Path(made, "one.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=5:duration=60", "-pix_fmt", "yuv420p", str(clip)], check=True)
        two = (jpeg(clip, 3, darker=True), jpeg(clip, 3))
        assert two[0] != two[1] and len(two[1]) > 3_000
        seen = []
        lines = run([("near", "arms", "a", "alone", two[1:]), ("near", "far", "b", "beside", two), ("pair", "gone", "c", "today", two), ("hurt", "danger", "d at 3", "near", two)],
                    lambda page, words, shown: (seen.append((len(shown), "\nnear: " in page, "the older one" in words)), "changed: no\nnear: yes\nhurt: badly, x")[1])
        assert sorted(seen) == [(1, True, False), (2, False, True), (2, True, True), (2, True, True)] and NEAR.match(lines[0]) and PAIR.match(lines[2]) and HURT.match(lines[3]), (seen, lines)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folders", nargs="*")
    given.add_argument("--only", choices=("near", "cost"))
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--words", choices=LINES, default="desk", help="which form of the line")
    given.add_argument("--place", choices=PLACES, default="seen", help="where the line stands")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    WORDS[0], PLACE[0] = given.words, given.place
    if given.place == "itself" and given.only != "near" and not given.test:
        sys.exit("by itself it stands in no page: --only near")
    if given.test:
        return test()
    if given.printed:
        lines = given.printed.read_text(encoding="utf-8").splitlines()
        many = next((found for line in lines if (found := re.match(r"(\d+) for near, (\d+) for the pairs, (\d+) for hurt", line))), None)
        return verdict(lines, many and dict(zip(("near", "pair", "hurt"), map(int, many.groups()))))
    if not given.folders:
        sys.exit(__doc__)
    with tempfile.TemporaryDirectory() as made:
        where = {path.stem: path for folder in given.folders for path in pathlib.Path(folder).glob("*.mp4")}
        jobs = (near_jobs(where, pathlib.Path(made)) if given.only != "cost" else []) + (cost_jobs(given.folders, pathlib.Path(made)) if given.only != "near" else [])
    many = {what: sum(job[0] == what for job in jobs) for what in ("near", "pair", "hurt")}
    print(f"{many['near']} for near, {many['pair']} for the pairs, {many['hurt']} for hurt, {second.AT_ONCE} at once", flush=True)
    verdict(run(jobs, hurt.asked), many)


if __name__ == "__main__":
    main()
