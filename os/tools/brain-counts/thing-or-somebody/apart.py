#!/usr/bin/env python3
"""Two pictures of one place: does the lamp's second look keep somebody who only sits another way apart from what is new there? (`describe.rs`, `describe-again.md`)

In an office 53 of the 66 "different there now" an hour were about somebody, and each asked the thinking what it wants to do (28 Dec, `with-me/what_is_different.py`). So beside `new:`,
which stays as it is and is told, the model says of what kind it is: `thing:` yes or no, `who:` yes or no. A thing is a reason to act; who came or went is one until the room is busy, and a thing that
changed with them is none of its own; how somebody sits never. Asked as the program asks it, at 0.3, both pictures 320 wide, and judged by what the program makes of the answer, not by its words.

    URL=… KEY=… python3 -B apart.py [--rounds 1] [--ways was,now]      114 calls a round. A refusal or two failures in a row end it
    URL=… KEY=… python3 -B apart.py --all --cases gone                  one case over the people of all runs, `all.json`: 90 calls
    python3 -B apart.py --dry [FOLDER]                                  fetches and makes the pictures, asks nobody
    python3 -B apart.py --test

The pictures: two stills of a recording with a standing camera, 22 s apart, of somebody who sits and talks (Wikimedia Commons, free licences, `pictures.json`), by their checksum. A red box
(Moves', `hour/sixty.py`) and a screen are drawn into the lower left corner. Before a plain wall the person is taken out by the wall beside them. `sips` makes them small, so it runs on a Mac.

| case | the two pictures | right | how many |
|---|---|---|---:|
| moved | the first still, the second | never asks | 9 |
| came | the first, the second with the box | asks, in a busy room too | 9 |
| gone | the second with the box, the first | asks, in a busy room too | 9 |
| lit | the first with a dark screen, the second with it lit | asks, in a busy room too | 9 |
| somebody came | nobody, then somebody; once a child that runs in beside somebody | asks in a quiet room, not in a busy one | 6 |
| somebody went | the same the other way round | asks in a quiet room, not in a busy one | 6 |
| same | the same picture twice | never asks | 9 |

`was` is the question of the third build of 29 December, without the two: whatever is different asks the thinking. Right is there that it asks, and in `moved` and `same` that it doesn't.
**Read, 02:27, the first text on nine other people:** moved 5 of 9 (`was` 1), came 9, gone 7, same 9: missed. `new:` stood first there and took in the people as well, and it left out who came in and what is lit
(Brain Loop). `object` wasn't taken for the box, twice under `was`.
**02:45, the second text, `they` and `new` alone, on nine others:** moved 8, came 9, gone 7 (`was` 9), lit 8, somebody came and went 5 of 5, same 9: missed by `gone`, and in a full office who comes and goes had to be apart.
**03:01, the third, a line of words for each of three kinds, on nine others:** moved 7, came 7, gone 6, lit 6, somebody came and went 0 of 12: `who` was right in all twelve, and `new` said it once more; "nobody
came" stood in `who` as if it were somebody. So words can't be the drawers, and it is asked with a yes or a no.
**03:14, the yes and the no, on nine others:** came, gone and lit 27 of 27, both answers there 48 of 48; moved 7, somebody went 1 of 6: missed. In the two of `moved` people did walk off behind her and a car did come
into view, so those pictures were badly chosen. Where the person had been taken out the smeared wall counted as a thing beside `who`. Since then `who` goes before the thing (`Fresh::saw`); the question is the same.
**Bars, before the run,** for `now`: moved 8 · came 8 · gone 8 · lit 8 · somebody came 5, went 5 · same 9 · both answers there every time.
*If `was` asks in few of `moved`, the pictures don't show the fault and nothing is proven.*
**03:34, the second run of that form, on nine others, twice two people:** moved 9 (`was` 2), came 9, lit 9, somebody came and went 12 of 12, same 9; gone 6 (`was` 9): missed. All three overlooked it altogether.
**`--all --cases gone`:** does this form overlook more than today's question, or do both overlook as much? `was` counts as right as soon
as anything is different, so here it goes by the words, whether they tell of the box. **Bar, before the run:** `now` tells of it in at most three of 45 fewer than `was`.
**30 December, 16:05, on the lamp among people:** of 44 pages on which only somebody was told as different, 22 were asked all the same; read by hand (the PM, 8215700807 on #13196) a thing was different in 7, and in 15 there was none.
So the look says "yes" to a thing where there's only somebody, which the nine recordings had hardly shown. `named` asks which thing it is, by its name, or "no": a yes costs nothing, a name has to be found. The program reads
it as it stands: whatever doesn't begin with a no is a thing. **Bars, before the run,** `--all --cases moved` over the people of all runs, and `came`, `gone`, `lit` over nine: in `moved` `named` asks at most half as often as `now`, *and* it finds
the thing in each of the three in no more than one of nine fewer. If `now` asks in fewer than five of `moved`, the pictures don't show the fault and nothing is proven."""
import argparse, base64, collections, hashlib, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures  # noqa: E402

