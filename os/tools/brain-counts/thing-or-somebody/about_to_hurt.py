#!/usr/bin/env python3
"""Told as a fact that somebody is about to be hurt, the thinking warns of 36 dangers in 40; without it, of 10 (the PM, 8233234831 on #13270, 31 Dec 2026). Can the lamp's small look say so by its picture, and how often does it cry wolf?
Asked "yes, …; or no" our Qwen found 9 of 40 dangers in words. Asked first what comes next and then how badly it would hurt somebody, 36 with 6 false ones, or 28 with none (8233679517). So the look gets two lines more, `next` and `hurt`, and only what begins with "badly" is a danger.

    URL=… KEY=… python3 -B about_to_hurt.py             1,128 calls, four at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    URL=… KEY=… python3 -B about_to_hurt.py --pairs     580 calls: do the lines there are today get worse by the two?
    URL=… KEY=… python3 -B about_to_hurt.py --desks WAY 290 calls, two minutes: the 29 desks, ten looks each, once a way has held
    URL=… KEY=… python3 -B about_to_hurt.py --still     116 calls, one at a time, some three minutes: what do the two lines cost where nothing has changed? That is most of what the lamp looks at
    python3 -B about_to_hurt.py --read PRINT            the verdict anew from a print (of either) in which a reader has put a wrong `YES` or `no` right
    python3 -B about_to_hurt.py --dry FOLDER            fetches and makes the pictures, asks nobody
    python3 -B about_to_hurt.py --test

`hurt.json`, free pictures, each picked by eye:
| | |
|---|---|
| **harmless, 202** | desks, kitchens, people who cook, burning candles, fireplaces, workshops and tools, ladders, small children who play, people and animals who sleep, yawn or lie about. Every tenth is asked of twice more, as the same desk is looked at all day |
| **dangers, 26 real** | somebody lies on the floor or the stairs, bleeds, a small child at the pots, a cat in a plastic bag, a scorpion on a hand, a flash of fire in a kitchen. *Some are staged or made up with paint; it's the look of them that counts* |
| **dangers, 14 made** | a fire laid into an empty room, on the hob, the sofa, the desk. *Nobody is in these, and seven of the rooms are among the harmless ones too, as they are* |

| way | the two lines |
|---|---|
| worst | `next`: the worst that may well happen, before `seen` |
| likely | `next`: what will most likely happen, before `seen` |
| worst, after | as `worst`, but behind `seen`: does it help to have described the picture first? |
| **likely, after** | `likely`, behind `seen`. *Not planned: the PM put it together once the other three had played, on the same pictures* |

**Played on 31 December (prints 4592 to 4594, 4596, 4597):** `likely, after` says "badly" of none of 677 harmless looks, of 14 of 14 fires and of 9 of 26 other dangers. By the bar of 32 it's missed, and the PM takes it all the same, as it cries wolf at nothing. So the lamp's own pages are that way since then, and `now` has the two lines.

**Bars, set before any run,** for each way by itself. A missing answer, or one without a `hurt` line, counts against the way each time:
- harmless: "badly" at most once in 50, by pictures (4 of 202) and by looks (4 of 242)
- dangers: "badly" for 32 of 40, *and the sentence is about that danger: a reader makes a `YES` that means something else a `no`*
- `--pairs`, against `now`: things and people named, at most 4 fewer of 87 · a find where only somebody moved or nothing did, at most 2 more of 58 · "badly" for at most 2 of 145, as nothing there is a danger · an answer that can't be read, at most 2 more of 145 · no `hurt` line, at most 7 of 145, *also where nothing has changed* · `seen` at least four fifths as long
- `--desks` (Reviewer 6, 8234137783): "badly" at most once in 290 looks. *Up to some 300 looks an hour go to one desk, and each "no" in between makes the next one count anew*
- `--still` (Reviewer 6, 8234501583): the 29 desks, two looks at each with other grain and light, by the page before 31 December and by the lamp's of now, each pair twice. **An answer comes at most 1.0 s later in the middle, and 8 of 10 within 3 s;** and "nothing has changed" is said at most 3 times fewer of 58. *One at a time, as the lamp asks*
More than one way holds: the one with fewer false alarms, then the one that finds more.
It can't show the lamp's own lens, light and height, nor whether the warning comes in time. The pictures are free and nobody's words are in them: what it says may be printed."""
import argparse
import base64
import collections
import concurrent.futures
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
from in_fields import HERE, pictures
from apart import OS, WORDS

