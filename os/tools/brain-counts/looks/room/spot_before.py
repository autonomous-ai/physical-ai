#!/usr/bin/env python3
"""A cup put down right before somebody: does our Qwen name it at the one spot, and does it see a thing there where only they moved? (The PM's 8279073026 on #13392.)

    spot_before.py EN2005a.Closeup3.avi --dry FOLDER         makes every pair of pictures and asks nobody
    URL=… KEY=… spot_before.py EN2005a.Closeup3.avi          on a Mac, four at once; it ends at a refusal
    spot_before.py --from PRINT
    spot_before.py --test

38 minutes of a quiet person, the camera standing still; AMI Meeting Corpus, CC BY 4.0, a second a picture. A spot is asked about when cells inside their box are others than in the last picture that was looked at, have lain still for three seconds and had been the same for a minute before. Cells that touch
are one spot, and the one with the most cells goes, one each five seconds at most and none where a whole look goes anyway. Whatever is answered, that spot is known then as it is. The whole looks go on beside it as this evening's head has them. The cut, its size and the words are those of `one_spot.rs`, the page is `one-spot.md`.

- **36 cups:** drawn at twelve times at three places along the lower edge, in three colours, and left there; an arm is there for the two seconds before. Every spot asked about within ten seconds of it counts.
- **All moments without a cup:** each spot of the whole film as it is.

**Bars, set before any call:** of the cups a spot is asked about within ten seconds (28 of 36; five more are in a whole look by then, three in neither), at least 32 in 36 named · a thing named in at most 4 of 68 moments without one, as the same share of however many there are · more than 2 of 100 without an answer: no verdict.
**What it can't show:** a real cup, a head that turns (behind each turn no spot has been the same for a minute), and a desk, which this picture hasn't got. A thing that this person really takes or lays down counts as a dream here; each is printed with its second, to be looked at."""
import argparse, base64, concurrent.futures, json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

import cv2
import numpy as np

import quiet_desk as q

OS = pathlib.Path(__file__).resolve().parents[4]
PAGE = OS / "deploy/robots/lamp/thought/one-spot.md"
FROM, UNTIL, SHARE, SHOWN = 1190, 3470, .4, 320
BODY = np.zeros((12, 16), bool); BODY[int(.48 * 12):, int(.32 * 16):int(np.ceil(.86 * 16))] = True
PLACES = {"left": 132, "middle": 194, "right": 252}
COLOURS = {"yellow": (40, 190, 240), "white": (232, 236, 238), "blue": (150, 80, 30)}
TIMES = [180 + 170 * k for k in range(12)]
CUP = re.compile(r"(?i)\b(cup|mug|glass|tumbler|beaker|jug|pitcher)s?\b")
LINE = re.compile(r"^spot · (cup|none) · (\S+) · (\d+) s · (YES|no|\?) · ")


def film(path):
    """A picture a second, 352 by 288 as the corpus has it: where the cups are drawn goes by that, so another size is brought to it. The whole film, or this stretch of it alone."""
    read, out, n = cv2.VideoCapture(path), [], 0
    rate = read.get(5)
    long, shape = read.get(7) / rate, read.get(3) / read.get(4)
    if long < UNTIL - FROM - 5 or UNTIL - FROM + 5 < long < UNTIL - 5 or abs(shape - 352 / 288) > .12:
        sys.exit(f"another film: {long:.0f} s, {shape:.2f} times as wide as high; wanted the whole one, or its seconds {FROM} to {UNTIL} alone, 1.22 (or 1.33)")
    read.set(0, FROM * 1000 if long >= UNTIL - 5 else 0)
    while len(out) < UNTIL - FROM:
        if not read.grab():
            break
        if n >= len(out) * rate:
            p = read.retrieve()[1]
            out.append(p if p.shape[:2] == (288, 352) else cv2.resize(p, (352, 288), interpolation=cv2.INTER_AREA))
        n += 1
    return out


