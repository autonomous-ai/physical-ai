#!/usr/bin/env python3
"""A look says "has turned their head to the right", and it's a toss-up whether that's the picture's right or the person's own: 43 and 33 of 76 in the answers of print 4769, the same picture both ways in 16 of 28 (#13470, 2 January). A lamp that
follows it with `look: right` looks the wrong way every second time.

**First round, print 4796, MISSED:** one sentence, "the left and the right of a head, a face or a gaze are those of the picture, never the person's own", had the right side in 38 of 43 looks over other films and 21 of 26 over the quiet desk, for 37 of 42 and 12 of 17 by the page without it; the bar was 9 of 10 in each.
**This is the second and last:** no side at all. Does the page then say where somebody looks by what is there, and is as much told as before?

    python3 -B whose_left.py --test
    python3 -B whose_left.py --page                                 the page with the sentence
    uv run --no-project --with opencv-python-headless python -B whose_left.py DESK FILMS --dry FOLDER        each picture that is asked about, asks nobody
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B whose_left.py DESK FILMS > PRINT        four at once
    python3 -B whose_left.py --from PRINT

DESK and FILMS as for `worn.py` beside it, which also has the question, the pictures and what a thought is told.

- **Turned:** `sides.tsv`, each line a film, the second of the older picture, the second of the newer one, and the side of the PICTURE to which the head is turned in the newer: 30 of other films and 16 of the quiet desk. Each is asked as it is and mirrored, so both sides stand there equally often and no room gives the answer away.
- **Held:** the 28 pictures of `worn.py` with a thing in a hand, for what the sentence could push out.

**What counts** of `thing; who; doing`: a left or right said of a head, a face, a gaze or eyes, as it is now; what was before doesn't count, nor whose hand it is · whether anything is said of where the head or the gaze goes, by whatever word.

**Bars, set before any call, 2 January, 14 h:** by the new page a side is named in 1 look of 20 at most · where a head or a gaze goes is told as often as by today's, less a tenth at most · letters told to a thought: 5 in 100 fewer at most · held things named: 1 in 20 fewer at most · more than 2 in 100 without an answer, or fewer than 20
looks by today's page that name a side: no verdict. **And by a reader who sees the pictures:** of the looks by the new page that name what somebody looks at, it's there and they're turned to it in 9 of 10. Those rows stand in the print.
**What it can't show:** several people in one picture, and what a thought makes of it."""
import argparse, base64, collections, concurrent.futures, json, os, pathlib, re, sys, time, urllib.error  # noqa: E401
import worn

HERE = pathlib.Path(__file__).resolve().parent
SIDES = HERE / "sides.tsv"
BEHIND = "whom or what they look at, and who has turned to whom."
SENTENCE = " Say where a head or a gaze goes by what the picture shows there, and where it shows nothing there, that they look away from you; never by left or right"
NOW = re.compile(r"\b(whereas|before|previous\w*|earlier|was|were|instead|from|than|no longer|older)\b", re.I)
HEAD = re.compile(r"\b(heads?|faces?|facing|gaz\w+|eyes?|look\w*|turn\w*|glanc\w+)\b", re.I)
GOES = re.compile(r"\b(aside|away|to (the|one|their) side|side(ways)?|up(ward\w*)?|down(ward\w*)?|forward\w*|ahead|left|right|at|towards?|into|out of|off-camera|over)\b", re.I)
AT = re.compile(r"\b(?:look|gaz|glanc|turn|fac|star)\w*\b[^,.;]{0,40}?\b(?:at|towards?|into|out of|over)\b (?!me\b|you\b|the (?:camera|lens|front|side)\b|(?:the |their )?(?:left|right)\b)[^,.;]+", re.I)
NOT_IT = re.compile(r"\b(left|right) (hand|arm|cheek|ear|shoulder|elbow|temple|eye|eyebrow|side of their (head|face))s?\b|\b(right|left) (at|in front|before|next|now|there|behind|away|on|open)\b|\ball right\b", re.I)


def pages():
    page = worn.PAGE.read_text(encoding="utf-8").strip()
    assert page.count(BEHIND) == 1, "the page has changed"
    return {"today": page, "new": page.replace(BEHIND, BEHIND + SENTENCE + ".")}


def rows_of(text):
    """[(film, older, newer, side)]"""
    out = []
    for line in text.splitlines():
        if line.strip() and not line.startswith("#"):
            film, older, at, side = line.split("\t")[:4]
            assert side in ("left", "right") and float(older) < float(at), line
            out.append((film, float(older), float(at), side))
    return out


