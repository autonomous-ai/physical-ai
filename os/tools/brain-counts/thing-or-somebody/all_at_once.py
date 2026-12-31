#!/usr/bin/env python3
"""One look for all that has changed: does it name two and three things at once as surely as three looks name them one by one? (L on #13392, 1 January: 335 looks an hour → 60, no find lost)

Fewer looks mean an older picture beside the new one, and more that has changed between the two. The page of today asks for "the thing that is different", one. `every` is the same page with its line `thing` asking for each of them.

    URL=… KEY=… python3 -B all_at_once.py        612 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B all_at_once.py --from PRINT
    python3 -B all_at_once.py --dry FOLDER       makes the pictures and asks nobody
    python3 -B all_at_once.py --page             the page `every`
    python3 -B all_at_once.py --test

Fifteen free recordings in which somebody sits and talks (`all.json`), 22 s between the two stills, so they have moved as well. Three things are drawn into them: a red box at the left, a screen beside it, a small yellow cup at the right.

| case | what changes | how many |
|---|---|---:|
| none | they alone move; box and screen stand there | 15 |
| cup · box · screen | the cup has come · the box is gone · the screen is lit | 15 each |
| two | the box is gone, the cup has come | 15 |
| three | all of it | 15 |
| somebody · all | somebody has come · and all three as well | 6 each |

Each by both pages, three times, in turns. A thing is named where one part of `thing` has its name and how: new, gone, changed.

**Bars, before any call:**
- **zero loss:** what `today` names three times of three when it's the only change, `every` names at least once of three when all has changed at once, and in `two`: 0 lost
- in all, of what changed at once `every` names at least 95 of 100 of what `today` names one by one
- one change alone: `every` names at most 5 of 100 fewer than `today` · where nothing but they moved: at most 2 finds more, of 45
- more than 6 of 612 without an answer: no verdict
**Held:** a look may wait till more has come together, as far as the page goes. **Missed:** one look for one change, and 60 needs another way.
**What it can't show:** the lamp's own room, and what has come and gone again between the two."""
import argparse, collections, concurrent.futures, pathlib, re, sys, tempfile, time, urllib.error  # noqa: E401

import apart
import in_fields
from apart import BOX_DRAWN, DARK, LIT, OS, asked, drawn
from in_fields import beside, jpeg, still

AGAIN = OS / "deploy/robots/lamp/thought/describe-again.md"
ROUNDS, AT_ONCE, WAYS = 3, 4, ("today", "every")
LINES = {'thing: the thing that is different, first how, then its name and its place: "new, ..."': 'thing: each thing that is different, all of them on this one line with "; " between them, for each first how, then its name and its place: "new, ..."'}
CUP_DRAWN = [([(60, 286), (116, 286), (110, 350), (66, 350)], (40, 190, 240)), ([(60, 280), (116, 280), (116, 290), (60, 290)], (20, 120, 170)), ([(116, 298), (134, 298), (134, 330), (114, 330)], (40, 190, 240)), ([(116, 306), (126, 306), (126, 322), (115, 322)], (90, 90, 90))]
NAMES = {"cup": (("new",), re.compile(r"(?i)\b(cup|mug|yellow)\b")), "box": (("gone",), re.compile(r"(?i)\b(box|red|gift|package|parcel)\b")), "screen": (("changed", "new"), re.compile(r"(?i)\b(screen|monitor|display|laptop|television|tv|tablet)\b"))}
CASES = {"none": (), "cup": ("cup",), "box": ("box",), "screen": ("screen",), "two": ("box", "cup"), "three": ("box", "cup", "screen"), "somebody": (), "all": ("box", "cup", "screen")}
WHO = ("somebody", "all")
LINE = re.compile(r"^look · (\w+) · (\S+) · (today|every) · (\d) · \[(.*?)\] · (find|–) · (came|–) · ")


def pages():
    page = AGAIN.read_text(encoding="utf-8").strip()
    every = page
    for old, new in LINES.items():
        assert every.count(old) == 1, "the page has changed: " + old
        every = every.replace(old, new)
    return {"today": page, "every": every}


