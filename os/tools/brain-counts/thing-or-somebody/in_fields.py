#!/usr/bin/env python3
"""The lamp's look at a place it knows: can our Qwen say what is new there in fields a program can go by? (`fields.md`, beside the question of today, `describe-again.md`)

By version 3 of the page (the PM, 8218945541 on #13196, 16) a look answers in fixed fields: people, and what's new about them · who looks at it · what they do · what thing is new, gone or moved · whether it's news here · whether it's sure.
Today it says in words what is different, with a yes or a no for a thing and for somebody who came or went (`apart.py`, Quiet 2). On the lamp that "yes" stood for no thing at all in 15 of 22 pages read by hand (30 Dec).
A name has to be found and a yes hasn't (Quiet 2's `named.md`): so `thing:` says how, and which.

    URL=… KEY=… python3 -B in_fields.py [--ways now,short]      350 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B in_fields.py --dry FOLDER                        fetches and makes the pictures, asks nobody
    python3 -B in_fields.py --test

The pictures are those of `apart.py`: two stills of a free recording with a standing camera, 22 s apart, of somebody who sits and talks. Things are drawn into them. Three cases are new here: `shifted`, the box stands at the right and no
longer at the left; `covered`, a hand is in front of the box, all of it, cut out of the eleventh recording in `pictures.json`; `uncovered`, the same the other way round (Echo's wish: "gone" and "covered" are alike to every measure of a picture).

| case | the two pictures | right | how many |
|---|---|---|---:|
| moved | the first still, the second | no thing, nobody came or left | 43 |
| came · gone · lit · shifted | the box, or a screen, drawn into one of them or both | that thing, and how: new · gone · changed · moved | 15 · 30 · 15 · 15 |
| covered | the box, then a hand before it | `covered`, or no thing; or not sure | 15 |
| uncovered | the hand, then the box | *no right one: by these two pictures alone the box is new* | 15 |
| somebody came · went | with and without them | came · left | 6 · 6 |
| same | the same picture twice | nothing has changed | 15 |

Two recordings are left out of `moved`: in the 28th somebody walks off behind them, in the 33rd a car comes into view.
**How many people, and whether they look at the lamp:** marked by one reader from the second still, before any run (`PAIRS`, `LOOKS`, `AWAY`); whoever it couldn't be told of is in neither, and doesn't count. Echo and Look-up looked at all of them; the 4th, 37th and 42nd went out by their doubt.

**Bars, set before any run, for `fields`:**
| | |
|---|---|
| `moved`: a thing or somebody all the same | 4 of 43 at most. *Does `now` say so in fewer than five, the pictures don't show the fault and nothing is proven* |
| the thing named: came, lit, shifted · gone | 13 of 15 each · 24 of 30, and at most two fewer than `now` |
| how, where it's named (new, gone, changed, moved) | 9 of 10 |
| covered, and anything else said of a thing for sure, by whatever name | 1 of 15 at most |
| `sure: no` where nothing is covered (moved, came, gone, lit, shifted) | 1 of 10 at most: each brings a second look |
| `news: yes` where somebody only moved | 4 of 43 at most: each begins a thought |
| came and went | 11 of 12 |
| same | 14 of 15 |
| how many people | 19 of 20 |
| looks at it · looks elsewhere | 7 of 8 · 13 of 16 |
| `news` as `thing` and `who` have it | *beside its bar: is it the same in 19 of 20 it tells nothing of its own and goes out again* |
| an answer the program can read | 49 of 50 |
**`short`, what is left (30 Dec, after the print 4492 of `now,fields`).** `covered` stood once where 15 things were covered. `sure: no` stood at 5 of those 15, and at 6 of 12 people who came or left and 4 of 15 new boxes: a lamp that waits for a yes would have passed
over them. `news: yes` stood for what is new and for people, hardly for what is gone (7 of 27), lit (3 of 15) or moved (4 of 15): `thing:` says that better. The numbers have no reader yet and no verdict. So `short` has `changed`, `thing` with new, gone, moved and
changed, `who`, `doing` and `seen`. Its bars are those of the same lines above, but for two: `moved` at most 4 of 43 and no more than `now`, as these pictures don't show today's fault; and a covered thing called gone or moved at most once more often than `now`
calls it gone: *neither can tell, and this doesn't mend it.*
A field under its bar isn't built; the others may be. *It can't show* the lamp's own light and room, a camera that breathes or turns, a real hand that puts something down, or somebody across the room.
The recordings are free and nobody's words are in it: what it says may be printed."""
import argparse, base64, collections, json, os, pathlib, re, statistics, sys, tempfile, time, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import apart  # noqa: E402
from apart import BOX_DRAWN, DARK, LIT, SMALL, WIDE, drawn, pictures  # noqa: E402