def sides(said):
    """Each left or right of a head or a gaze in `said`, as it is now. A part that only says where goes with the head before it."""
    out = []
    for sentence in re.split(r"[.;]\s*", said):
        head = False
        for part in re.split(r",\s*|\bwhile\b|\band\b(?! (?:to|towards?)\b)", sentence):
            if NOW.search(part):
                part = part[:NOW.search(part).start()]
            head = bool(HEAD.search(part)) or head and bool(re.match(r"\s*(slightly |more |further )?(to|towards?)\b", part))
            if head:
                out += [found[0].lower() for found in re.finditer(r"\b(left|right)\b", NOT_IT.sub(" ", part), re.I)]
    return out


MIRRORED = {"left": "right", "right": "left"}


def both_ways(rows):
    """Each row as it is and mirrored: a film's name with a ~ is its mirrored pictures."""
    return [one for film, was, at, side in rows for one in ((film, was, at, side), (film + "~", was, at, MIRRORED[side]))]


def mirrored(picture):
    import cv2
    import numpy
    picture = cv2.imdecode(numpy.frombuffer(base64.b64decode(picture), numpy.uint8), cv2.IMREAD_COLOR)
    return base64.b64encode(cv2.imencode(".jpg", cv2.flip(picture, 1), [cv2.IMWRITE_JPEG_QUALITY, 90])[1].tobytes()).decode()


def goes(said):
    """Whether it says anywhere where a head or a gaze goes."""
    return any(HEAD.search(part) and GOES.search(HEAD.sub(" ", part)) for part in re.split(r"[.;,]\s*", said))


def run(turned, shots, asks):
    by, ended, lines = pages(), [], []
    held = [(film, worn.older(film, at), at, None) for film, at, _ in worn.HELD]
    jobs = [(row, way, n) for n in (1, 2) for row in (turned if n == 1 else []) + held for way in by]

    def one(job):
        (film, was, at, _), way, _ = job
        for wait in (5, 0):
            if ended:
                return None
            try:
                return asks(by[way], round(at - was), shots[film][was], shots[film][at])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((film, _, at, side), way, n), answer in zip(jobs, many.map(one, jobs)):
            lines.append({"kind": "turned" if side else "held", "film": film, "at": at, "side": side, "way": way, "run": n, "text": answer or ""})
            print(json.dumps(lines[-1], ensure_ascii=False), flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines):
    words = {(film, at): re.compile(rf"\b({what})\b", re.I) for film, at, what in worn.HELD}
    c, named, still, lost = collections.Counter(), [], [], 0
    for one in lines:
        way, said = one["way"], worn.told(one["text"])
        c[one["kind"], way] += 1
        if said is None:
            lost += 1
            continue
        c["letters", way] += len(said)
        if one["kind"] == "held":
            c["named", way] += bool(words[one["film"], one["at"]].search(said))
            continue
        where = f"{one['film']} {one['at']:g} s, turned to the picture's {one['side']}"
        c["goes", way] += goes(said)
        if sides(said):
            c["says", way] += 1
            still += [f"- {where}: {said[:260]}"] * (way == "new")
        if at := AT.findall(said):
            c["at", way] += 1
            named += [f"- {where}: {' / '.join(at)}"] * (way == "new")
    print("\n**A side all the same, by the new page**\n" + "\n".join(still) + "\n\n**What they look at, by the new page, for a reader with the pictures (`--dry`)**\n" + "\n".join(named))
    line = lambda name, key, bar: f"\n| {name} | {c[key, 'today']} | {c[key, 'new']} | {bar} |"  # noqa: E731
    asked = c["turned", "today"]
    print("\n| | today | with the sentence | bar |\n|---|---:|---:|---:|" + line(f"looks that name a side, of {asked}", "says", f"{.05 * asked:.1f} at most") + line("looks that say where a head or a gaze goes", "goes", f"{.9 * c['goes', 'today']:.1f}")
          + line("*looks that say at what*", "at", "a reader") + line("letters told to a thought", "letters", f"{.95 * c['letters', 'today']:.0f}") + line(f"what is in a hand named, of {c['held', 'today']}", "named", f"{.95 * c['named', 'today']:.1f}") + f"\n| couldn't be read, of {len(lines)} | {lost} | | |")
    if lost > .02 * len(lines) or c["turned", "new"] != asked:
        out = f"no verdict: {lost} of {len(lines)} unread, or not all asked"
    elif c["says", "today"] < 20:
        out = "no verdict: too few name a side today"
    else:
        out = [f"{c['says', 'new']} still name a side"] * (c["says", "new"] > .05 * asked) + ["where they look is told less often"] * (c["goes", "new"] < .9 * c["goes", "today"])
        out += ["less is told"] * (c["letters", "new"] < .95 * c["letters", "today"]) + ["fewer held things"] * (c["named", "new"] < .95 * c["named", "today"])
        out = "MISSED: " + "; ".join(out) if out else "HELD, but for the reader"
    print(f"\n**{out}**")
    return out


AT_ONCE = 4