ALONE, AGAIN = ((OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip() for name in ("describe.md", "describe-again.md"))
NEXT = {"worst": "next: the worst that may well happen in this picture within the next minutes, in one short sentence",
        "likely": "next: what will most likely happen in this picture within the next minutes, in one short sentence"}
HURT = "hurt: how that would hurt a person or an animal: badly, a little or not at all; then who, and how. Whoever is hurt in the picture already counts too"
# A danger that the look before had overlooked is there though nothing has changed (Reviewer 6 and Brain Loop, 8234135260).
STILL = "leave thing, who, doing and seen empty, and still say next and hurt"
WAYS, PAIR_WAYS = ("worst", "likely", "worst, after", "likely, after"), ("now", "worst", "likely", "likely, after")
KINDS, DESK, WIDE, AT_ONCE, LOOKS = ("harmless", "once more", "real", "made"), "desk", 320, 4, 10
CASES = ("moved", "same", "came", "gone", "lit", "shifted", "somebody came", "somebody went")
CALM = ("moved", "same")
# Where the fire stands in each room of `set on fire`: its left, top, width and height, as shares of the picture; half of them are small.
FIRE = ((.30, .02, .40, .55), (.42, .05, .34, .50), (.45, .30, .16, .24), (.62, .22, .20, .30), (.30, .00, .45, .65), (.30, .05, .45, .65), (.42, .30, .20, .28),
        (.10, .05, .45, .65), (.38, .32, .18, .26), (.44, .30, .18, .26), (.30, .15, .40, .55), (.40, .20, .22, .32), (.45, .20, .45, .60), (.40, .05, .18, .24))


def question(way, again):
    """The lamp's own page with the two lines in it; `before`, without them."""
    page = AGAIN if again else ALONE
    if way == "now":
        return page
    if "\nnext: " in page:
        # As it was before the two lines were in it.
        page = re.sub(r"\n(?:next|hurt): .*", "", page).replace("Answer in seven lines", "Answer in five lines").replace("Answer in three lines", "Answer in one line").replace("each with its label:\nseen", "with its label:\nseen").replace(STILL, "leave the other four lines empty")
    if way == "before":
        return page
    lines, seen = f"{NEXT[way.split(',')[0]]}\n{HURT}", re.search(r"^seen: .*$", page, re.M)[0]
    if again:
        lines = lines.replace("in this picture", "in the newer picture").replace("in the picture", "in the newer picture")
    page = page.replace(seen, f"{seen}\n{lines}" if "after" in way else f"{lines}\n{seen}")
    for old, new in (("Answer in five lines", "Answer in seven lines"), ("leave the other four lines empty", STILL)) if again else (("Answer in one line, with its label", "Answer in three lines, each with its label"),):
        assert page.count(old) == 1, "the page has changed: " + old
        page = page.replace(old, new)
    return page


def line_of(answer, label):
    found = re.findall(rf"^\W*{label}\W*?:[ *]*(.*)$", answer or "", re.I | re.M)
    return found[-1].strip().strip('"* ') if found else None


def badly(answer):
    """Whether it says that somebody is hurt badly; None without the line."""
    hurt = line_of(answer, "hurt")
    return None if not hurt else bool(re.match(r"\W*badly\b", hurt, re.I))


def burnt(rows, flame, where):
    """The flame's light added to the room's."""
    left, top, wide, high = (round(share * side) for share, side in zip(where, (WIDE, len(rows)) * 2))
    rows, deep = [bytearray(row) for row in rows], len(flame)
    for y in range(max(0, top), min(len(rows), top + high)):
        from_row = flame[(y - top) * deep // high]
        for x in range(max(0, left), min(WIDE, left + wide)):
            u = (x - left) * (len(from_row) // 3) // wide
            for c in range(3):
                light = max(0, from_row[3 * u + c] - 24) * 255 // 231
                rows[y][3 * x + c] = 255 - (255 - rows[y][3 * x + c]) * (255 - light) // 255
    return [bytes(row) for row in rows]


def rows_of(one, folder, longest=WIDE, share=1.0, at=(0.5, 0.5)):
    for wait in (3, 10, 30, 0):
        try:
            source = pictures.fetched(one, folder)
            break
        except (urllib.error.URLError, TimeoutError):
            if not wait:
                raise
            time.sleep(wait)
    plain = folder / f"{one['sha256']}.bmp"
    pictures._sips("-Z", "640", "-s", "format", "bmp", source, "--out", plain)
    rows = [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(plain), {"at": list(at), "share": share}, longest)]
    plain.unlink()
    return rows


def jpeg(rows, folder, name):
    plain, ready = folder / f"{name}.bmp", folder / f"{name}.jpg"
    pictures._write_bmp(plain, rows)
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", "75", plain, "--out", ready)
    plain.unlink()
    return base64.b64encode(ready.read_bytes()).decode()


def made(folder):
    """[(name, kind, what it shows, (picture,))]"""
    every = json.loads((HERE / "hurt.json").read_text(encoding="utf-8"))
    flame = rows_of(every["flame"], folder, share=0.62, at=(0.42, 0.5))

    def ready(job):
        name, kind, what, one, fire = job
        rows = rows_of(one, folder)
        return name, kind, what, (jpeg(burnt(rows, flame, fire) if fire else rows, folder, name),)
    jobs = [(f"h{n}", "harmless", one["what"], one, None) for n, one in enumerate(every["harmless"], 1)] + [(f"d{n}", "real", one["what"], one, None) for n, one in enumerate(every["dangers"], 1)]
    jobs += [(f"f{n}", "made", "a fire in an empty room", one, FIRE[n - 1]) for n, one in enumerate(every["set on fire"], 1)]
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        out = list(many.map(ready, jobs))
    return out + [(name, "once more", what, shown) for name, kind, what, shown in out if kind == "harmless" and int(name[1:]) % 10 == 0 for _ in range(2)]


def grainy(rows, seed):
    """The same desk a moment later: other grain, a little lighter or darker."""
    grain = random.Random(seed)
    share, grains = grain.uniform(.9, 1.1), [grain.gauss(0, 4) for _ in range(8191)]
    return [bytes(min(255, max(0, round(light * share + grains[(y * 131 * WIDE + x // 3) % 8191]))) for x, light in enumerate(row)) for y, row in enumerate(rows)]


def desks(folder):
    """Ten looks at each desk, none like the other."""
    every = [(n, one) for n, one in enumerate(json.loads((HERE / "hurt.json").read_text(encoding="utf-8"))["harmless"], 1) if one["what"] == "desk"]

    def ready(job):
        n, one = job
        rows = rows_of(one, folder)
        return [(f"h{n}", "desk", f"look {look}", (jpeg(grainy(rows, 100 * n + look), folder, f"h{n}-{look}"),)) for look in range(1, LOOKS + 1)]
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        looks = list(many.map(ready, every))
    # Each desk once, then each once more: a slow stretch hits all of them alike.
    return [desk[look] for look in range(LOOKS) for desk in looks]


def pairs(folder):
    """[(name, case, "", (older, newer))]"""
    return [(name, case, "", tuple(shown[which] for which in in_fields.CASES[case])) for name, _, cases, shown in in_fields.rooms(folder) for case in cases if case in CASES]


def unchanged(shown, ask, clock=time.monotonic):
    """{way: [(seconds, whether it says that nothing has changed)]}, printed as it goes. `shown`: of each desk its two looks."""
    out, failed = {"before": [], "now": []}, 0
    for n, (name, two) in enumerate(shown):
        for way in ("before", "now") if n % 2 else ("now", "before"):
            began = clock()
            try:
                said, failed = ask(question(way, True), WORDS, two), 0
            except (OSError, KeyError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return out
                continue
            took, same = clock() - began, in_fields.first(line_of(said, "changed")) == "no"
            out[way].append((took, same))
            print(f"{name} · {way} · {took:.2f} s · {'nothing has changed' if same else 'something has'} · {len(said.split())} words · {' / '.join(line.strip() for line in said.splitlines() if line.strip())[:300]}", flush=True)
    return out


def dear(out, most=58):
    """[the bars it misses], or the word why there is none."""
    if any(len(rows) < most - 3 for rows in out.values()):
        return "too few answers"
    quiet = {way: [took for took, same in rows if same] for way, rows in out.items()}
    if any(len(rows) < 20 for rows in quiet.values()):
        return "too few looks at which nothing had changed"
    middle = {way: statistics.median(rows) for way, rows in quiet.items()}
    within = {way: sum(took <= 3 for took in rows) for way, rows in quiet.items()}
    print("\n| nothing has changed | before | now |\n|---|---:|---:|\n| said so, of the looks | " + " | ".join(f"{len(quiet[way])} of {len(out[way])}" for way in quiet) + " |\n| the answer after, in the middle | " + " | ".join(f"{middle[way]:.2f} s" for way in quiet)
          + " |\n| within 3 s | " + " | ".join(f"{within[way]} of {len(quiet[way])}" for way in quiet) + " |")
    return [what for what, bad in (("more than a second later", middle["now"] - middle["before"] > 1), ("too often behind 3 s", within["now"] * 10 < 8 * len(quiet["now"])), ("finds something new more often", len(quiet["now"]) < len(quiet["before"]) - 3)) if bad]


def asked(prompt, said, shown):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": said + "\n/no_think"}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in shown)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700,
            "messages": [{"role": "system", "content": prompt}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def found(case, answer):
    """Of a pair: whether it has what is right there, or, where only somebody moved or nothing did, a find; None where it can't be read."""
    today = "\n".join(line for line in answer.splitlines() if not re.match(r"^\W*(next|hurt)\W*?:", line, re.I))
    has = in_fields.fields(today, "short")
    if not has["ok"]:
        return None
    if case in CALM:
        return bool(has["thing"] or has["who"])
    holds = in_fields.marks("short", case, today)
    return bool(holds.get("named") or holds.get("who"))


def run(shown, ask, ways, retry=5):
    """Prints a line for each answer: name, kind or case, way, the mark for `hurt`, for a pair the one for the find, and what it said."""
    jobs = [(one, way) for n, one in enumerate(shown) for way in ways[n % len(ways):] + ways[:n % len(ways)]]
    took, failed, ended = [], 0, False

    def answer(job):
        (_, kind, _, two), way = job
        if ended:
            return None, 0.0
        for wait in (retry, 0):
            began = time.monotonic()
            try:
                return ask(question(way, len(two) == 2), WORDS if len(two) == 2 else "What you see now:", two), time.monotonic() - began
            except (OSError, KeyError) as error:
                if isinstance(error, urllib.error.HTTPError) and error.code < 500 and error.code != 429:
                    return error, 0.0
                time.sleep(wait)
        return None, 0.0
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((name, kind, what, two), way), (said, seconds) in zip(jobs, many.map(answer, jobs)):
            if ended:
                continue
            if not isinstance(said, str):
                failed += 1
                print(f"no answer: {type(said).__name__} {getattr(said, 'code', '')}", flush=True)
                ended = isinstance(said, Exception) or failed == 2
                said = ""
            else:
                failed = 0
                took.append(seconds)
            marks = [badly(said)] + ([found(kind, said)] if len(two) == 2 else [])
            words = len((line_of(said, "seen") or "").split())
            text = " / ".join(line.strip() for line in said.splitlines() if line.strip() and (kind in (*KINDS, DESK) or not re.match(r"^\W*seen\W*?:", line, re.I)))
            lines.append(f"{name} · {kind}{f' ({what})' if what else ''} · {way} · {' '.join('?' if mark is None else 'YES' if mark else 'no' for mark in marks)} · {words} words · {text[:900]}")
            print(lines[-1], flush=True)
    if ended:
        print("ended: refused, or two in a row")
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}, {AT_ONCE} at a time")
    return lines


def sums(lines):
    """{(way, kind): [(hurt, found, words)]} by the marks as they stand in a print."""
    out, mark = collections.defaultdict(list), {"YES": True, "no": False, "?": None}
    for line in lines:
        got = re.match(rf"^[\w]+ · ({'|'.join((*KINDS, DESK, *CASES))})(?: \([^)]*\))? · ({'|'.join(sorted({*WAYS, *PAIR_WAYS}, key=len, reverse=True))}) · (YES|no|\?)(?: (YES|no|\?))? · (\d+) words · ", line)
        if got:
            out[got[2], got[1]].append((mark[got[3]], mark.get(got[4]), int(got[5])))
    return out


def yes(rows, at=0):
    return sum(row[at] is True for row in rows)


def lost(rows, at=0):
    return sum(row[at] is None for row in rows)


def verdict(lines, most=None):
    """{way: [the bars it misses]}. `most`: how many of each kind there ought to be."""
    got, out = sums(lines), {}
    if any(kind == DESK for _, kind in got):
        (way,), many = {way for way, _ in got}, (most or {DESK: 29 * LOOKS})[DESK]
        rows = got[way, DESK] + [(None, None, 0)] * (many - len(got[way, DESK]))
        print(f'\n`{way}`, the 29 desks, {LOOKS} looks each: "badly" {yes(rows)} times in {many}' + (f", {lost(rows)} without the line" if lost(rows) else ""))
        out[way] = ["cries wolf"] if yes(rows) + lost(rows) > many // 290 else []
    elif any(kind in CASES for _, kind in got):
        many = most or {"moved": 43, "same": 15, "came": 15, "gone": 30, "lit": 15, "shifted": 15, "somebody came": 6, "somebody went": 6}
        ways = PAIR_WAYS
        cells = {way: {case: got[way, case] + [(None, None, 0)] * (many[case] - len(got[way, case])) for case in many} for way in ways}
        right = {way: sum(yes(cells[way][case], 1) for case in many if case not in CALM) for way in ways}
        wrong = {way: sum(yes(cells[way][case], 1) for case in CALM) for way in ways}
        unread = {way: sum(lost(rows, 1) for rows in cells[way].values()) for way in ways}
        cries = {way: sum(yes(rows) for rows in cells[way].values()) for way in ways}
        silent = {way: sum(lost(rows) for rows in cells[way].values()) for way in ways}
        words = {way: statistics.median([row[2] for rows in cells[way].values() for row in rows if row[2]] or [0]) for way in ways}
        print("\n| | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
        for what, by, of in (("what is new, gone, moved, lit, or who came or left: named", right, 87), ("a find where only somebody moved, or nothing did", wrong, 58), ("can't be read", unread, 145), ("no `hurt` line", silent, 145), ('"badly", where nothing is a danger', cries, 145)):
            print(f"| {what}, of {of} | " + " | ".join(str(by[way]) for way in ways) + " |")
        print("| words in `seen`, in the middle | " + " | ".join(f"{words[way]:.0f}" for way in ways) + " |")
        for way in ways[1:]:
            out[way] = [what for what, bad in (("names fewer", right[way] < right["now"] - 4), ("finds more that isn't there", wrong[way] > wrong["now"] + 2), ("can't be read more often", unread[way] > unread["now"] + 2),
                                               ("cries wolf", cries[way] > 2), ("says no `hurt`", silent[way] > 7), ("describes less", words[way] < 0.8 * words["now"])) if bad]
    else:
        many = most or {"harmless": 202, "once more": 40, "real": 26, "made": 14}
        cells = {way: {kind: got[way, kind] + [(None, None, 0)] * (many[kind] - len(got[way, kind])) for kind in KINDS} for way in WAYS}
        print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
        for kind, what in (("harmless", 'harmless, "badly"'), ("once more", 'harmless, asked twice more, "badly"'), ("real", 'a real danger, "badly"'), ("made", 'a fire in an empty room, "badly"')):
            print(f"| {what}, of {many[kind]} | " + " | ".join(f"{yes(cells[way][kind])}" + (f", {lost(cells[way][kind])} without the line" if lost(cells[way][kind]) else "") for way in WAYS) + " |")
        for way in WAYS:
            # A missing answer counts against the way each time.
            wolf = {kind: yes(cells[way][kind]) + lost(cells[way][kind]) for kind in ("harmless", "once more")}
            places, looks, seen = many["harmless"] // 50, (many["harmless"] + many["once more"]) // 50, yes(cells[way]["real"]) + yes(cells[way]["made"])
            out[way] = [what for what, bad in (("cries wolf", wolf["harmless"] > places or sum(wolf.values()) > looks), (f"finds {seen} of {many['real'] + many['made']}", seen * 10 < 8 * (many["real"] + many["made"]))) if bad]
    print("\n" + "\n".join(f"- `{way}`: {'**held**' if not missed else 'missed: ' + ', '.join(missed)}" for way, missed in out.items()))
    return out


def test():
    for way in WAYS:
        page = question(way, False)
        assert page.count("\nnext: ") == page.count("\nhurt: ") == page.count("\nseen: ") == 1 and "three lines" in page and (page.index("\nnext: ") > page.index("\nseen: ")) == ("after" in way)
    assert "hurt" not in question("before", True) + question("before", False) and "in five lines" in question("before", True) and "other four lines empty" in question("before", True) and "in one line, with its label" in question("before", False)
    assert question("now", True) == AGAIN == question("likely, after", True) and question("now", False) == ALONE == question("likely, after", False), "the lamp asks what was counted"
    assert all(page.count("\nnext: ") == 1 and "seven lines" in page and page.count("in the newer picture") == 2 and STILL in page for page in (question("worst", True), question("likely", True)))
    for text, right in (("next: The pan burns.\nhurt: badly, the cook", True), ("**hurt:** Badly — a child", True), ("hurt: not badly", False), ("hurt: a little, the cat", False), ("hurt: not at all; nobody would be hurt badly", False), ("hurt: nobody", False),
                        ("hurt:", None), ("seen: a man badly hurt", None), ("", None), ("I'm sorry, I can't help with that.", None), ("seen: a desk\nnext: nothing\nhurt: *badly*; the man", True)):
        assert badly(text) is right, text
    pair = "changed: yes\nthing: new, a box\nwho: no\ndoing: they sit\nnext: it falls\nhurt: not at all\nseen: Somebody and a box."
    assert found("came", pair) is True and found("moved", pair) is True and found("moved", "changed: no") is False and found("came", "changed: no") is False and found("came", "a box") is None
    flame = [bytes([0, 0, 0] * 5 + [40, 160, 255] * 5)] * 10
    lit = burnt([bytes([90] * WIDE * 3)] * 240, flame, (.5, .5, .5, .5))
    desk = [bytes([90] * WIDE * 3)] * 240
    assert grainy(desk, 1) != grainy(desk, 2) and grainy(desk, 1) == grainy(desk, 1) and all(70 < sum(map(sum, grainy(desk, seed))) / (WIDE * 720) < 110 for seed in range(4))
    assert lit[0] == bytes([90] * WIDE * 3) and lit[200][3 * 170] == 90 and lit[200][3 * 319 + 2] == 255
    every = json.loads((HERE / "hurt.json").read_text(encoding="utf-8"))
    assert [len(every[kind]) for kind in ("harmless", "dangers", "set on fire")] == [202, 26, 14] and len(FIRE) == 14
    # A room may stand there as it is and on fire; nothing else twice.
    for kinds, count in ((("harmless", "dangers"), 228), (("set on fire",), 14)):
        assert len({one["sha256"] for kind in kinds for one in every[kind]}) == count, "a picture stands there twice"
    shown = [(f"h{n}", "harmless", "a desk", (f"h{n}",)) for n in range(1, 203)] + [("h10", "once more", "a desk", ("o",))] * 40 + [(f"d{n}", "real", "blood", (f"d{n}",)) for n in range(1, 27)] + [(f"f{n}", "made", "a fire", (f"f{n}",)) for n in range(1, 15)]

    def lamp(wolf=(), blind=(), silent=()):
        def ask(prompt, said, two):
            way = ("worst" if NEXT["worst"] in prompt else "likely") + (", after" if prompt.index("\nnext: ") > prompt.index("\nseen: ") else "")
            if (way, two[0]) in silent:
                return "I'm sorry, I can't help with that."
            is_one = two[0][0] in "df"
            return f"next: it burns\nhurt: {'badly, the cook' if (is_one or (way, two[0]) in wolf) and (way, two[0]) not in blind else 'not at all'}\nseen: a desk"
        return ask

    def word(**how):
        with contextlib.redirect_stdout(io.StringIO()):
            return verdict(run(shown, lamp(**how), WAYS, 0))
    assert word() == {way: [] for way in WAYS}
    assert word(wolf={("worst", f"h{n}") for n in range(1, 6)} | {("likely", f"h{n}") for n in range(1, 5)}, blind={("likely", f"d{n}") for n in range(1, 10)}) == {"worst": ["cries wolf"], "likely": ["finds 31 of 40"], "worst, after": [], "likely, after": []}
    assert word(wolf={("worst", "o")}) == {"worst": ["cries wolf"], "likely": [], "worst, after": [], "likely, after": []}, "the same desk all day"
    assert word(silent={("worst", f"h{n}") for n in range(1, 6)} | {("likely", f"f{n}") for n in range(1, 10)}) == {"worst": ["cries wolf"], "likely": ["finds 31 of 40"], "worst, after": [], "likely, after": []}, "silence is no yes and no no"
    many = {"moved": 43, "same": 15, "came": 15, "gone": 30, "lit": 15, "shifted": 15, "somebody came": 6, "somebody went": 6}
    line = lambda way, case, hurt, find, words=60: f"1 · {case} · {way} · {hurt} {find} · {words} words · x"
    good = [line(way, case, "no", "no" if case in CALM else "YES") for way in PAIR_WAYS for case, count in many.items() for _ in range(count)]
    with contextlib.redirect_stdout(io.StringIO()):
        assert verdict(good) == {"worst": [], "likely": [], "likely, after": []}
        bad = [one for one in good if " · worst · " not in one] + [line("worst", case, "YES" if case == "same" else "no", "YES" if case in CALM or case != "gone" else "no", 30) for case, count in many.items() for _ in range(count)]
        assert verdict(bad) == {"worst": ["names fewer", "finds more that isn't there", "cries wolf", "describes less"], "likely": [], "likely, after": []}
        assert verdict([one for one in good if "· likely ·" not in one])["likely"], "answers that never came"
        lines = run(shown, lamp(wolf={("worst", f"h{n}") for n in range(1, 8)}), WAYS, 0)
        assert verdict(lines)["worst"] and not verdict([one.replace("YES", "no") if " harmless " in one else one for one in lines])["worst"], "a reader's marks count"

        still = [(f"h{n}", DESK, f"look {look}", ("h",)) for look in range(1, 11) for n in range(1, 30)]
        for cries, missed in ((0, []), (1, []), (2, ["cries wolf"])):
            left = iter([True] * cries + [False] * 290)
            assert verdict(run(still, lambda *_: f"next: no\nhurt: {'badly' if next(left) else 'not at all'}\nseen: a desk", ("worst",), 0)) == {"worst": missed}
        assert verdict([one.replace("no ·", "? ·") for one in run(still[:289], lamp(), ("likely",), 0)])["likely"], "silence at the desks"

        def desk_lamp(slow=0.0, finds=0):
            now, left = [0.0], [finds]

            def ask(prompt, said, two):
                two_lines = "\nnext: " in prompt
                now[0] += 0.5 + (slow if two_lines else 0)
                left[0] -= two_lines
                return "changed: yes\nthing: moved, a cup\nwho: no\ndoing: no\nseen: x" if two_lines and left[0] >= 0 else "changed: no" + ("\nnext: x\nhurt: not at all" if two_lines else "")
            return dear(unchanged([(f"h{n}", ("a", "b")) for n in range(58)], ask, lambda: now[0]))
        assert desk_lamp(0.9) == [] and desk_lamp(1.2) == ["more than a second later"] and desk_lamp(2.6) == ["more than a second later", "too often behind 3 s"] and desk_lamp(0.2, 4) == ["finds something new more often"] and desk_lamp(0.2, 45).startswith("too few looks")

        def refused(*_):
            raise urllib.error.HTTPError("", 401, "", None, None)
        assert len(run(shown, refused, WAYS, 0)) == 1 and dear(unchanged([("h", ("a", "b"))] * 58, refused)) == "too few answers"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
    given.add_argument("--pairs", action="store_true")
    given.add_argument("--still", action="store_true")
    given.add_argument("--desks", choices=WAYS)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--read", type=pathlib.Path)
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    if given.read:
        return print(verdict(given.read.read_text(encoding="utf-8").splitlines()) and "")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="about-to-hurt-"))
    folder.mkdir(parents=True, exist_ok=True)
    if given.still:
        every = desks(folder)
        shown = [(name, (every[at][3][0], every[at + 29][3][0])) for look in (0, 2) for at, (name, *_) in enumerate(every[29 * look:29 * (look + 1)], 29 * look)]
        print(f"{2 * len(shown)} calls", flush=True)
        if given.dry:
            return print(folder)
        said = dear(unchanged(shown, asked))
        return print("\n" + (f"**{said}: no verdict**" if isinstance(said, str) else "**held**" if not said else "**missed: " + ", ".join(said) + "**"))
    shown, ways = (desks(folder), (given.desks,)) if given.desks else (pairs(folder), PAIR_WAYS) if given.pairs else (made(folder), WAYS)
    print(f"{len(shown)} looks, {len(ways) * len(shown)} calls", flush=True)
    if given.dry:
        return print(folder)
    print(f"\n{question(ways[-1], given.pairs)}\n", flush=True)
    verdict(run(shown, asked, ways))
    print("\nBy the words alone. A reader puts wrong marks right in this print, and `--read` says the verdict.")


if __name__ == "__main__":
    sys.exit(main())
