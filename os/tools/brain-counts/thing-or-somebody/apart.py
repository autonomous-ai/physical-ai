#!/usr/bin/env python3
"""Two pictures of one place: does the lamp's second look keep somebody who only sits another way apart from what is new there? (`describe.rs`, `describe-again.md`)

In an office 53 of the 66 "different there now" an hour were about somebody, and each asked the thinking what it wants to do (28 Dec, `with-me/what_is_different.py`). So the question
has a line for each now: `they:` for somebody who is in both pictures, `who:` for who came or went, `new:` for a thing. `new:` is a reason to act, `who:` until the room is busy. Asked as the program asks it, at 0.3, both pictures 320 wide.

    URL=… KEY=… python3 -B apart.py [--rounds 1] [--ways was,now]      114 calls a round. A refusal or two failures in a row end it
    python3 -B apart.py --dry [FOLDER]                                  fetches and makes the pictures, asks nobody
    python3 -B apart.py --test

The pictures: two stills of a recording with a standing camera, 22 s apart, of somebody who sits and talks (Wikimedia Commons, free licences, `pictures.json`), by their checksum. A red box
(Moves', `hour/sixty.py`) and a screen are drawn into the lower left corner. Before a plain wall the person is taken out by the wall beside them. `sips` makes them small, so it runs on a Mac.

| case | the two pictures | right | how many |
|---|---|---|---:|
| moved | the first still, the second | `new` and `who` are empty | 9 |
| came | the first, the second with the box | `new` names the box | 9 |
| gone | the second with the box, the first | `new` names the box | 9 |
| lit | the first with a dark screen, the second with it lit | `new` names the screen | 9 |
| somebody came | nobody, then somebody; once a child that runs in beside somebody | `who` names somebody, and `new` is empty or names no person | 6 |
| somebody went | the same the other way round | the same | 6 |
| same | the same picture twice | `new` is empty | 9 |

`was` is the question of the third build of 29 December, which has one line for both: what stands there asks the thinking.
**Read, 02:27, the first text on nine other people:** moved 5 of 9 (`was` 1), came 9, gone 7, same 9: missed. `new:` stood first there and took in the people as well, and it left out who came in and what is lit
(Brain Loop). `object` wasn't taken for the box, twice under `was`.
**02:45, the second text, `they` and `new` alone, on nine others:** moved 8, came 9, gone 7 (`was` 9), lit 8, somebody came and went 5 of 5, same 9: missed by `gone`, and in a full office who comes and goes had to be apart.
**Bars, before any run of this text,** for `now`: moved 8 · came 8 · gone 8 · lit 7 · somebody came 5, went 5 · same 9; in came, gone and lit at most one under `was` · of the moved, `they` says
something wherever `was` did, but for two · every answer has its line `seen`. *If `was` names nothing in most of `moved` either, the pictures don't show the fault and nothing is proven.*"""
import argparse, base64, collections, hashlib, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures  # noqa: E402

WAYS = {"was": HERE / "was.md", "now": OS / "deploy/robots/lamp/thought/describe-again.md"}
CASES = {"moved": ("first", "second"), "came": ("first", "second box"), "gone": ("second box", "first"), "lit": ("first dark", "second lit"),
         "somebody came": ("without", "with"), "somebody went": ("with", "without"), "same": ("first", "first")}
WHO = ("somebody came", "somebody went")
BOX = re.compile(r"(?i)\b(box|package|parcel|present|gift|ribbon|cube|block|container|case|object|item|thing)\b")
SCREEN = re.compile(r"(?i)\b(screen|monitor|display|laptop|computer|tablet|tv|television|panel|frame|window|lit|glow\w*)\b")
SOMEBODY = re.compile(r"(?i)\b(somebody|someone|person|people|man|woman|child|boy|girl|kid|toddler|baby|they|nobody|he|she)\b")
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
    """The labelled lines at its end, as `describe::read` has them; a word for nothing is nothing."""
    said = {}
    for line in reversed([line.strip() for line in answer.splitlines() if line.strip() and not line.strip().startswith("```")]):
        found = re.match(r"^\W*(changed|new|they|who|seen)\W*?:[ *]*(.*)$", line, re.I)
        if not found or found[1].lower() in said:
            break
        said[found[1].lower()] = found[2].strip()
    yes = not said.get("changed", "yes").strip(" .*").lower().startswith("no")
    empty = lambda text: text.strip().rstrip(".").lower() in ("", "none", "nothing")
    line = lambda name: "" if not yes or empty(said.get(name, "")) else said[name]
    return line("new"), line("they"), line("who"), not yes or bool(said.get("seen"))


def right(case, new, who, way):
    if case in ("moved", "same"):
        return not new and not who
    if case in WHO:
        return bool(SOMEBODY.search(new)) if way == "was" else bool(who) and not SOMEBODY.search(new)
    return bool((SCREEN if case == "lit" else BOX).search(new))


