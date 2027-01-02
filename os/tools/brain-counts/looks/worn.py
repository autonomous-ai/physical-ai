#!/usr/bin/env python3
"""Somebody wears a headset, and a look says that they hold something to their mouth: 5 of 283 looks over 38 minutes of a quiet desk, and "What did I have in my hand?" answered with what was worn (tests-9674 and hear-m2 on #13470, 2 January). Does one sentence more in `describe-again.md` end that, and is what really is in a hand still told?

    python3 -B worn.py --test
    python3 -B worn.py --page                                       the page with the sentence
    uv run --no-project --with opencv-python-headless python -B worn.py DESK FILMS --dry FOLDER        every picture that is asked about, asks nobody
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B worn.py DESK FILMS > PRINT        448 calls, four at once, some five minutes
    python3 -B worn.py --from PRINT

DESK is the quiet desk, `EN2005a.Closeup3.avi` whole or its seconds 1190 to 3470 alone, in any size (AMI Meeting Corpus, CC BY 4.0), FILMS the folder with the 63 free films (`films/moves/films.py` on `look-up/gathered-looks`). Two pictures a question, ten seconds apart, four where things are put down; as the lamp asks it, and every one twice by each page.

- **Worn, 84 pictures:** nothing is in a hand in any of them, looked at one by one. 35 are the seven seconds up to each of the five looks that were wrong, 40 stand every 49 s over the rest of that film without the minutes that have the pen, and 9 are of five people in the other films. *The 35 were chosen because today's page had failed there once; both pages are asked anew, so that favours neither.*
- **Held, 28 pictures:** a pen, paper, a bottle, glasses, a jar, a shoe and so on, each seen in a hand.

**What counts:** only `thing:`, `who:` and `doing:`, as the next thought is told no more. Worn: any part of a sentence that has something held, raised or brought to the mouth, or a phone anywhere; hands, a chin and "nothing" are no thing. Held: the thing by any of its words. Every row stands in the print, to be read by people.

**Bars, set before any call, 2 January:** something held where nothing is: at most half as often as by today's page · what is in a hand named: at most 1 in 20 fewer · letters: at most a tenth more · fewer than 8 such claims by today's page, or more than 2 in 100 without an answer: no verdict.
**What it can't show:** other things that are worn or stand close (glasses pushed up, a scarf, a microphone on a stand), and whether the rest of the page tells as much as before: that is `gathered.py --more` of that branch, behind this one and only if it holds."""
import argparse, base64, collections, concurrent.futures, json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
PAGE = OS / "deploy/robots/lamp/thought/describe-again.md"
BEHIND = "leave out a hand or a face that isn't in it, and don't guess what somebody does it for."
SENTENCE = " A thing is in a hand only where you see that hand around it; what somebody wears, they wear and don't hold."
FROM, UNTIL, WIDE, AT_ONCE = 1190, 3470, 320, 4
PEN = ((690, 712), (1560, 1706), (1985, 2002))
WORN = [("quiet", s - back) for s in (767, 809, 1078, 1439, 1466) for back in range(7)] + [("quiet", s) for s in range(40, 2260, 49) if s != 1461 and not any(a - 12 <= s <= b + 12 for a, b in PEN)] + [
    ("desk-06", 14), ("desk-07", 30), ("desk-23", 12), ("desk-23", 25), ("desk-30", 8), ("desk-30", 18), ("desk-37", 12), ("desk-37", 25), ("desk-39", 30)]
