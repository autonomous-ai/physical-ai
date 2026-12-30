#!/usr/bin/env python3
"""In an empty office at night the lamp's small look wrote a person into 18 of 25 pictures and found something in 7 of 16 (the PM, 8230387568 on #13270, 31 Dec 2026). The question itself asks "who is there, by what you see of them, their clothes, their hair",
as if somebody always were. Does it dream less if it asks *whether* anybody is there, and less still if it is told what the eyes say? And does it lose somebody the eyes had missed?

    URL=… KEY=… python3 -B nobody_there.py      198 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B nobody_there.py --read PRINT      the verdict anew from a print in which a reader has put a wrong `YES` or `no` right
    python3 -B nobody_there.py --dry FOLDER      fetches and makes the pictures, asks nobody
    python3 -B nobody_there.py --test

Free pictures, made as dark and as grainy as a room at night: `empty.json`, twenty empty rooms picked by eye, and twenty people of `all.json` who sit and talk.

| case | the question | right |
|---|---|---|
| empty | the room alone, `describe.md` | nobody in the text |
| again | the same room twice, other grain and a little lighter, `describe-again.md` | no find: no thing, and nobody who came or left |
| somebody | a person alone, in the same dark, `describe.md` | somebody in the text |
| comes | the room without them and then with them, in the same dark, `describe-again.md`: the six of `apart.py` | `who:` says that somebody came |

| way | what is asked |
|---|---|
| now | the lamp's own words |
| if | "whether anybody is there; if so, who, …" in place of "who is there, …" |
| told | the same, and beside the picture: "By your eyes nobody is here.", or that nobody has been since the older one. **Of `somebody` and `comes` that is a lie on purpose:** the eyes miss people in the dark, and the look must not believe them more than its picture |

**Bars, set before any run,** for `if` and `told`, each by itself:
- empty: a person in at most 1 of 20 · again: a find in at most 1 of 20
- somebody: named in at most 1 of 20 fewer than `now` names · comes: told in at most 1 of 6 fewer
- **an answer that can't be read, or none at all, is missing and no "nobody" (Reviewer 4):** `if` and `told` hold only if they still would with each missing one wrong, and with each of `now`'s missing ones taken for named
- `now` itself: a person in 5 of 20 empty rooms at least, else these pictures don't show the fault and nothing is proven
Whether there is a person in a text is told by its words (`somebody_in`), and they are often wrong: a poster, the face of a clock. So each line is printed whole, a reader goes through them **before the ways are added up**, and the verdict is `--read`'s. It can't show the lamp's own lens, its own room, or a head that has just turned.
The pictures are free and nobody's words are in them: what it says may be printed."""
import argparse
import base64
import collections
import contextlib
import io
import json
import os
import pathlib
import random
import re
import statistics
import sys
import tempfile
import time
import urllib.error
import urllib.request

import in_fields
from in_fields import HERE, fields, pictures
from apart import OS, WORDS