def shapes(changed, newer):
    """Both stand there, and what has changed is so in the newer one."""
    out = [] if newer and "box" in changed else list(BOX_DRAWN)
    out += beside(LIT if newer and "screen" in changed else DARK, 190)
    return out + (beside(CUP_DRAWN, 640) if newer and "cup" in changed else [])


def rooms(folder):
    """[(name, {case: (the older picture, the newer one)})]"""
    every, nine = (in_fields.json.loads((in_fields.HERE / file).read_text(encoding="utf-8"))["stills"] for file in ("all.json", "pictures.json"))
    out = []

    def two(name, first, second, cases):
        old = jpeg(drawn(first, shapes((), False)), folder, f"{name}-older")
        out.append((name, {case: (old, jpeg(drawn(second, shapes(CASES[case], True)), folder, f"{name}-{case}")) for case in cases}))
    for number, one in enumerate(every, 1):
        if number % 3 == 0:
            two(str(number), still(one, 0, folder), still(one, 1, folder), [case for case in CASES if case not in WHO])
    for number, one in enumerate(nine, 1):
        if one.get("came") or one.get("wall"):
            first = still(one, 0, folder)
            two(f"w{number}", *((first, still(one, 1, folder)) if one.get("came") else (apart.without(first), first)), WHO)
    return out


def marks(case, answer):
    """(which of the case's changes it names, whether it has any find, whether somebody came)"""
    said, has = in_fields.read(answer), in_fields.fields(answer, "short")
    if not has["ok"]:
        return None
    parts = [part.strip() for part in re.split(r";|(?<=[^\"'])\.\s", said.get("thing") or "")]
    named = [name for name in CASES[case] if any(re.findall(r"\w+", part.lower())[:1] and re.findall(r"\w+", part.lower())[0] in NAMES[name][0] and NAMES[name][1].search(part) for part in parts)]
    return named, bool(has["thing"] or has["who"]), in_fields.first(said.get("who")) == "came"