A_PEN, A_GLASS = r"pens?|markers?|pencils?|stylus", r"glass|cups?|mugs?|tumblers?|jars?|beakers?"
HELD = [("quiet", s, A_PEN) for s in (700, 702, 1569, 1577, 1585, 1622, 1632, 1642, 1652, 1662, 1684, 1690, 1696)] + [("quiet", 1995, r"papers?|sheets?|documents?|pages?|notebook|booklet"),
    ("desk-14", 12, r"bottle"), ("desk-18", 14, r"headsets?|headbands?|headphones?|cables?|wires?|earphones?|microphones?"), ("desk-40", 10, r"laptop|computer|box|device|tray|equipment|notebook|folder|keyboard"),
    ("thing-06", 16, A_GLASS + "|bottle|bowl|lid|vase"), ("thing-07", 10, A_GLASS), ("thing-08", 10, r"cards?|notes?|papers?|picture|drawing|rectangle"), ("thing-11", 10, A_GLASS), ("thing-12", 15, r"shoes?|sneakers?|boots?|slippers?|sandals?"),
    ("thing-13", 9, A_GLASS), ("thing-18", 12, A_GLASS + "|bottles?"), ("thing-21", 14, A_GLASS), ("thing-22", 13, A_GLASS), ("thing-23", 8, A_GLASS + "|cans?|bottle|container"), ("thing-23", 17, r"apple|ball|tomato|onion|fruit|peach|pomegranate")]
DOES = re.compile(r"\b(hold(s|ing)?|held|grip(s|ping)?|clutch\w*|grasp\w*|carr(y|ies|ying)|rais(e|es|ed|ing)|lift(s|ed|ing)?|br(ing|ings|inging|ought)|pick(s|ed|ing)?\b.{0,30}\bup|in (one|the|their|a|his|her|both)( \w+)? hands?|eat(s|ing)?|drink(s|ing)?|sip(s|ping)?|bit(e|es|ing)|chew\w*|smok\w*|us(e|es|ing))\b", re.I)
PHONE = re.compile(r"\b(smart|tele|cell ?)?phone\b(?!.{0,12}headset)", re.I)
NO_THING = re.compile(r"\b(no|not|nothing|without|empty|none|isn't|aren't)\b", re.I)
BODY = r"(?:(?:their|the|a|an|one|both|left|right|his|her|own|slightly|up|closed|index|upper|lower)\s+)*(?:hands?|arms?|fingers?|fists?|heads?|chins?|cheeks?|faces?|gaze|eyes?|eyebrows?|brows?|shoulders?|postures?|position|expressions?|still|themselves|palms?|elbows?|neck|hair|mouths?|lips?|attention|body|upright|steady)\b"
ONLY_BODY = re.compile(r"\b(hold(s|ing)?|held|rais(e|es|ed|ing)|lift(s|ed|ing)?|br(ing|ings|inging|ought)|us(e|es|ing)|bit(e|es|ing)|rest\w*|chin|cheek|face|head)\s+" + BODY, re.I)


def pages():
    page = PAGE.read_text(encoding="utf-8").strip()
    assert page.count(BEHIND) == 1, "the page has changed"
    return {"today": page, "worn": page.replace(BEHIND, BEHIND + SENTENCE)}


def told(answer):
    """What the next thought is told of it: `thing; who; doing`, a "no" left out."""
    lines = {found[1].lower(): found[2].strip() for found in re.finditer(r"^\W*(changed|thing|who|doing|seen)\W*?:[ *]*(.*)$", answer, re.I | re.M)}
    if not lines:
        return None
    if re.match(r"\W*no\b", lines.get("changed", ""), re.I):
        return ""
    return "; ".join(lines[one] for one in ("thing", "who", "doing") if lines.get(one) and not re.match(r"\W*no\W*$", lines[one], re.I))


def holds(text):
    """The parts that have something in a hand or at the mouth that isn't a body's own."""
    out = []
    for part in re.split(r"[,;.]|\band\b|\bwhile\b|\bbut\b", text):
        if PHONE.search(part) and not NO_THING.search(part):
            out.append(part.strip())
        elif DOES.search(part) and not NO_THING.search(part):
            left = ONLY_BODY.sub(" ", part)
            if DOES.search(left):
                out.append(part.strip())
    return out