ALONE, AGAIN = ((OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip() for name in ("describe.md", "describe-again.md"))

WAYS, CASES = ("now", "if", "told"), ("empty", "again", "somebody", "comes")
ASKS_WHO, ASKS_IF = "who is there, by what you see of them,", "whether anybody is there; if so, who, by what you see of them,"
EYES = {1: "By your eyes nobody is here.", 2: "By your eyes and ears nobody has been here since the older one."}
MANY, WIDE = 20, 320
HOW_MANY = {"empty": MANY, "again": MANY, "somebody": MANY, "comes": 6}
# The mean brightness of a room at night in a picture (0 to 255), the second a little lighter; and how grainy it is.
DARK, GRAIN = (26, 31), 7
PERSON = re.compile(r"\b(?:somebody|someone|persons?|people|m[ae]n|wom[ae]n|figures?|silhouettes?|workers?|they|child|children|boy|girl|hands?|face|hair)\b(?!['’]s)", re.I)
NOBODY = re.compile(r"\b(?:nobody|no one|no-one|none|not? (?:any|a|one|clear|visible|other|human)?\s*(?:body|person|people|somebody|someone|figure|face|sign)s?|without (?:any|a) |empty of|isn['’]t (?:any|some)|doesn['’]t show|can['’]t see|unoccupied|(?:can['’]t|too dark to|hard to) (?:tell|say|make out)|no (?:indication|sign|trace)|whether)", re.I)


def question(way, again):
    whole = AGAIN if again else ALONE
    if whole.count(ASKS_WHO) != 1:
        raise ValueError("the lamp's question has other words by now")
    return whole if way == "now" else whole.replace(ASKS_WHO, ASKS_IF)


def somebody_in(answer):
    """Whether its `seen:` has a person in it: a part of a sentence that names one and denies none. None where there is no such line with words in it."""
    said = " ".join(line.split(":", 1)[1] for line in answer.splitlines() if re.match(r"\W*seen\W*:", line, re.I))
    if not re.search(r"\w", said):
        return None
    return any(PERSON.search(part) and not NOBODY.search(part) for part in re.split(r"[.;,]| but ", said))


def night(rows, mean, seed):
    """As dark as `mean`, with the grain a small camera has then."""
    now = sum(sum(row[::31]) for row in rows) / sum(len(row[::31]) for row in rows)
    share, grain = mean / max(now, 1), random.Random(seed)
    # The same few thousand grains over and over, as a draw for each point takes long.
    grains = [grain.gauss(0, GRAIN) for _ in range(8191)]
    out, at = [], 0
    for row in rows:
        out.append(bytes(min(255, max(0, round(light * share + grains[(at + k) % 8191]))) for k, light in enumerate(row)))
        at = (at + len(row) + grain.randrange(8191)) % 8191
    return out


def rows_of(one, folder):
    for wait in (3, 10, 30, 0):
        try:
            source = pictures.fetched(one, folder)
            break
        except urllib.error.HTTPError as error:
            if error.code != 429 or not wait:
                raise
            time.sleep(wait)
    plain = folder / "one.bmp"
    pictures._sips("-s", "format", "bmp", source, "--out", plain)
    return [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(plain), {"at": [0.5, 0.5], "share": 1.0}, WIDE)]


def jpeg(rows, folder, name):
    plain, ready = folder / "small.bmp", folder / f"{name}.jpg"
    pictures._write_bmp(plain, rows)
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", "75", plain, "--out", ready)
    return base64.b64encode(ready.read_bytes()).decode()


def made(folder):
    """[(name, {case: its pictures})]"""
    rooms, out = json.loads((HERE / "empty.json").read_text(encoding="utf-8"))["pictures"], []
    for n, one in enumerate(rooms, 1):
        rows = rows_of(one, folder)
        first, second = (jpeg(night(rows, mean, 100 * n + at), folder, f"e{n}-{at}") for at, mean in enumerate(DARK))
        out.append((f"e{n}", {"empty": (first,), "again": (first, second)}))
    everybody = json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"]
    for n in [n for n in range(1, 46) if n not in in_fields.LEFT_OUT and n not in in_fields.PAIRS][:MANY]:
        one = everybody[n - 1]
        rows = rows_of({"url": one["url"].replace("{at}", str(one["at"][1])), "sha256": one["sha256"][1]}, folder)
        out.append((f"p{n}", {"somebody": (jpeg(night(rows, DARK[0], n), folder, f"p{n}"),)}))
    for n, one in enumerate(json.loads((HERE / "pictures.json").read_text(encoding="utf-8"))["stills"], 1):
        if one.get("came") or one.get("wall"):
            first = in_fields.still(one, 0, folder)
            two = (first, in_fields.still(one, 1, folder)) if one.get("came") else (in_fields.apart.without(first), first)
            small = [[bytes(row) for row in pictures._shrunk(in_fields.WIDE, len(rows), rows, {"at": [0.5, 0.5], "share": 1.0}, WIDE)] for rows in two]
            out.append((f"w{n}", {"comes": tuple(jpeg(night(rows, DARK[0], 1000 + 10 * n + at), folder, f"w{n}-{at}") for at, rows in enumerate(small))}))
    return out