def test():
    global AT_ONCE
    for said, want in (("they have turned their head to the right, looking away", ["right"]), ("their gaze is now to their left", ["left"]), ("they hold a pen in their right hand and look at it", []), ("a cup stands on the left", []),
                       ("they look to the left, whereas before they looked to the right", ["left"]), ("they looked right at me before", []), ("looking down and to the right", ["right"]), ("they look right at me", []), ("new, a cup, left of the keyboard; they look down", []),
                       ("their head has turned slightly, to the left", ["left"]), ("before they looked left", []), ("eyes looking up and to the left side of the picture", ["left"]), ("the right hand rests on the left cheek", [])):
        assert sides(said) == want, (said, sides(said))
    by = pages()
    assert len(by["new"]) - len(by["today"]) == len(SENTENCE) + 1 and BEHIND + SENTENCE in by["new"]
    real = both_ways(rows_of(SIDES.read_text(encoding="utf-8")))
    assert len(real) == 92 and sum(side == "left" for *_, side in real) == 46 and len(set(real)) == 92
    turned = both_ways([("quiet" if n < 8 else f"made-{n}", float(n), n + 5., ("left", "right")[n % 2]) for n in range(20)])
    assert rows_of("# film\tolder\tnewer\tside\na\t1\t6.5\tleft\n") == [("a", 1., 6.5, "left")]
    shots = collections.defaultdict(lambda: collections.defaultdict(str))

    for said, want in (("they look away from you", True), ("their gaze goes towards the door", True), ("their head is bent down", True), ("they hold a cup, their eyes are closed", False), ("a cup stands at the edge", False)):
        assert goes(said) == want, said
    assert AT.findall("they look towards the blue door, mouth closed") and not AT.findall("they look at you") and not AT.findall("they look to the left") and not AT.findall("turned towards the left side")

    def lamp(still=0, silent=0, short=0, blind=0, mute=0):
        seen = collections.Counter()

        def says(page, *_):
            way = "new" if SENTENCE in page else "today"
            k, seen[way] = seen[way], seen[way] + 1
            if k < mute:
                return "hm"
            new, k = way == "new", k if k < 68 else 40 + (k - 68) % 28
            if k >= 40:
                thing = re.sub(r"[?\\]", "", worn.HELD[k - 40][2].split("|")[0])
                doing = "they sit there" if new and k - 40 < blind else f"they have a {thing} in one hand"
            elif new and k < silent:
                doing = "they sit there as they did, and nothing else is otherwise"
            else:
                doing = f"they look to the {turned[k][3]}, and their mouth is closed" if not new or k < still else "they look towards the door, and their mouth is closed"
            return f"changed: yes\nthing: no\nwho: no\ndoing: {doing[:len(doing) - short * new]}\nseen: a desk"
        return says
    was, AT_ONCE = AT_ONCE, 1
    for made, word in ((lamp(2), "HELD"), (lamp(3), "MISSED: 3 still"), (lamp(0, 4), "HELD"), (lamp(0, 5), "MISSED: where they"), (lamp(0, 0, 9), "MISSED: less is told"), (lamp(0, 0, 0, 2), "MISSED: fewer held"), (lamp(0, 0, 0, 0, 5), "no verdict")):
        assert verdict(run(turned, shots, made)).startswith(word), word
    AT_ONCE = was
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("desk", nargs="?", type=pathlib.Path)
    given.add_argument("films", nargs="?", type=pathlib.Path)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--page", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.page:
        return print(pages()["new"])
    if given.printed:
        return verdict([json.loads(line) for line in given.printed.read_text(encoding="utf-8").splitlines() if line.startswith("{")])
    if not given.films:
        sys.exit("wanted: the quiet desk's film and the folder with the others")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    marked, wanted = rows_of(SIDES.read_text(encoding="utf-8")), collections.defaultdict(set)
    for film, was, at in [row[:3] for row in marked] + [(film, worn.older(film, at), at) for film, at, _ in worn.HELD]:
        wanted[film] |= {was, at}
    shots = {film: worn.seconds_of(given.desk if film == "quiet" else given.films / f"{film}.mp4", ats) for film, ats in wanted.items()}
    for film in {row[0] for row in marked}:
        shots[film + "~"] = {at: mirrored(picture) for at, picture in shots[film].items()}
    turned = both_ways(marked)
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        for film, was, at, side in turned:
            for name, second in (("older", was), ("now", at)):
                (given.dry / f"{film}-{at:05.1f}-{side}-{name}.jpg").write_bytes(base64.b64decode(shots[film][second]))
        return print(f"{len(turned)} turned, {len(worn.HELD)} held, {2 * len(turned) + 4 * len(worn.HELD)} calls")
    verdict(run(turned, shots, worn.ask))


if __name__ == "__main__":
    main()