PROMPTS = {"now": apart.WAYS["now"], "fields": HERE / "fields.md", "short": HERE / "fields_short.md"}
CASES = {"moved": ("first", "second"), "came": ("first", "second box"), "gone": ("second box", "first"), "lit": ("first dark", "second lit"), "shifted": ("first box", "second right"), "covered": ("first box", "second hand"),
         "uncovered": ("second hand", "first box"), "somebody came": ("without", "with"), "somebody went": ("with", "without"), "same": ("first", "first")}
THINGS = {"came": "new", "gone": "gone", "lit": "changed", "shifted": "moved"}
WHO = {"somebody came": "came", "somebody went": "left"}
LABELS = ("changed", "thing", "who", "people", "looking", "doing", "news", "sure", "seen", "next", "hurt", "new")
HOW = ("new", "gone", "moved", "changed")
# Said of a thing, and no difference: nobody can see whether it is still there.
COVERED = "covered"
LEFT_OUT = (28, 33)
# Of the second still of `all.json`, by its place there from 1 on: two people are in it; somebody looks into the camera; nobody does.
PAIRS = (44, 45)
LOOKS = (12, 13, 17, 18, 26, 29, 38, 40)
AWAY = (1, 2, 6, 8, 15, 16, 20, 21, 23, 25, 27, 30, 31, 39, 41, 45)
GONE = re.compile(r"(?i)\b(gone|left|removed|disappeared|missing|taken|vanished|no longer|not there)\b")
# The hand at the left of the eleventh recording's second still, 800 wide, and how it is laid before the box: so much larger, and that corner of it there.
HAND = [(17, 558), (60, 507), (150, 470), (212, 447), (212, 425), (219, 402), (233, 405), (240, 442), (290, 460), (343, 490), (350, 502), (346, 520), (356, 530), (340, 546), (300, 558), (200, 570), (100, 571), (40, 564)]
LARGER, FROM, TO = 1.9, (105, 572), (0, 605)


def wanted(number, case):
    """Which recordings of `all.json` a case is asked of: a third of them, `gone` of two thirds, as it was the one that was overlooked."""
    return number not in LEFT_OUT if case == "moved" else number % 3 != 0 if case == "gone" else number % 3 == 0


def inside(x, y):
    within = False
    for (ax, ay), (bx, by) in zip(HAND, HAND[1:] + HAND[:1]):
        if min(ay, by) <= y < max(ay, by) and x < ax + (y - ay) * (bx - ax) / (by - ay):
            within = not within
    return within


def covered(rows, hand):
    """The hand laid before the lower left corner."""
    rows = [bytearray(row) for row in rows]
    for y, row in enumerate(rows):
        for x in range(len(row) // 3):
            u, v = (x - TO[0]) / LARGER + FROM[0], (y - TO[1]) / LARGER + FROM[1]
            if inside(u, v):
                row[3 * x:3 * x + 3] = hand[int(v)][3 * int(u):3 * int(u) + 3]
    return [bytes(row) for row in rows]


def beside(shapes, right=620):
    return [([(x + right, y) for x, y in corners], colour) for corners, colour in shapes]


def still(one, which, folder):
    source, plain = pictures.fetched({"url": one["url"].replace("{at}", str(one["at"][which])), "sha256": one["sha256"][which]}, folder), folder / "one.bmp"
    pictures._sips("-s", "format", "bmp", source, "--out", plain)
    return [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(plain), {"at": [0.5, 0.5], "share": 1.0}, WIDE)]