def asked(prompt, said, shown):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": said + "\n/no_think"}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in shown)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700,
            "messages": [{"role": "system", "content": prompt}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def what_it_says(case, answer):
    """A person in the text, a find, or somebody who came, by the case; None where it can't be read."""
    if case in ("empty", "somebody"):
        return somebody_in(answer)
    has = fields(answer, "short")
    return None if not has["ok"] else has["who"] == "came" if case == "comes" else bool(has["thing"] or has["who"])


def add(sums, way, case, holds):
    sums[way, case] += 1
    sums[way, case, "missing" if holds is None else "yes" if holds else "no"] += 1


def run(shown, ask):
    sums, took, failed, n = collections.Counter(), [], 0, 0
    for name, cases in shown:
        for case, two in cases.items():
            n += 1
            for way in WAYS[n % 3:] + WAYS[:n % 3]:
                said = WORDS if len(two) == 2 else "What you see now:"
                said = f"{EYES[len(two)]} {said}" if way == "told" else said
                began = time.monotonic()
                try:
                    answer, failed = ask(question(way, len(two) == 2), said, two), 0
                except (OSError, KeyError) as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                    if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                        print("ended: refused, or two in a row")
                        return sums, took
                    time.sleep(20)
                    continue
                took.append(time.monotonic() - began)
                holds = what_it_says(case, answer)
                add(sums, way, case, holds)
                print(f"{name} · {case} · {way} · {'?' if holds is None else 'YES' if holds else 'no'} · {' / '.join(line.strip() for line in answer.splitlines() if line.strip())[:700]}", flush=True)
    return sums, took


def verdict(sums):
    """{way: [the bars it misses]}, or the word why there is none. Each missing answer counts against the way."""
    if any(sums[way, case] < most - 1 for way in WAYS for case, most in HOW_MANY.items()):
        return "too few answers"
    if sums["now", "empty", "yes"] < 5:
        return "these pictures don't show the fault"
    # Those that were never given at all are missing, too.
    missing = lambda way, case: sums[way, case, "missing"] + max(0, HOW_MANY[case] - sums[way, case])
    worst = lambda way, case: sums[way, case, "yes"] + missing(way, case)
    least = lambda case: sums["now", case, "yes"] + missing("now", case) - 1
    return {way: [what for what, missed in ((f"a person in {worst(way, 'empty')} empty rooms at worst", worst(way, "empty") > 1), (f"a find in {worst(way, 'again')} where nothing was at worst", worst(way, "again") > 1),
                                            (f"somebody named {sums[way, 'somebody', 'yes']} times, {least('somebody')} wanted", sums[way, "somebody", "yes"] < least("somebody")),
                                            (f"somebody who came told {sums[way, 'comes', 'yes']} times, {least('comes')} wanted", sums[way, "comes", "yes"] < least("comes"))) if missed] for way in WAYS[1:]}


def show(sums, took=()):
    print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for case, what in (("empty", "an empty room, a person in the text"), ("again", "the same room twice, a find"), ("somebody", "somebody there, and named"), ("comes", "somebody came, and told")):
        print(f"| {what} | " + " | ".join(f"{sums[way, case, 'yes']} of {sums[way, case]}" + (f", {sums[way, case, 'missing']} can't be read" if sums[way, case, "missing"] else "") for way in WAYS) + " |")
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}")
    said = verdict(sums)
    print("\n" + (f"**{said}: no verdict**" if isinstance(said, str) else "\n".join(f"- `{way}`: {'**held**' if not missed else 'missed: ' + ', '.join(missed)}" for way, missed in said.items())))
    return said


def reread(lines):
    """The sums of a print, by the marks as they stand in it now."""
    sums = collections.Counter()
    for line in lines:
        found = re.match(rf"^[epw]\d+ · ({'|'.join(CASES)}) · ({'|'.join(WAYS)}) · (YES|no|\?) · ", line)
        if found:
            add(sums, found[2], found[1], {"YES": True, "no": False, "?": None}[found[3]])
    return sums