WAYS = {"was": HERE / "was.md", "now": OS / "deploy/robots/lamp/thought/describe-again.md", "named": HERE / "named.md"}
CASES = {"moved": ("first", "second"), "came": ("first", "second box"), "gone": ("second box", "first"), "lit": ("first dark", "second lit"),
         "somebody came": ("without", "with"), "somebody went": ("with", "without"), "same": ("first", "first")}
WHO = ("somebody came", "somebody went")
# Whether its own words tell of what was drawn there, for the column beside: `was` is right in `gone` also where it tells of a mouth alone.
DRAWN = re.compile(r"(?i)\b(red|blue|black|white|striped|box|gift|block\w*|logo|graphic|shape|object|screen|monitor|rectangle|lit)\b")
WORDS = "Two pictures of the same place, the older one first. The one you last wrote down was taken 22 s ago, the one you see now 0 s ago."
SMALL, WIDE = 320, 800


BOX_DRAWN = [([(26, 330), (150, 330), (172, 352), (40, 356)], (30, 45, 60)), ([(20, 240), (130, 240), (130, 340), (20, 340)], (34, 30, 176)),
             ([(130, 240), (160, 210), (160, 306), (130, 340)], (24, 20, 120)), ([(16, 240), (48, 206), (164, 206), (134, 240)], (60, 52, 214)),
             ([(16, 240), (134, 240), (134, 256), (16, 256)], (44, 38, 196)), ([(68, 240), (84, 240), (84, 340), (68, 340)], (190, 220, 240)),
             ([(68, 240), (98, 206), (114, 206), (84, 240)], (200, 230, 250))]
# A screen on its foot, and what shows on it once it is lit.
DARK = [([(84, 318), (116, 318), (116, 344), (84, 344)], (70, 70, 70)), ([(56, 342), (144, 342), (152, 354), (48, 354)], (80, 80, 80)),
        ([(12, 212), (188, 212), (188, 320), (12, 320)], (60, 60, 60)), ([(18, 218), (182, 218), (182, 314), (18, 314)], (26, 24, 22))]
LIT = [*DARK[:3], ([(18, 218), (182, 218), (182, 314), (18, 314)], (250, 215, 150)), ([(18, 218), (182, 218), (182, 230), (18, 230)], (255, 160, 60)),
       *[([(30, y), (right, y), (right, y + 6), (30, y + 6)], (255, 255, 255)) for y, right in ((242, 150), (256, 168), (270, 120), (284, 160), (298, 100))]]


def without(rows):
    """The plain wall and whoever stood before it taken out: each line goes from its left edge to its right one."""
    out, edge = [], 10
    for row in rows:
        wide = len(row) // 3
        left, right = ([sum(row[3 * x + c] for x in part) / edge for c in range(3)] for part in (range(edge), range(wide - edge, wide)))
        out.append(bytes(min(255, max(0, round(left[c] + (right[c] - left[c]) * x / (wide - 1)))) for x in range(wide) for c in range(3)))
    return out


def drawn(rows, shapes):
    """The shapes in the lower left corner."""
    rows, down = [bytearray(row) for row in rows], len(rows) - 366

    def fill(corners, colour):
        corners = [(x, y + down) for x, y in corners]
        for y in range(min(y for _, y in corners), max(y for _, y in corners)):
            cuts = [ax + (y - ay) * (bx - ax) / (by - ay) for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]) if min(ay, by) <= y < max(ay, by)]
            for left, right in zip(sorted(cuts)[::2], sorted(cuts)[1::2]):
                for x in range(int(left), int(right)):
                    old = rows[y][3 * x + 1]
                    rows[y][3 * x:3 * x + 3] = bytes(min(255, c * (200 + old // 3) // 256) for c in colour)
    for corners, colour in shapes:
        fill(corners, colour)
    return [bytes(row) for row in rows]


def made(still, folder, number):
    """The four pictures of one recording as JPEGs of 320, in base64."""
    whole, out = {"at": [0.5, 0.5], "share": 1.0}, {}
    for name, at, checksum in zip(("first", "second"), still["at"], still["sha256"]):
        source = pictures.fetched({"url": still["url"].replace("{at}", str(at)), "sha256": checksum}, folder)
        bmp = folder / "one.bmp"
        subprocess.run(["sips", "-s", "format", "bmp", str(source), "--out", str(bmp)], check=True, stdout=subprocess.DEVNULL)
        wide = [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(bmp), whole, WIDE)]
        shown = {name: wide, name + " box": drawn(wide, BOX_DRAWN), name + (" dark" if name == "first" else " lit"): drawn(wide, DARK if name == "first" else LIT)}
        if still.get("came"):
            shown["without" if name == "first" else "with"] = wide
        elif still.get("wall") and name == "first":
            shown.update({"with": wide, "without": without(wide)})
        for title, rows in shown.items():
            pictures._write_bmp(bmp, [bytes(row) for row in pictures._shrunk(WIDE, len(rows), rows, whole, SMALL)])
            to = folder / f"{number}-{title.replace(' ', '-')}.jpg"
            subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "75", str(bmp), "--out", str(to)], check=True, stdout=subprocess.DEVNULL)
            out[title] = base64.b64encode(to.read_bytes()).decode()
    return {name: one for name, one in out.items() if name in ("with", "without")} if still.get("only") else out