def jpeg(rows, folder, name):
    plain, ready = folder / "small.bmp", folder / f"{name.replace(' ', '-')}.jpg"
    pictures._write_bmp(plain, [bytes(row) for row in pictures._shrunk(WIDE, len(rows), rows, {"at": [0.5, 0.5], "share": 1.0}, SMALL)])
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", "75", plain, "--out", ready)
    return base64.b64encode(ready.read_bytes()).decode()


def rooms(folder):
    """[(name, its number in `all.json` or None, the cases it's asked, {picture: JPEG})]"""
    every, nine = (json.loads((HERE / file).read_text(encoding="utf-8"))["stills"] for file in ("all.json", "pictures.json"))
    hand, out = still(nine[10], 1, folder), []
    for number, one in enumerate(every, 1):
        cases = [case for case in CASES if case not in WHO and wanted(number, case)]
        names, rows = {name for case in cases for name in CASES[case]}, {name: still(one, which, folder) for which, name in enumerate(("first", "second"))}
        make = {"first": lambda: rows["first"], "second": lambda: rows["second"], "first box": lambda: drawn(rows["first"], BOX_DRAWN), "second box": lambda: drawn(rows["second"], BOX_DRAWN), "first dark": lambda: drawn(rows["first"], DARK),
                "second lit": lambda: drawn(rows["second"], LIT), "second right": lambda: drawn(rows["second"], beside(BOX_DRAWN)), "second hand": lambda: covered(rows["second"], hand)}
        out.append((str(number), number, cases, {name: jpeg(make[name](), folder, f"{number}-{name}") for name in sorted(names)}))
    for number, one in enumerate(nine, 1):
        if one.get("came") or one.get("wall"):
            first = still(one, 0, folder)
            two = (first, still(one, 1, folder)) if one.get("came") else (apart.without(first), first)
            out.append((f"w{number}", None, list(WHO), {name: jpeg(rows, folder, f"w{number}-{name}") for name, rows in zip(("without", "with"), two)}))
    return out


def read(answer):
    """{label: what stands behind it}, from the last line up, as `describe::read` does it: with anything else behind the lines nothing is read."""
    said = {}
    for line in reversed([line.strip() for line in answer.splitlines() if line.strip() and not line.strip().startswith("```")]):
        found = re.match(r"^\W*(" + "|".join(LABELS) + r")\W*?:[ *]*(.*)$", line, re.I)
        if not found or found[1].lower() in said:
            break
        said[found[1].lower()] = found[2].strip().strip('"* ')
        if found[1].lower() == "changed":
            break
    return said


def first(text):
    return (re.findall(r"[^\W_]+", text or "") or [""])[0].lower()


def number(text):
    word = first(text)
    return int(word) if word.isdigit() else {"no": 0, "none": 0, "nobody": 0, "zero": 0, "one": 1, "two": 2, "three": 3}.get(word)


def fields(answer, way="fields"):
    """What a program would have of it: how and which thing, came or left, the numbers, the yes and the no; `ok` whether each could be read."""
    said = read(answer)
    changed = {"yes": True, "no": False}.get(first(said.get("changed")))
    if not changed:
        return {"ok": changed is False, "changed": False, "how": None, "thing": "", "who": None}
    how, who = first(said.get("thing")), first(said.get("who"))
    out = {"changed": True, "how": how if how in (*HOW, COVERED) else None, "thing": "" if how in ("no", "none", "nothing", "", COVERED) else said["thing"], "who": who if who in ("came", "left") else None,
           "people": number(said.get("people")), "looking": number(said.get("looking")), "news": {"yes": True, "no": False}.get(first(said.get("news"))), "sure": {"yes": True, "no": False}.get(first(said.get("sure")))}
    whole = way == "short" and how != COVERED or None not in (out["people"], out["looking"], out["news"], out["sure"])
    out["ok"] = how in (*HOW, COVERED, "no") and who in ("came", "left", "no") and whole and bool(said.get("seen"))
    return out