def asked(prompt, older, newer):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    shown = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in (older, newer)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700,
            "messages": [{"role": "system", "content": prompt}, {"role": "user", "content": [{"type": "text", "text": WORDS + "\n/no_think"}, *shown]}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def run(shown, ways, rounds, ask):
    prompts, sums, failed = {way: WAYS[way].read_text(encoding="utf-8").strip() for way in ways}, collections.Counter(), 0
    for _ in range(rounds):
        for number, one in enumerate(shown, 1):
            for case, (older, newer) in CASES.items():
                if older not in one or newer not in one:
                    continue
                told = {}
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
                    new, they, who, whole = told[way] = read(answer)
                    sums[way, case] += 1
                    sums[way, case, "right"] += right(case, new, who, way)
                    sums[way, "answers"] += 1
                    sums[way, "whole"] += whole
                    print(f"{number} · {case} · {way} · {'right' if right(case, new, who, way) else 'WRONG'} · new: {new or '-'} · who: {who or '-'} · they: {they or '-'}", flush=True)
                if case == "moved" and len(told) == 2 and told["was"][0]:
                    sums["somebody told, was"] += 1
                    sums["somebody told, now"] += bool(told["now"][1])
    return sums


def show(sums, ways):
    print("\n| case | " + " | ".join(f"{way}: right" for way in ways) + " |\n|---|" + "---:|" * len(ways))
    for case in CASES:
        print(f"| {case} | " + " | ".join(f"{sums[way, case, 'right']} of {sums[way, case]}" for way in ways) + " |")
    print("| with its line `seen` | " + " | ".join(f"{sums[way, 'whole']} of {sums[way, 'answers']}" for way in ways) + " |")
    if len(ways) == 2:
        print(f"\nOf the {sums['somebody told, was']} moved in which `was` told something, `now` tells it as about somebody in {sums['somebody told, now']}.")


def test():
    assert read("changed: yes\nnew:\nthey: leaning back\nseen: Somebody.") == ("", "leaning back", "", True)
    assert read("Let me see.\n**changed:** yes\n**they:** nothing\n**who:** a child\n**new:** a red box\n**seen:** A box.") == ("a red box", "", "a child", True)
    assert read("changed: no\nnew: a box\nthey:\nseen:") == ("", "", "", True) and read("changed: yes\nnew: a box") == ("a box", "", "", False)
    assert right("moved", "", "", "now") and not right("moved", "", "somebody", "now") and right("gone", "the red box is gone", "", "now") and not right("came", "they smile", "", "was")
    assert right("lit", "the screen is lit now", "", "now") and right("somebody went", "nobody is there any more", "", "was")
    assert right("somebody came", "", "a child", "now") and not right("somebody came", "a child came in", "a child", "now") and not right("somebody came", "a child", "", "now")

    def fake(prompt, older, newer):
        apart, what = "they:" in prompt, "a red box" if "box" in older + newer else "the screen is lit" if "lit" in newer else ""
        who = "a child came in" if "with" in newer else ""
        if older == newer:
            return "changed: no"
        return f"changed: yes\nthey: smiling\nwho: {who}\nnew: {what}\nseen: x" if apart else f"changed: yes\nnew: {what or who or 'they smile'}\nseen: x"
    names = [name for pair in CASES.values() for name in pair]
    sums = run([{name: name for name in names}, {name: name for name in ("with", "without")}], ("was", "now"), 1, fake)
    show(sums, ("was", "now"))
    assert (sums["was", "moved", "right"], sums["now", "moved", "right"], sums["now", "lit", "right"], sums["now", "somebody came", "right"], sums["now", "same", "right"], sums["somebody told, now"]) == (0, 1, 1, 2, 1, 1)
    grey = [bytes([10, 20, 30] * 400 + [90, 90, 90] * 400)] * 450
    assert len(drawn(grey, LIT)) == 450 and without(grey)[0][:3] == bytes([10, 20, 30]) and without(grey)[0][-3:] == bytes([90, 90, 90])


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--rounds", type=int, default=1)
    given.add_argument("--ways", default="was,now")
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    folder, ways = pathlib.Path(given.folder or tempfile.mkdtemp(prefix="apart-")), tuple(given.ways.split(","))
    shown = [made(still, folder, number) for number, still in enumerate(json.loads((HERE / "pictures.json").read_text())["stills"], 1)]
    print(f"{len(shown)} recordings, {sum(older in one and newer in one for one in shown for older, newer in CASES.values()) * len(ways) * given.rounds} calls")
    if given.dry:
        print(folder)
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    show(run(shown, ways, given.rounds, asked), ways)


if __name__ == "__main__":
    sys.exit(main())