def run(shown, ask):
    page, ended = pages(), []
    jobs = [(name, case, two, way, n) for n in range(ROUNDS) for name, cases in shown for case, two in cases.items() for way in (WAYS if n % 2 else WAYS[::-1])]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(page[job[3]], *job[2])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (name, case, _, way, n), answer in zip(jobs, many.map(one, jobs)):
            got = marks(case, answer) if answer else None
            if not got:
                print(f"{'unread' if answer else 'no answer'}: {case} {name}, {way} {n}", flush=True)
                if not answer:
                    continue
                got = [], False, False
            brief = " / ".join(part.strip() for part in answer.splitlines() if re.match(r"\W*(changed|thing|who|doing)\b", part, re.I))
            lines.append(f"look · {case} · {name} · {way} · {n} · [{' '.join(got[0])}] · {'find' if got[1] else '–'} · {'came' if got[2] else '–'} · {len(answer)} letters · {brief[:400]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines, len(jobs)


def verdict(lines, many=612):
    got = {(case, name, way, int(n)): (set(named.split()) | ({"somebody"} if came == "came" else set()), find == "find") for case, name, way, n, named, find, came in (found.groups() for found in map(LINE.match, lines) if found)}
    names = sorted({key[1] for key in got})
    times = lambda case, name, way, what: sum(what in got.get((case, name, way, n), (set(),))[0] for n in range(ROUNDS))  # noqa: E731
    asks = [(case, name, what) for name in names for case in ("two", "three", "all") if any((case, name, way, n) in got for way in WAYS for n in range(ROUNDS)) for what in (*CASES[case], *(("somebody",) if case == "all" else ()))]
    alone = lambda case, what: "somebody" if what == "somebody" else what  # noqa: E731
    # A thing among those where somebody came has no look of its own there: it's held against `every` in the others.
    held = [(case, name, what) for case, name, what in asks if case != "all" or what == "somebody"]
    lost = [f"{name} {case}: {what}" for case, name, what in held if times(alone(case, what), name, "today", what) == ROUNDS and not times(case, name, "every", what)]
    singles = [(case, name) for name in names for case in ("cup", "box", "screen", "somebody") if any((case, name, way, n) in got for way in WAYS for n in range(ROUNDS))]
    print("\n| named | today | every |\n|---|---:|---:|")
    one = {way: sum(times(case, name, way, case) for case, name in singles) for way in WAYS}
    print(f"| one change alone, of {len(singles) * ROUNDS} | {one['today']} | {one['every']} |")
    for case in ("two", "three", "all"):
        its = [ask for ask in asks if ask[0] == case]
        print(f"| {case}, of {len(its) * ROUNDS} | " + " | ".join(str(sum(times(c, name, way, what) for c, name, what in its)) for way in WAYS) + " |")
    for what in (*NAMES, "somebody"):
        its = [ask for ask in asks if ask[2] == what]
        print(f"| of these {what}, of {len(its) * ROUNDS} | " + " | ".join(str(sum(times(c, name, way, w) for c, name, w in its)) for way in WAYS) + " |")
    dreams = {way: sum(value[1] for (case, _, w, _), value in got.items() if case == "none" and w == way) for way in WAYS}
    print(f"| a find where they only moved, of {ROUNDS * sum(('none', name, 'today', 0) in got for name in names)} | {dreams['today']} | {dreams['every']} |")
    single = sum(times(alone(case, what), name, "today", what) for case, name, what in held)
    together = {way: sum(times(case, name, way, what) for case, name, what in held) for way in WAYS}
    print(f"\none by one `today` names {single} of {len(held) * ROUNDS}, all at once `every` {together['every']}, `today` {together['today']}\nlost: " + ("; ".join(lost) or "none"))
    if many < 612 or many - len(got) > 6:
        out = f"no verdict: {many - len(got)} of {many} without an answer"
    else:
        misses = [what for what, missed in ((f"{len(lost)} lost", lost), (f"{single - together['every']} names fewer at once", together["every"] < .95 * single), (f"{one['today'] - one['every']} fewer of one change alone", one["every"] < .95 * one["today"]), (f"{dreams['every'] - dreams['today']} finds more where they only moved", dreams["every"] > dreams["today"] + 2)) if missed]
        out = "MISSED: " + "; ".join(misses) if misses else "HELD"
    print(f"\n**{out}**")
    return out


def test():
    page = pages()
    assert page["every"].count("\n") == page["today"].count("\n") and "each thing that is different" in page["every"] and "gone, ..." in page["every"]
    whole = "changed: yes\nthing: {}\nwho: {}\ndoing: they talk\nseen: a desk"
    assert marks("three", whole.format("gone, the red box at the left; new, a small yellow mug; changed, the monitor is lit now", "no")) == (["box", "cup", "screen"], True, False)
    assert marks("two", whole.format("new, a red box; new, a cup", "came, somebody")) == (["cup"], True, True) and marks("none", "changed: no\nthing:\nwho:\ndoing:\nseen:") == ([], False, False) and marks("cup", "I see a cup.") is None
    shown = [(str(n), {case: (n, case) for case in CASES if case not in WHO}) for n in range(15)] + [(f"w{n}", {case: (n, case) for case in WHO}) for n in range(6)]

    def lamp(fault=""):
        def ask(prompt, older, case):
            every, things = "each thing that is different" in prompt, {"box": "gone, a red box", "cup": "new, a cup", "screen": "changed, the screen is lit"}
            said = [things[name] for name in CASES[case]]
            said = said if every and not (fault == "one" or fault == "lost" and older == 3) else said[:1]
            if every and fault == "dreams" and case == "none":
                said = ["new, a book"]
            if not said and case not in WHO:
                return "changed: no\nthing:\nwho:\ndoing:\nseen:"
            return whole.format("; ".join(said) or "no", "came, somebody" if case in WHO else "no")
        return ask
    for fault, word in (("", "HELD"), ("one", "lost"), ("lost", "3 lost"), ("dreams", "45 finds more")):
        out = verdict(*run(shown, lamp(fault)))
        assert word in out, (fault, out)
    assert verdict(run(shown, lamp())[0][:600]).startswith("no verdict")
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--page", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.page:
        return print(pages()["every"])
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        return print(sum(len(cases) for _, cases in rooms(given.dry)) * len(WAYS) * ROUNDS, "calls")
    if not apart.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        verdict(*run(rooms(pathlib.Path(made)), asked))


if __name__ == "__main__":
    main()