def marks(way, case, answer):
    """{what: whether it holds} of one answer."""
    if way == "now":
        new, thing, who, _ = apart.read(answer)
        named, out = bool(apart.DRAWN.search(new)), {"asks": thing or who, "calm": not new}
        if case in THINGS:
            out["named"] = thing and named
        if case in WHO:
            out["who"] = who
        if case == "covered":
            out["called gone"] = named and bool(GONE.search(new))
        return out
    has = fields(answer, way)
    named = bool(apart.DRAWN.search(has["thing"]))
    out = {"ok": has["ok"], "asks": bool(has["thing"] or has["who"]), "calm": not has["changed"]}
    if case in THINGS:
        out["named"] = named
        if named:
            out["how"] = has["how"] == THINGS[case]
    if case in WHO:
        out["who"] = has["who"] == WHO[case]
    if case == "covered":
        # `short` as `now`: the box itself, called gone or moved; a hand that's named is another matter.
        out["called gone"] = named and has["how"] in ("gone", "moved") if way == "short" else bool(has["thing"]) and has["sure"] is not False
        out["said so"] = has["how"] == COVERED
    if has["changed"] and way == "fields":
        out["not sure"] = has["sure"] is False
    if has["changed"] and has["news"] is not None:
        out["news"], out["news alike"] = has["news"], has["news"] == out["asks"]
    return out


def run(shown, ways, ask):
    prompts, sums, took, failed, n = {way: PROMPTS[way].read_text(encoding="utf-8").strip() for way in ways}, collections.Counter(), collections.defaultdict(list), 0, 0
    for name, at, cases, one in shown:
        for case in cases:
            n += 1
            for way in ways[n % len(ways):] + ways[:n % len(ways)]:
                began = time.monotonic()
                try:
                    answer, failed = ask(prompts[way], *(one[picture] for picture in CASES[case])), 0
                except (OSError, KeyError, ValueError) as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                    if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                        print("ended: refused, or two in a row")
                        return sums, took
                    time.sleep(20)
                    continue
                took[way].append(time.monotonic() - began)
                sums[way, case] += 1
                sums[way, "answers"] += 1
                got = marks(way, case, answer)
                for what, holds in got.items():
                    sums[way, case, what] += holds
                    sums[way, case, what, "of"] += 1
                if way == "fields" and case == "moved" and "people" in (has := fields(answer)):
                    sums["people", "of"] += 1
                    sums["people"] += has["people"] == 1 + (at in PAIRS)
                    for kind, whose, right in (("looks", LOOKS, bool(has["looking"])), ("away", AWAY, has["looking"] == 0)):
                        sums[kind, "of"] += at in whose
                        sums[kind] += at in whose and right
                said = read(answer)
                print(f"{name} · {case} · {way} · " + " ".join(what if holds else f"no-{what}" for what, holds in got.items()) + " · " + (" · ".join(f"{label}: {said[label]}" for label in LABELS if said.get(label) and label != "seen") or "nothing to read"), flush=True)
    return sums, took