def with_cup(picture, left, colour):
    p, top = picture.copy(), 226
    dark = tuple(int(c * .55) for c in colour)
    cv2.ellipse(p, (left + 42, top + 28), (11, 14), 0, 0, 360, dark, 5, cv2.LINE_AA)
    cv2.fillPoly(p, [np.array([(left, top), (left + 42, top), (left + 38, top + 54), (left + 4, top + 54)])], colour, cv2.LINE_AA)
    cv2.ellipse(p, (left + 21, top + 54), (17, 4), 0, 0, 360, colour, -1, cv2.LINE_AA)
    cv2.ellipse(p, (left + 21, top), (21, 6), 0, 0, 360, tuple(int(c * .85) for c in colour), -1, cv2.LINE_AA)
    cv2.ellipse(p, (left + 21, top), (17, 4), 0, 0, 360, (30, 40, 55), -1, cv2.LINE_AA)
    return p


def with_arm(picture, left):
    p = picture.copy()
    cv2.line(p, (left + 20, 300), (left + 24, 226), (40, 36, 40), 42, cv2.LINE_AA)
    cv2.circle(p, (left + 24, 222), 19, (130, 160, 205), -1, cv2.LINE_AA)
    return p


def cells(picture):
    return q.cells(cv2.cvtColor(picture, cv2.COLOR_BGR2GRAY))


def spots(C, until=None):
    """[(second, second of the last picture looked at, its cells)] asked about, and the seconds of the whole looks."""
    asked, looks, last, seen, w, new = [], [0], C[0], C[0].copy(), [], -99
    at_last = 0
    lain, had = np.zeros((12, 16), int), np.zeros((12, 16), int)
    for t in range(1, until or len(C)):
        mv = np.abs(C[t] - C[t - 1]) >= q.STEP
        had = np.where(mv, np.maximum(had * (lain < 3), lain), had)
        lain = np.where(mv, 0, lain + 1)
        d, due = np.abs(C[t] - last) >= q.STEP, t - looks[-1] >= 10
        inside = (np.abs(C[t] - seen) >= q.STEP) & d & BODY & (lain >= 3) & (had >= 60)
        reason = (d & ~BODY & (lain >= 3)).any()
        # As `before_them.rs`: five seconds apart, and none where a whole look goes anyway.
        if inside.any() and not (due and reason) and t - (asked[-1][0] if asked else -9) >= 5:
            _, them = cv2.connectedComponents(inside.astype(np.uint8), connectivity=8)
            most = them == 1 + np.argmax([(them == n).sum() for n in range(1, them.max() + 1)])
            asked.append((t, at_last, most))
            seen = np.where(most, C[t], seen)
        if not w and (not d.any() or t - looks[-1] < 5):
            continue
        if w and t - w[0] >= 30 or due and reason:
            if due:
                looks.append(t); last, seen, at_last, w = C[t], C[t].copy(), t, []
            continue
        if t - new >= 5 and (not w or q.differs(C[t], C[w[-1]])):
            w.append(t); new = t
    return asked, looks


def cut(picture, spot):
    """`one_spot::window` with the head standing still, and the piece as a small JPEG."""
    small = cv2.resize(picture, (SHOWN, round(picture.shape[0] * SHOWN / picture.shape[1])), interpolation=cv2.INTER_AREA)
    rows, cols = np.where(spot)
    (left, right), (top, low) = (cols.min() / 16, (cols.max() + 1) / 16), (rows.min() / 12, (rows.max() + 1) / 12)
    share = max(SHARE, right - left, low - top)
    x, y = (min(max((a + b - share) / 2, 0), 1 - share) for a, b in ((left, right), (top, low)))
    high, wide = small.shape[:2]
    piece = small[round(y * high):round((y + share) * high), round(x * wide):round((x + share) * wide)]
    piece = cv2.resize(piece, (SHOWN, round(piece.shape[0] * SHOWN / piece.shape[1])), interpolation=cv2.INTER_LINEAR)
    return cv2.imencode(".jpg", piece, [cv2.IMWRITE_JPEG_QUALITY, 75])[1].tobytes()