def read(answer):
    """(what is different, whether a thing is, whether somebody came or went, whether both were answered), as `describe::read` and `describe::New` have it."""
    said = {}
    for line in reversed([line.strip() for line in answer.splitlines() if line.strip() and not line.strip().startswith("```")]):
        found = re.match(r"^\W*(changed|new|thing|who|seen)\W*?:[ *]*(.*)$", line, re.I)
        if not found or found[1].lower() in said:
            break
        said[found[1].lower()] = found[2].strip()

    def yes(name):
        word = (re.findall(r"[^\W_]+", said.get(name, "")) or [""])[0].lower()
        return {"yes": True, "no": False}.get(word)
    new = "" if yes("changed") is False else said.get("new", "")
    return new, bool(new) and yes("thing") is not False, bool(new) and yes("who") is True, None not in (yes("thing"), yes("who"))


def behind_thing(answer):
    """What stood behind `thing:`, as it was written, and whether it says "none" in a word the program doesn't take for a no (`yes_or_no`; Reviewer 5): on the lamp that is a thing."""
    found = re.findall(r"^\W*thing\W*?:[ *]*(.*)$", answer, re.M | re.I)
    said = found[-1].strip() if found else "(no such line)"
    return said, bool(re.fullmatch(r"\W*(none|nothing|nobody|n/?a|not? thing|no one)?\W*", said, re.I)) and not re.match(r"\W*no\b(?! one)", said, re.I)


def right(case, thing, who, way):
    """Whether it asks as it should, in a busy room and in a quiet one (`Fresh::saw`, and the condition in `Stream`)."""
    busy = thing and not who
    quiet = busy or who
    if way == "was" and case in WHO:
        return quiet
    return (busy, quiet) == ((False, False) if case in ("moved", "same") else (False, True) if case in WHO else (True, True))