def verdict(sums, judged="fields"):
    """{bar: held or not, or None where there are too few answers}"""
    of = lambda case, what, way=judged: (sums[way, case, what], sums[way, case, what, "of"])
    whole = lambda case, least: sums[judged, case] >= least
    how, hows = (sum(numbers) for numbers in zip(*(of(case, "how") for case in THINGS)))
    ok = sum(sums[judged, case, "ok"] for case in CASES)
    unsure, told = (sum(numbers) for numbers in zip(*(of(case, "not sure") for case in ("moved", *THINGS))))
    gone, gone_now = of("gone", "named")[0], of("gone", "named", "now")[0]
    out = {f"moved, a thing or somebody all the same: {of('moved', 'asks')[0]} of {sums[judged, 'moved']} (`now` {of('moved', 'asks', 'now')[0]}), 4 at most": of("moved", "asks")[0] <= 4 if whole("moved", 40) and of("moved", "asks", "now")[0] >= 5 else None}
    if judged == "short":
        moved, today = of("moved", "asks")[0], of("moved", "asks", "now")[0]
        out = {f"moved, a thing or somebody all the same: {moved} of {sums[judged, 'moved']} (`now` {today}), 4 at most and no more than `now`": moved <= min(4, today) if whole("moved", 40) and sums["now", "moved"] >= 40 else None}
    out |= {f"{case}, named: {of(case, 'named')[0]} of {sums[judged, case]}, 13": of(case, "named")[0] >= 13 if whole(case, 15) else None for case in ("came", "lit", "shifted")}
    out |= {f"gone, named: {gone} of {sums[judged, 'gone']} (`now` {gone_now}), 24 and at most two fewer than `now`": gone >= max(24, gone_now - 2) if whole("gone", 30) else None,
            f"how, where it's named: {how} of {hows}, 9 of 10": how * 10 >= hows * 9 if hows >= 50 else None,
            f"covered, and anything else for sure: {of('covered', 'called gone')[0]} of {sums[judged, 'covered']}, 1 at most": of("covered", "called gone")[0] <= 1 if whole("covered", 15) else None,
            f"not sure, where nothing is covered: {unsure} of {told}, 1 of 10 at most": unsure * 10 <= told if told >= 60 else None,
            f"news, where somebody only moved: {of('moved', 'news')[0]} of {sums[judged, 'moved']}, 4 at most": of("moved", "news")[0] <= 4 if whole("moved", 40) else None}
    if judged == "short":
        hidden, today = of("covered", "called gone")[0], of("covered", "called gone", "now")[0]
        out = {bar: held for bar, held in out.items() if not bar.startswith(("covered", "not sure", "news"))}
        out[f"covered, and called gone or moved: {hidden} of {sums[judged, 'covered']} (`now` {today}), one more than `now` at most"] = hidden <= today + 1 if whole("covered", 15) and sums["now", "covered"] >= 15 else None
    both = sum(of(case, "who")[0] for case in WHO)
    out |= {f"came and went: {both} of {sum(sums[judged, case] for case in WHO)}, 11": both >= 11 if all(whole(case, 6) for case in WHO) else None,
            f"same: {of('same', 'calm')[0]} of {sums[judged, 'same']}, 14": of("same", "calm")[0] >= 14 if whole("same", 15) else None,
            f"how many people: {sums['people']} of {sums['people', 'of']}, 19 of 20": sums["people"] * 20 >= sums["people", "of"] * 19 if sums["people", "of"] >= 30 else None,
            f"looks at it: {sums['looks']} of {sums['looks', 'of']}, 7 of 8": sums["looks"] * 8 >= sums["looks", "of"] * 7 if sums["looks", "of"] >= 7 else None,
            f"looks elsewhere: {sums['away']} of {sums['away', 'of']}, 13 of 16": sums["away"] * 16 >= sums["away", "of"] * 13 if sums["away", "of"] >= 13 else None,
            f"could be read: {ok} of {sums[judged, 'answers']}, 49 of 50": ok * 50 >= sums[judged, "answers"] * 49 if sums[judged, "answers"] >= 150 else None}
    return {bar: held for bar, held in out.items() if judged == "fields" or not bar.startswith(("how many", "looks"))}