def jobs(path):
    """[(cup or none, which, second, seconds between, older, newer)], and in which cups a whole look had it within ten seconds."""
    P = film(path)
    C, out, looked = [cells(p) for p in P], [], []
    for t, older, spot in spots(C)[0]:
        out.append(("none", "film", t, t - older, cut(P[older], spot), cut(P[t], spot)))
    for n, (place, left) in enumerate(PLACES.items()):
        for k, at in enumerate(TIMES):
            name, colour = f"{place}-{k + 1}", list(COLOURS.values())[(k + n) % 3]
            new = {t: with_arm(P[t], left) for t in (at - 2, at - 1)} | {t: with_cup(P[t], left, colour) for t in range(at, at + 11)}
            D = [cells(new[t]) if t in new else C[t] for t in range(at + 11)]
            asked, looks = spots(D)
            shown = lambda t: new.get(t, P[t])  # noqa: E731
            looked += [name] * any(at <= t for t in looks)
            out += [("cup", name, t, t - older, cut(shown(older), spot), cut(shown(t), spot)) for t, older, spot in asked if t >= at]
    return out, looked


def ago(seconds):
    """As `pai_msgs::status::ago` says it."""
    return f"{seconds} s ago" if seconds < 60 else f"{seconds // 60} min ago"


def ask(page, apart, older, newer):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    words = f"Two pictures of the same place, the older one first. The one you last wrote down was taken {ago(apart)}, the one you see now {ago(0)}."
    shown = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + base64.b64encode(one).decode()}} for one in (older, newer)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 100,
            "messages": [{"role": "system", "content": page}, {"role": "user", "content": [{"type": "text", "text": words}, *shown, {"type": "text", "text": "\n/no_think"}]}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def mark(kind, answer):
    """YES: the cup named as new or changed; without one, any thing at all. As `one_spot::read` takes the line apart."""
    rows = [row.strip() for row in answer.splitlines() if row.strip() and not row.strip().startswith("```")]
    label = [found[1] for row in rows if (found := re.match(r"\W*spot\W*?:\s*(.*)$", row, re.I))]
    if not (label or rows):
        return "?"
    parts, things = (label or rows)[-1].split(";"), []
    for part in parts:
        word, _, what = part.strip(' "*').partition(",")
        word = word.strip(" .").lower()
        if word in ("new", "changed", "moved", "gone"):
            things.append((word, what))
        elif word not in ("somebody", "nothing", "") and not things:
            return "?"
    if kind == "none":
        return "YES" if things else "no"
    return "YES" if any(word != "gone" and CUP.search(what) for word, what in things) else "no"


def run(all_jobs, looked, asks):
    ended, page = [], PAGE.read_text(encoding="utf-8").strip()
    print(f"{len(all_jobs)} calls · cups that no spot was asked about: {', '.join(unasked(all_jobs)) or 'none'} · cups in a whole look within 10 s: {', '.join(looked) or 'none'}", flush=True)

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return asks(page, *job[3:])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        for (kind, which, t, *_), answer in zip(all_jobs, many.map(one, all_jobs)):
            lines.append(f"spot · {kind} · {which} · {t} s · {mark(kind, answer)} · {' / '.join(answer.split(chr(10)))[:260]}" if answer else f"no answer: {kind} {which} {t} s")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def unasked(all_jobs):
    had = {job[1] for job in all_jobs}
    return [f"{place}-{k}" for place in PLACES for k in range(1, 13) if f"{place}-{k}" not in had]


def verdict(lines):
    got = [found.groups() for found in map(LINE.match, lines) if found]
    lost = sum(line.startswith("no answer") for line in lines)
    named = {which for kind, which, _, said in got if kind == "cup" and said == "YES"}
    cups = {which for kind, which, *_ in got if kind == "cup"}
    calm = [(t, said) for kind, _, t, said in got if kind == "none"]
    dreams = [t for t, said in calm if said == "YES"]
    print(f"\n| | | bar |\n|---|---:|---:|\n| cups named within 10 s, of {len(cups)} asked about | {len(named)} | {len(cups) * 32 / 36:.1f} |\n| a thing named without one, of {len(calm)} moments | {len(dreams)} | {len(calm) * 4 / 68:.1f} |\n| couldn't be read, of {len(got)} | {sum(said == '?' for *_, said in got)} | |")
    for place in PLACES:
        print(f"| cups {place}, of 12 | {sum(which.startswith(place) for which in named)} | |")
    if not calm or not cups or lost > .02 * (len(got) + lost) or any(line.startswith("ended") for line in lines):
        out = f"no verdict: {lost} without an answer"
    else:
        misses = [f"{len(named)} of {len(cups)} cups"] * (len(named) * 36 < 32 * len(cups)) + [f"{len(dreams)} of {len(calm)} dreamt"] * (len(dreams) * 68 > 4 * len(calm))
        out = "MISSED: " + "; ".join(misses) if misses else "HELD"
    print(f"\n**{out}** · dreamt at second {', '.join(dreams) or 'none'} of the stretch (add {FROM} for the film's)")
    return out


def test():
    assert mark("cup", 'spot: "new, a yellow mug at the bottom; somebody, they lean back"') == "YES" == mark("cup", "**spot:** changed, a cup stands there now")
    assert mark("cup", "spot: gone, a cup") == mark("cup", "spot: new, a red bag") == mark("cup", "spot: somebody, they hold a cup") == mark("none", "spot: nothing") == mark("none", 'spot: "somebody, a sleeve"') == "no"
    assert mark("none", "new, a pen") == "YES" and mark("none", "I see a sleeve.") == "?" and mark("none", "") == "?"
    still = [np.full((12, 16), 100.0) for _ in range(140)]
    assert spots(still)[0] == []
    for t in range(100, 140):
        still[t] = still[t].copy(); still[t][10:12, 8:10] = 200
    (t, older, spot), = spots(still)[0]
    assert t == 103 and older == 0 and spot.sum() == 4, "asked about once, as soon as it has lain for three seconds"
    for t in range(0, 100, 2):
        still[t] = still[t].copy(); still[t][10:12, 8:10] = 50
    assert spots(still)[0] == [], "a place where somebody moves all the time"
    made = [("none", "film", t, 9, t, b"") for t in range(43)] + [("cup", f"{place}-{k}", 5, 9, n * 12 + k, b"c") for n, place in enumerate(PLACES) for k in range(1, 13)]

    def lamp(blind=0, dreams=0, mute=0):
        def says(_, __, number, cup):
            if cup:
                return "spot: nothing" if number <= blind else "spot: new, a cup"
            return "" if number < mute else "spot: new, a pen" if number >= 43 - dreams else "spot: somebody, a sleeve"
        return says
    for lamps, word in ((lamp(), "HELD"), (lamp(4), "HELD"), (lamp(5), "MISSED: 31 of 36"), (lamp(0, 2), "HELD"), (lamp(0, 3), "MISSED: 3 of 43"), (lamp(0, 0, 2), "no verdict")):
        assert verdict(run(made, [], lamps)).startswith(word), word
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("film", nargs="?")
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    all_jobs, looked = jobs(given.film)
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        for kind, which, t, _, older, newer in all_jobs:
            for name, one in (("older", older), ("newer", newer)):
                (given.dry / f"{kind}-{which}-{t}-{name}.jpg").write_bytes(one)
        calm = sum(job[0] == "none" for job in all_jobs)
        return print(f"{len(all_jobs)} calls: {calm} moments without a cup, {len(all_jobs) - calm} spots with one\nnever asked about: {', '.join(unasked(all_jobs)) or 'none'}\nin a whole look within 10 s: {', '.join(looked) or 'none'}")
    verdict(run(all_jobs, looked, ask))


if __name__ == "__main__":
    main()