def asked(prompt, older, newer):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    shown = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in (older, newer)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700,
            "messages": [{"role": "system", "content": prompt}, {"role": "user", "content": [{"type": "text", "text": WORDS + "\n/no_think"}, *shown]}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def run(shown, ways, rounds, ask, cases=tuple(CASES)):
    prompts, sums, failed = {way: WAYS[way].read_text(encoding="utf-8").strip() for way in ways}, collections.Counter(), 0
    for _ in range(rounds):
        for number, one in enumerate(shown, 1):
            for case, (older, newer) in CASES.items():
                if case not in cases or older not in one or newer not in one:
                    continue
                for way in ways:
                    try:
                        answer, failed = ask(prompts[way], one[older], one[newer]), 0
                    except (OSError, KeyError, ValueError) as error:
                        failed += 1
                        print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                        if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                            print("ended: refused, or two in a row")
                            return sums
                        time.sleep(20)
                        continue
                    new, thing, who, both = read(answer)
                    said, empty = behind_thing(answer)
                    sums[way, "none in other words"] += bool(new) and empty
                    sums[way, case] += 1
                    sums[way, case, "right"] += right(case, thing, who, way)
                    sums[way, case, "named"] += bool(DRAWN.search(new))
                    sums[way, "answers"] += bool(new)
                    sums[way, "both"] += bool(new) and both
                    print(f"{number} · {case} · {way} · {'right' if right(case, thing, who, way) else 'WRONG'} · {'a thing' if thing else '-'} · {'who' if who else '-'} · {new or '-'} · thing: {said if new else '-'}", flush=True)
    return sums


def show(sums, ways, cases=tuple(CASES)):
    print("\n| case | " + " | ".join(f"{way}: right" for way in ways) + " |\n|---|" + "---:|" * len(ways))
    for case in cases:
        print(f"| {case} | " + " | ".join(f"{sums[way, case, 'right']} of {sums[way, case]}" for way in ways) + " |")
    print("\nIts words tell of what was drawn there: " + " · ".join(f"{case}, " + ", ".join(f"{way} {sums[way, case, 'named']} of {sums[way, case]}" for way in ways) for case in cases if case in ("came", "gone", "lit")))
    print("\nBehind `thing:` nothing, or \"none\" in a word that isn't no, which the program takes for a thing: " + " · ".join(f"{way} {sums[way, 'none in other words']}" for way in ways))
    if "now" in ways:
        print(f"\nBoth lines with a yes or a no: {sums['now', 'both']} of {sums['now', 'answers']} answers of `now` that say something is different.")


def test():
    assert read("changed: yes\nnew: they lean back\nthing: no\nwho: no\nseen: Somebody.") == ("they lean back", False, False, True)
    assert read("Let me see.\n**changed:** yes\n**new:** a child\n**thing:** No.\n**who:** yes, at the door\n**seen:** Two.") == ("a child", False, True, True)
    assert read("changed: no\nnew: a box\nthing: yes\nwho:\nseen:")[:3] == ("", False, False) and read("changed: yes\nnew: a box\nseen: x") == ("a box", True, False, False)
    assert right("moved", False, False, "now") and not right("moved", False, True, "now") and right("gone", True, False, "now") and right("somebody came", True, False, "was")
    assert not right("somebody came", True, False, "now") and right("somebody came", False, True, "now") and right("somebody came", True, True, "now") and not right("came", True, True, "now")

    def fake(prompt, older, newer):
        what = "a red box" if "box" in older + newer else "the screen is lit" if "lit" in newer else ""
        who = "a child came in" if "with" in newer else ""
        kinds = f"\nthing: {'yes' if what else 'no'}\nwho: {'yes' if who else 'no'}" if "thing:" in prompt else ""
        return "changed: no" if older == newer else f"changed: yes\nnew: {what or who or 'they smile'}{kinds}\nseen: x"
    # `named`: a name is a thing, a no is none, and nothing said is one, as in the program.
    assert read("changed: yes\nnew: a cup\nthing: a white cup\nwho: no\nseen: x")[1] and not read("changed: yes\nnew: they lean\nthing: no, only somebody\nwho: no\nseen: x")[1]
    assert [behind_thing(f"new: x\nthing: {one}\nwho: no")[1] for one in ("none", "Nothing.", "-", "", "nobody", "no", "No.", "no, only somebody", "a notebook", "yes")] == [True] * 5 + [False] * 5
    named, now = (WAYS[way].read_text(encoding="utf-8").splitlines() for way in ("named", "now"))
    assert [one[:6] for one, other in zip(named, now) if one != other] == ["thing:"] and len(named) == len(now)
    names = [name for pair in CASES.values() for name in pair]
    sums = run([{name: name for name in names}, {name: name for name in ("with", "without")}], ("was", "now"), 1, fake)
    show(sums, ("was", "now"))
    assert (sums["was", "moved", "right"], sums["now", "moved", "right"], sums["now", "lit", "right"], sums["now", "somebody came", "right"], sums["now", "same", "right"], sums["now", "both"]) == (0, 1, 1, 2, 1, sums["now", "answers"])
    grey = [bytes([10, 20, 30] * 400 + [90, 90, 90] * 400)] * 450
    assert len(drawn(grey, LIT)) == 450 and without(grey)[0][:3] == bytes([10, 20, 30]) and without(grey)[0][-3:] == bytes([90, 90, 90])


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--rounds", type=int, default=1)
    given.add_argument("--ways", default="was,now")
    given.add_argument("--all", action="store_true")
    given.add_argument("--cases", default=",".join(CASES))
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    folder, ways = pathlib.Path(given.folder or tempfile.mkdtemp(prefix="apart-")), tuple(given.ways.split(","))
    cases = tuple(given.cases.split(","))
    if set(cases) - set(CASES):
        sys.exit(f"no such case: {set(cases) - set(CASES)}")
    shown = [made(still, folder, number) for number, still in enumerate(json.loads((HERE / ("all.json" if given.all else "pictures.json")).read_text())["stills"], 1)]
    print(f"{len(shown)} recordings, {sum(older in one and newer in one for one in shown for case, (older, newer) in CASES.items() if case in cases) * len(ways) * given.rounds} calls")
    if given.dry:
        print(folder)
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    show(run(shown, ways, given.rounds, asked, cases), ways, cases)


if __name__ == "__main__":
    sys.exit(main())
