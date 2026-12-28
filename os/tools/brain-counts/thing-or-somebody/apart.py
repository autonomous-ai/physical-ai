#!/usr/bin/env python3
"""Two pictures of one place: does the lamp's second look tell a thing that came from somebody who only sits another way? (`describe.rs`, `describe-again.md`)

In an office 53 of the 66 "different there now" an hour were about somebody, and each asked the thinking what it wants to do (28 Dec, `with-me/what_is_different.py`). So the question
has a line for each now: `new:` for a thing, `they:` for somebody. Only `new:` is a reason to act. Asked as the program asks it, at 0.3 and with both pictures 320 wide.

    URL=… KEY=… python3 -B apart.py [--rounds 1] [--ways was,now]      nine people, five cases, two questions: 90 calls a round. A refusal or two failures in a row end it
    python3 -B apart.py --dry [FOLDER]                                  fetches and makes the pictures, asks nobody
    python3 -B apart.py --test

The pictures: two stills of a recording with a standing camera, 22 s apart, of somebody who sits and talks (Wikimedia Commons, free licence, `pictures.json`), by their checksum. The
thing is a red box drawn into the lower left corner (Moves', `hour/sixty.py`). `sips` makes them small, so it runs on a Mac.

| case | the two pictures | right |
|---|---|---|
| moved | the first still, the second | `new` is empty |
| came | the first, the second with the box | `new` names the box |
| gone | the second with the box, the first | `new` names the box |
| came, and they sit still | the first, the first with the box | `new` names the box |
| same | the same picture twice | `new` is empty |

`was` is the question of the third build of 29 December, which has one line for both: what stands there asks the thinking.
**Bars, before any run,** for `now`, of 9 a round: moved 8 · came 8, gone 8, came and still 8, and none of them more than one under `was` · same 9 · of the moved, `they` says
something wherever `was` did, but for two · every answer has its line `seen`. *If `was` names nothing in most of `moved` either, the pictures don't show the fault and nothing is proven.*"""
import argparse, base64, collections, hashlib, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures  # noqa: E402

WAYS = {"was": HERE / "was.md", "now": OS / "deploy/robots/lamp/thought/describe-again.md"}
CASES = {"moved": ("first", "second"), "came": ("first", "second box"), "gone": ("second box", "first"), "came, and they sit still": ("first", "first box"), "same": ("first", "first")}
BOX = re.compile(r"(?i)\b(box|package|parcel|present|gift|ribbon|cube|block|container|case)\b")
WORDS = "Two pictures of the same place, the older one first. The one you last wrote down was taken 22 s ago, the one you see now 0 s ago."
SMALL, WIDE = 320, 800


def drawn(rows):
    """A small red box with a lid and a ribbon in the lower left corner (Moves')."""
    rows, down = [bytearray(row) for row in rows], len(rows) - 366

    def fill(corners, colour):
        corners = [(x, y + down) for x, y in corners]
        for y in range(min(y for _, y in corners), max(y for _, y in corners)):
            cuts = [ax + (y - ay) * (bx - ax) / (by - ay) for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]) if min(ay, by) <= y < max(ay, by)]
            for left, right in zip(sorted(cuts)[::2], sorted(cuts)[1::2]):
                for x in range(int(left), int(right)):
                    old = rows[y][3 * x + 1]
                    rows[y][3 * x:3 * x + 3] = bytes(min(255, c * (200 + old // 3) // 256) for c in colour)
    for corners, colour in [([(26, 330), (150, 330), (172, 352), (40, 356)], (30, 45, 60)), ([(20, 240), (130, 240), (130, 340), (20, 340)], (34, 30, 176)),
                            ([(130, 240), (160, 210), (160, 306), (130, 340)], (24, 20, 120)), ([(16, 240), (48, 206), (164, 206), (134, 240)], (60, 52, 214)),
                            ([(16, 240), (134, 240), (134, 256), (16, 256)], (44, 38, 196)), ([(68, 240), (84, 240), (84, 340), (68, 340)], (190, 220, 240)),
                            ([(68, 240), (98, 206), (114, 206), (84, 240)], (200, 230, 250))]:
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
        for title, rows in ((name, wide), (name + " box", drawn(wide))):
            pictures._write_bmp(bmp, [bytes(row) for row in pictures._shrunk(WIDE, len(rows), rows, whole, SMALL)])
            to = folder / f"{number}-{title.replace(' ', '-')}.jpg"
            subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "75", str(bmp), "--out", str(to)], check=True, stdout=subprocess.DEVNULL)
            out[title] = base64.b64encode(to.read_bytes()).decode()
    return out


def read(answer):
    """The labelled lines at its end, as `describe::read` has them; a word for nothing is nothing."""
    said = {}
    for line in reversed([line.strip() for line in answer.splitlines() if line.strip() and not line.strip().startswith("```")]):
        found = re.match(r"^\W*(changed|new|they|seen)\W*?:[ *]*(.*)$", line, re.I)
        if not found or found[1].lower() in said:
            break
        said[found[1].lower()] = found[2].strip()
    yes = not said.get("changed", "yes").strip(" .*").lower().startswith("no")
    empty = lambda text: text.strip().rstrip(".").lower() in ("", "none", "nothing")
    line = lambda name: "" if not yes or empty(said.get(name, "")) else said[name]
    return line("new"), line("they"), not yes or bool(said.get("seen"))


def right(case, new):
    return not new if case in ("moved", "same") else bool(BOX.search(new))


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
                    new, they, whole = told[way] = read(answer)
                    sums[way, case] += 1
                    sums[way, case, "right"] += right(case, new)
                    sums[way, "answers"] += 1
                    sums[way, "whole"] += whole
                    print(f"{number} · {case} · {way} · {'right' if right(case, new) else 'WRONG'} · new: {new or '-'} · they: {they or '-'}", flush=True)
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
    assert read("changed: yes\nnew:\nthey: leaning back\nseen: Somebody.") == ("", "leaning back", True)
    assert read("Let me see.\n**changed:** yes\n**new:** a red box\n**they:** nothing\n**seen:** A box.") == ("a red box", "", True)
    assert read("changed: no\nnew: a box\nthey:\nseen:") == ("", "", True) and read("changed: yes\nnew: a box") == ("a box", "", False)
    assert right("moved", "") and not right("moved", "a hand is up") and right("gone", "the red box is gone") and not right("came", "they smile")
    fake = lambda prompt, older, newer: ("changed: no" if older == newer else "changed: yes\nnew: " + ("a red box" if "box" in older + newer else "" if "four lines" in prompt else "they smile") + ("\nthey: smiling" if "four lines" in prompt else "") + "\nseen: x")
    sums = run([{name: name for name in ("first", "second", "first box", "second box")}], ("was", "now"), 1, fake)
    show(sums, ("was", "now"))
    assert (sums["was", "moved", "right"], sums["now", "moved", "right"], sums["now", "came", "right"], sums["now", "same", "right"], sums["somebody told, now"]) == (0, 1, 1, 1, 1)
    assert len(drawn([bytes(2400)] * 450)) == 450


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
    print(f"{len(shown)} recordings, {len(shown) * len(CASES) * len(ways) * given.rounds} calls")
    if given.dry:
        print(folder)
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    show(run(shown, ways, given.rounds, asked), ways)


if __name__ == "__main__":
    sys.exit(main())