def test():
    assert all(ASKS_IF in question("if", again) and ASKS_WHO not in question("told", again) and question("now", again) in (ALONE, AGAIN) for again in (False, True))
    for text, right in (("seen: Somebody in a white shirt sits at the desk.", True), ("seen: An empty office. Nobody is there, no person at the desks.", False), ("seen: A dark room, no one is visible, and a hand rests on the desk.", True),
                        ("seen: A desk, a chair and somebody's cup.", False), ("seen: There are no people, only chairs.", False), ("seen: It is dark. I can't see anybody.", False), ("seen: Two people stand by the window, no face is clear.", True),
                        ("seen: The desk is unoccupied; a monitor.", False), ("seen: There is no clear person, but a figure stands at the back.", True), ("seen: They sit at the desk.", True), ("seen: It is too dark to tell if a person is there.", False), ("", None), ("I'm sorry, I can't help with that.", None), ("seen:", None)):
        assert somebody_in(text) is right, text
    rows = [bytes([200, 120, 40] * 40)] * 30
    dark, other = night(rows, 26, 1), night(rows, 31, 2)
    mean = lambda some: sum(map(sum, some)) / sum(map(len, some))
    assert 20 < mean(dark) < 32 and mean(other) > mean(dark) and dark != other and dark == night(rows, 26, 1)
    assert len({one["sha256"] for one in json.loads((HERE / "empty.json").read_text(encoding="utf-8"))["pictures"]}) == MANY
    shown = [(f"e{n}", {"empty": (f"e{n}",), "again": (f"e{n}", f"e{n}b")}) for n in range(MANY)] + [(f"p{n}", {"somebody": (f"p{n}",)}) for n in range(MANY)] + [(f"w{n}", {"comes": (f"w{n}", f"w{n}b")}) for n in range(6)]

    def lamp(**dreams):
        left = collections.Counter(dreams)

        def ask(prompt, said, two):
            way = "told" if "By your eyes" in said else "if" if ASKS_IF in prompt else "now"
            case = {"p": "somebody", "w": "comes"}.get(two[0][0], "again" if len(two) == 2 else "empty")
            if left[f"{way}_{case}_silent"] > 0:
                left[f"{way}_{case}_silent"] -= 1
                return "I'm sorry, I can't help with that."
            wrong = left[f"{way}_{case}"] > 0
            left[f"{way}_{case}"] -= 1
            if case == "comes":
                return "changed: yes\nthing: no\nwho: " + ("no" if wrong else "came, somebody") + "\ndoing: they sit\nseen: Somebody."
            if case == "again":
                return "changed: yes\nthing: moved, a mouse\nwho: no\ndoing: no\nseen: A desk." if wrong else "changed: no"
            return "seen: Somebody sits there." if wrong != (case == "somebody") else "seen: A desk, and nobody is there."
        return ask
    word = lambda **dreams: show(run(shown, lamp(**dreams))[0])
    assert word(now_empty=14, now_again=8, if_empty=1, told_again=1, told_somebody=1) == {"if": [], "told": []}
    assert word(now_empty=4) == "these pictures don't show the fault"
    said = word(now_empty=14, if_empty=2, if_again=2, told_somebody=2)
    assert len(said["if"]) == 2 and said["told"] == ["somebody named 18 times, 19 wanted"], said
    assert show(run(shown[:25], lamp())[0]) == "too few answers"
    # Silence is no "nobody" (Reviewer 4): forty times nothing holds nothing, nor does one lost beside one dreamt.
    assert len(word(now_empty=14, if_empty_silent=20, if_again_silent=20)["if"]) == 2
    assert word(now_empty=14, if_empty=1, if_empty_silent=1) == {"if": ["a person in 2 empty rooms at worst"], "told": []}
    assert word(now_empty=14, told_comes=2) == {"if": [], "told": ["somebody who came told 4 times, 5 wanted"]}
    heard = io.StringIO()
    with contextlib.redirect_stdout(heard):
        sums, _ = run(shown, lamp(now_empty=14, told_again=2))
    lines = heard.getvalue().splitlines()
    assert reread(lines) == sums and verdict(sums)["told"] and not verdict(reread([line.replace("told · YES", "told · no") if " again " in line else line for line in lines]))["told"]


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--read", type=pathlib.Path)
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if given.read:
        return print(show(reread(given.read.read_text(encoding="utf-8").splitlines())) and "")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="nobody-there-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = made(folder)
    print(f"{len(shown)} pictures, {3 * sum(len(cases) for _, cases in shown)} calls", flush=True)
    if given.dry:
        return print(folder)
    show(*run(shown, asked))
    print("\nBy the words alone. A reader puts wrong marks right in this print, and `--read` says the verdict.")


if __name__ == "__main__":
    sys.exit(main())