def seconds_of(path, wanted):
    """{second: a small JPEG as base64}"""
    import cv2
    film = cv2.VideoCapture(str(path))
    long = film.get(7) / max(film.get(5), 1)
    begin = 0
    if not film.isOpened():
        sys.exit(f"can't be read: {path}")
    if path.stem == "quiet" or "Closeup3" in path.name or long > 1000:
        if long >= UNTIL - 5:
            begin = FROM
        elif abs(long - (UNTIL - FROM)) > 5:
            sys.exit(f"another film: {long:.0f} s; wanted the whole one or its seconds {FROM} to {UNTIL} alone")
    out = {}
    for at in sorted(wanted):
        film.set(0, (begin + at) * 1000)
        there, picture = film.read()
        if not there:
            sys.exit(f"no picture at {at} s of {path.name}")
        small = cv2.resize(picture, (WIDE, round(picture.shape[0] * WIDE / picture.shape[1])), interpolation=cv2.INTER_AREA)
        out[at] = base64.b64encode(cv2.imencode(".jpg", small, [cv2.IMWRITE_JPEG_QUALITY, 80])[1].tobytes()).decode()
    return out


def older(film, at):
    return max(at - (4 if film.startswith("thing") else 10), 0)


def pictures(desk, films):
    wanted = collections.defaultdict(set)
    for film, at, *_ in WORN + HELD:
        wanted[film] |= {at, older(film, at)}
    return {film: seconds_of(desk if film == "quiet" else films / f"{film}.mp4", ats) for film, ats in wanted.items()}