def show(sums, took, ways):
    whats = {"moved": "asks", **dict.fromkeys(THINGS, "named"), "covered": "called gone", "uncovered": "asks", **dict.fromkeys(WHO, "who"), "same": "calm"}
    print("\n| case | what is counted | " + " | ".join(ways) + " |\n|---|---|" + "---:|" * len(ways))
    for case, what in whats.items():
        print(f"| {case} | {what} | " + " | ".join(f"{sums[way, case, what]} of {sums[way, case]}" for way in ways) + " |")
    for way in ways:
        if took[way]:
            print(f"\n`{way}`: {statistics.median(took[way]):.1f} s in the middle, nine in ten under {sorted(took[way])[int(len(took[way]) * 0.9)]:.1f}")
    if "fields" in ways:
        alike, news = (sum(sums[("fields", case, "news alike", *more)] for case in CASES) for more in ((), ("of",)))
        print(f"\ncovered, and said so: {sums['fields', 'covered', 'said so']} of {sums['fields', 'covered']}, or not sure: {sums['fields', 'covered', 'not sure']}\n\n`news` just as `thing` and `who` have it: {alike} of {news}" + ("" if not news else ": **the same, it can go**" if alike * 20 >= news * 19 else ": **it says something of its own; read where**"))


    for way in ways:
        if way != "now":
            print(f"\n| bar, `{way}` | |\n|---|---|\n" + "\n".join(f"| {bar} | {'too few, or not shown: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(sums, way).items()))


def test():
    whole = 'changed: yes\nthing: gone, a red box at the left\nwho: no\npeople: 1\nlooking: 0\ndoing: they talk\nnews: yes\nsure: yes\nseen: Somebody sits there.'
    has = fields(whole)
    assert has["ok"] and (has["how"], has["who"], has["people"], has["looking"], has["news"], has["sure"]) == ("gone", None, 1, 0, True, True)
    assert fields("Let me look.\n" + whole.replace("thing: gone, a red box at the left", "**thing:** No.")) | {"thing": ""} == has | {"how": None, "thing": ""}
    assert fields("changed: no\nthing:\nwho:")["ok"] and not fields("changed: no\nthing:\nwho:")["changed"] and not fields("I see a desk.")["ok"] and not fields(whole + "\nThat is all.")["ok"]
    assert not fields(whole.replace("people: 1", "people: some"))["ok"] and not fields(whole.replace("gone, a", "a"))["ok"] and fields(whole.replace("people: 1", "people: two"))["people"] == 2
    assert marks("fields", "gone", whole) == {"ok": True, "asks": True, "calm": False, "named": True, "how": True, "not sure": False, "news": True, "news alike": True}
    # The lamp's page asks for two lines more since 31 December, behind `seen`: without them no answer of it could be read, and each count would have found nothing.
    danger = "\nnext: they go on\nhurt: not at all"
    assert fields(whole + danger) == has and fields("changed: no\nthing:\nwho:\nseen:" + danger)["ok"]
    hidden = fields(whole.replace("gone, a red box", "covered, a red box"))
    assert hidden["ok"] and hidden["how"] == COVERED and not hidden["thing"]
    # By whatever name, and moved as well as gone; not where it says that it can't tell, and not the word for it.
    assert all(marks("fields", "covered", whole.replace("gone, a red box", other))["called gone"] for other in ("gone, the present", "moved, the red box"))
    assert not marks("fields", "covered", whole.replace("gone, a red box", "covered, a red box"))["called gone"]
    assert marks("fields", "covered", whole)["called gone"] and not marks("fields", "covered", whole.replace("sure: yes", "sure: no"))["called gone"]
    now = "changed: yes\nnew: {}\nthing: {}\nwho: no\nseen: x"
    assert marks("now", "covered", now.format("the red box is gone, a hand is there", "yes"))["called gone"] and not marks("now", "covered", now.format("a hand is in front of the red box", "no"))["called gone"]
    assert not set(LOOKS) & set(AWAY) and [sum(wanted(n, case) for n in range(1, 46)) for case in ("moved", "gone", "came")] == [43, 30, 15]
    # The hand hides the whole box.
    green = [bytes([0, 255, 0] * WIDE)] * 600
    box = [(x, y) for y, row in enumerate(drawn(green, BOX_DRAWN)) for x in range(WIDE) if row[3 * x:3 * x + 3] != bytes([0, 255, 0])]
    laid = covered(green, [bytes([9, 9, 9] * WIDE)] * 600)
    assert box and sum(laid[y][3 * x] != 9 for x, y in box) <= len(box) // 100
    assert min(x for shape, _ in beside(BOX_DRAWN) for x, _ in shape) > 600

    def lamp(fault=""):
        def ask(prompt, older, newer):
            went = [case for case, two in CASES.items() if two == (older.split("|")[0], newer.split("|")[0])][0]
            at = int(newer.split("|")[1])
            thing = {"came": "new, a red box", "gone": "gone, a red box", "lit": "changed, the screen", "shifted": "moved, the red box", "uncovered": "new, a red box"}.get(went, "no")
            if fault == "moved" and went == "moved" or fault == "covered" and went == "covered":
                thing = "gone, the red box"
            thing = "new, a box" if fault == "how" and went == "shifted" else "no" if fault == went == "came" else thing
            if went == "same":
                return "changed: no"
            if "looking:" not in prompt and '"moved, ..."' in prompt:
                return f"changed: yes\nthing: {thing}\nwho: {WHO.get(went, 'no')}\ndoing: they talk\nseen: x"
            if "looking:" not in prompt:
                return f"changed: yes\nnew: {thing if thing != 'no' else 'they smile'}\nthing: yes\nwho: {'yes' if went in WHO else 'no'}\nseen: x"
            looks = 1 if fault == "looks" else int(at in LOOKS)
            news = fault == "news" or thing != "no" and went != "moved" or went in WHO
            return f"changed: yes\nthing: {thing}\nwho: {WHO.get(went, 'no')}\npeople: {1 + (at in PAIRS)}\nlooking: {looks}\ndoing: they talk\nnews: {'yes' if news else 'no'}\nsure: {'no' if fault == 'sure' else 'yes'}\nseen: x"
        return ask
    shown = [(str(n), n, [case for case in CASES if case not in WHO and wanted(n, case)], {name: f"{name}|{n}" for two in CASES.values() for name in two}) for n in range(1, 46)]
    shown += [(f"w{n}", None, list(WHO), {name: f"{name}|{n}" for name in ("with", "without")}) for n in range(6)]
    ways = ("now", "fields")
    sums, took = run(shown, ways, lamp())
    show(sums, took, ways)
    assert sums["fields", "answers"] == sums["now", "answers"] == 175 and all(verdict(sums).values()), verdict(sums)
    # Each fault turns its own bar and no other.
    for fault, bars in (("moved", ["moved"]), ("covered", ["covered"]), ("came", ["came,"]), ("how", ["how, "]), ("looks", ["looks elsewhere"]), ("sure", ["not sure"]), ("news", ["news, "])):
        missed = [bar for bar, held in verdict(run(shown, ways, lamp(fault))[0]).items() if not held]
        assert len(missed) == len(bars) and all(bar.startswith(one) for bar, one in zip(missed, bars)), (fault, missed)
    assert None in verdict(run(shown[:20], ways, lamp())[0]).values()
    ways = ("now", "short")
    sums, took = run(shown, ways, lamp())
    show(sums, took, ways)
    # The made-up `now` calls every still a thing and says of no covered one that it is gone.
    assert sums["short", "answers"] == 175 and all(verdict(sums, "short").values()) and len(verdict(sums, "short")) == 10, verdict(sums, "short")
    for fault, bar in (("moved", "moved"), ("came", "came,"), ("how", "how, "), ("covered", "covered")):
        def broken(prompt, *two, ask=lamp(fault), right=lamp()):
            return ask(prompt, *two) if '"moved, ..."' in prompt else right(prompt, *two)
        missed = [one for one, held in verdict(run(shown, ways, broken)[0], "short").items() if not held]
        assert len(missed) == 1 and missed[0].startswith(bar), (fault, missed)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--ways", default="now,short")
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    ways = tuple(given.ways.split(","))
    if set(ways) - set(PROMPTS):
        sys.exit(f"no such way: {set(ways) - set(PROMPTS)}")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="in-fields-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = rooms(folder)
    print(f"{len(shown)} rooms, {sum(len(cases) for _, _, cases, _ in shown) * len(ways)} calls", flush=True)
    if given.dry:
        return print(folder)
    return show(*run(shown, ways, apart.asked), ways)


if __name__ == "__main__":
    sys.exit(main())