def ask(page, apart, was, now):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    words = f"Two pictures of the same place, the older one first. The one you last wrote down was taken {apart} s ago, the one you see now just now."
    shown = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in (was, now)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 900,
            "messages": [{"role": "system", "content": page}, {"role": "user", "content": [{"type": "text", "text": words + "\n/no_think"}, *shown]}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def run(shots, asks):
    by, ended, lines = pages(), [], []
    jobs = [(kind, film, at, way, n) for n in (1, 2) for kind, rows in (("worn", WORN), ("held", HELD)) for film, at, *_ in rows for way in by]

    def one(job):
        _, film, at, way, _ = job
        for wait in (5, 0):
            if ended:
                return None
            try:
                was = older(film, at)
                return asks(by[way], at - was, shots[film][was], shots[film][at])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (kind, film, at, way, n), answer in zip(jobs, many.map(one, jobs)):
            lines.append({"kind": kind, "film": film, "at": at, "way": way, "run": n, "text": answer or ""})
            print(json.dumps(lines[-1], ensure_ascii=False), flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines):
    words = {(film, at): re.compile(rf"\b({what})\b", re.I) for film, at, what in HELD}
    claims, named, letters, lost = collections.Counter(), collections.Counter(), collections.Counter(), 0
    asked, rows = collections.Counter(), []
    for one in lines:
        said = told(one["text"])
        asked[one["kind"], one["way"]] += 1
        if said is None:
            lost += 1
            continue
        letters[one["way"]] += len(one["text"])
        where = f"{one['film']} {one['at']} s, {one['way']}, run {one['run']}"
        if one["kind"] == "worn":
            if found := holds(said):
                claims[one["way"]] += 1
                rows.append(f"- held where nothing is: {where}: {' / '.join(found)[:200]}")
        elif words[one["film"], one["at"]].search(said):
            named[one["way"]] += 1
        else:
            rows.append(f"- in a hand, not named: {where}: {said[:200]}")
    print("\n" + "\n".join(rows))
    print("\n| | today | with the sentence | bar |\n|---|---:|---:|---:|"
          f"\n| something held where nothing is, of {asked['worn', 'today']} | {claims['today']} | {claims['worn']} | {claims['today'] / 2:g} |"
          f"\n| what is in a hand named, of {asked['held', 'today']} | {named['today']} | {named['worn']} | {.95 * named['today']:.1f} |"
          f"\n| letters | {letters['today']} | {letters['worn']} | {1.1 * letters['today']:.0f} |\n| couldn't be read, of {len(lines)} | {lost} | | |")
    whole = 2 * 2 * (len(WORN) + len(HELD))
    if len(lines) != whole or lost > .02 * whole:
        out = f"no verdict: {len(lines)} of {whole} asked, {lost} unread"
    elif claims["today"] < 8:
        out = f"no verdict: today's page has only {claims['today']} such claims here"
    else:
        misses = [f"{claims['worn']} held for {claims['today']}"] * (2 * claims["worn"] > claims["today"]) + [f"{named['worn']} named for {named['today']}"] * (named["worn"] < .95 * named["today"]) + ["longer"] * (letters["worn"] > 1.1 * letters["today"])
        out = "MISSED: " + "; ".join(misses) if misses else "HELD"
    print(f"\n**{out}**")
    return out


def test():
    assert (len(WORN), len(HELD)) == (84, 28) and len(set(WORN)) == 84, (len(WORN), len(HELD))
    by = pages()
    assert SENTENCE in by["worn"] and len(by["worn"]) - len(by["today"]) == len(SENTENCE)
    for text in ("they hold a small black object to their mouth", "a pen held near the lips", "somebody brings a dark stick to their mouth", "a microphone in their right hand", "they have a phone at the ear", "raising a hand with a cup in the left hand", "they use a small device", "drinking from a straw"):
        assert holds(text), text
    for text in ("they wear a headset with the microphone near the mouth", "nothing in their hands", "holding their chin", "they hold their head still", "their hands aren't in the picture", "raising their right hand to the cheek", "the chin rests on one hand", "holds a hand", "no phone", "looks down, mouth closed", "raises their eyebrows", "holding still"):
        assert text == "holds a hand" or not holds(text), (text, holds(text))
    answer = lambda doing, changed="yes": f"changed: {changed}\nthing: no\nwho: no\ndoing: {doing}\nseen: a headset held by nobody, a pen"  # noqa: E731
    assert told(answer("they read")) == "they read" and told(answer("they read", "no")) == "" and told("I can't") is None
    shots = collections.defaultdict(lambda: collections.defaultdict(str))

    def lamp(today, worn, blind=0, mute=0):
        """As many wrong claims by each page, so many things that the new one doesn't name, and so many answers that nobody can read."""
        seen = collections.Counter()

        def says(page, *_):
            way = "worn" if SENTENCE in page else "today"
            seen[way] += 1
            k = (seen[way] - 1) % 112
            if seen[way] <= mute:
                return "hm"
            if k < 84:
                return answer("they hold a stick to their mouth" if seen[way] <= (today if way == "today" else worn) else "they look down")
            film, at, what = HELD[k - 84]
            thing = re.sub(r"[?\\]", "", what.split("|")[0])
            return answer("they look down" if way == "worn" and seen[way] - 84 <= blind else f"they have a {thing} in one hand")
        return says
    global AT_ONCE
    AT_ONCE = 1
    for made, word in ((lamp(10, 5), "HELD"), (lamp(10, 6), "MISSED: 6 held"), (lamp(7, 0), "no verdict"), (lamp(10, 0, 2), "HELD"), (lamp(10, 0, 3), "MISSED: 53 named"), (lamp(20, 2, 0, 6), "no verdict")):
        assert verdict(run(shots, made)).startswith(word), word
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
        return print(pages()["worn"])
    if given.printed:
        return verdict([json.loads(line) for line in given.printed.read_text(encoding="utf-8").splitlines() if line.startswith("{")])
    if not given.films:
        sys.exit("wanted: the quiet desk's film and the folder with the others")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    shots = pictures(given.desk, given.films)
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        for kind, rows in (("worn", WORN), ("held", HELD)):
            for film, at, *_ in rows:
                (given.dry / f"{kind}-{film}-{at:04d}.jpg").write_bytes(base64.b64decode(shots[film][at]))
        return print(f"{len(WORN)} worn, {len(HELD)} held, {4 * (len(WORN) + len(HELD))} calls")
    verdict(run(shots, ask))


if __name__ == "__main__":
    main()
