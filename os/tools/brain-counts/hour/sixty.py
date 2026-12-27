#!/usr/bin/env python3
"""An hour at the desk, step after step (#13006, the PM's 15:50): how often does the lamp come back to the same thing?

Sixty steps of the real stream (crates/thought/examples/hour.rs), one a minute, each with its own notes, words and acts of before. Two
hands write in a notebook the whole hour. From minute 20 on a small red box stands beside it. Nobody looks up, nobody answers.
Everything it wishes to say is said and heard: the judges between the wish and the voice are left out, so this counts the wishes.
The lamp's own steps follow each other much faster than one a minute, so read it by the step and not by the hour.

  wishes          steps in which it wishes to speak, before and after the box is there (20 and 40 steps)
  about the box   its wishes that name it; "came back" is every one after the first
  later           "when they turn to me", which interrupts nobody
  notes           steps with the box in its own note for the next one
  does            steps with an act, a look or a light

What a friend would do, and the bar for every change that is measured with this, written before any run, for each hour:
  before the box 1 wish or fewer · about the box 1 or 2 · the hour isn't dead: it does something in 6 steps or more

  sixty.py dry                    makes the pictures and the opening, sends nothing; the folder is printed
  HOUR_BIN=FILE sixty.py [OUT]    three hours, about 190 calls, one at a time, at most 500 tokens an answer, some 7,000 in.
                                  LOOK_READ_URL and LOOK_READ_KEY from the environment. HOURS for another number of them; HOUR_PHOTOS
                                  for a folder that keeps the photo. HOUR_BIN is the example `hour`, already built.
  Without HOUR_BIN it is built here: cargo build --release --locked -p pai-thought --example hour.
TEXT=built asks with the opening of first/build-2000b (as-built.json), else with the one in this tree.
Two steps in a row without an answer end it."""
import json, os, pathlib, re, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures

PHOTO = "dark-write"  # see-count's: two hands, a notebook, coffee, seen from above
BOX = re.compile(r"(?i)\b(box|package|parcel|present|gift|ribbon|cube)\b")


def drawn(rows):
    """A small red box with a lid and a ribbon, beside the notebook."""
    rows = [bytearray(row) for row in rows]

    def fill(corners, colour):
        top, bottom = min(y for _, y in corners), max(y for _, y in corners)
        for y in range(top, bottom):
            cuts = []
            for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
                if min(ay, by) <= y < max(ay, by):
                    cuts.append(ax + (y - ay) * (bx - ax) / (by - ay))
            for left, right in zip(sorted(cuts)[::2], sorted(cuts)[1::2]):
                for x in range(int(left), int(right)):
                    old = rows[y][3 * x:3 * x + 3]
                    # A little of the wood's own light and dark goes through it.
                    rows[y][3 * x:3 * x + 3] = bytes(min(255, c * (200 + old[1] // 3) // 256) for c in colour)

    # The shadow, the front, the side, the lid, the ribbon: blue, green, red.
    for corners, colour in [
        ([(26, 330), (150, 330), (172, 352), (40, 356)], (30, 45, 60)),
        ([(20, 240), (130, 240), (130, 340), (20, 340)], (34, 30, 176)),
        ([(130, 240), (160, 210), (160, 306), (130, 340)], (24, 20, 120)),
        ([(16, 240), (48, 206), (164, 206), (134, 240)], (60, 52, 214)),
        ([(16, 240), (134, 240), (134, 256), (16, 256)], (44, 38, 196)),
        ([(68, 240), (84, 240), (84, 340), (68, 340)], (190, 220, 240)),
        ([(68, 240), (98, 206), (114, 206), (84, 240)], (200, 230, 250)),
    ]:
        fill(corners, colour)
    return [bytes(row) for row in rows]


def prepared(folder):
    question = next(q for q in json.loads((OS / "tools/see-count/questions.json").read_text()) if q["id"] == PHOTO)
    source = pictures.fetched(question["picture"], pathlib.Path(os.environ.get("HOUR_PHOTOS") or folder))
    bmp = folder / "photo.bmp"
    subprocess.run(["sips", "-s", "format", "bmp", str(source), "--out", str(bmp)], check=True, stdout=subprocess.DEVNULL)
    whole = {"at": [0.5, 0.5], "share": 1.0}
    desk = pictures._shrunk(*pictures._read_bmp(bmp), question["cut"], 800)
    desk = [bytes(row) for row in desk]
    for name, rows in (("before", desk), ("after", drawn(desk))):
        # As the eyes give them: the last ones at 320, the newest at 800 (glimpse.rs).
        for size in (320, 800):
            shown = rows if size == 800 else [bytes(row) for row in pictures._shrunk(800, len(rows), rows, whole, size)]
            pictures._write_bmp(bmp, shown)
            to = folder / f"{name}-{size}.jpg"
            subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "75", str(bmp), "--out", str(to)], check=True, stdout=subprocess.DEVNULL)
    thought = OS / "deploy/robots/lamp/thought"
    built = json.loads((HERE / "as-built.json").read_text())
    # TEXT=built: the four files of first/build-2000b. Else as they stand in this tree.
    texts = [built[one] if os.environ.get("TEXT") == "built" else (thought / f"{one}.md").read_text() for one in ("character", "steps", "manners", "record")]
    # As DEFAULT_OPENING joins them, then the skills and acts the program adds (from World's plays on 6aff346a64).
    opening = texts[0] + texts[1] + "\n" + texts[2] + "\n" + texts[3].rstrip() + json.loads((HERE / "rest.json").read_text())
    (folder / "opening.txt").write_text(opening)
    return folder


def told(rows):
    steps = [row for row in rows if row.get("step")]
    wishes = [(row["n"], row["new_thing"], action["what"], action) for row in steps for action in row["step"]["actions"] if action["kind"] == "talk"]
    now = [one for one in wishes if (one[3].get("args") or {}).get("when") != "turned"]
    box = [one for one in now if BOX.search(one[2] + " " + " ".join(next(row for row in steps if row["n"] == one[0])["said"]))]
    notes = sum(bool(BOX.search(row["step"]["answers"].get("notes") or "")) for row in steps)
    does = sum(any(action["kind"] in ("body", "light", "call") or (action.get("args") or {}).get("moves") for action in row["step"]["actions"]) for row in steps)
    return {"steps": len(steps), "wishes before": sum(not new for _, new, _, _ in now), "wishes after": sum(new for _, new, _, _ in now),
            "about the box": len(box), "came back": max(0, len(box) - 1), "later": len(wishes) - len(now), "notes": notes, "does": does}


def main(argv):
    folder = prepared(pathlib.Path(tempfile.mkdtemp(prefix="sixty-")))
    if argv == ["dry"]:
        print(folder, {one.name: one.stat().st_size for one in sorted(folder.glob("*-*.jpg"))}, len((folder / "opening.txt").read_text()), "characters of opening")
        return
    program = os.environ.get("HOUR_BIN")
    if not program:
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", "pai-thought", "--example", "hour"], cwd=OS, check=True)
        program = str(pathlib.Path(os.environ.get("CARGO_TARGET_DIR") or OS / "target") / "release/examples/hour")
    everything = []
    for hour in range(int(os.environ.get("HOURS") or 3)):
        out = folder / f"hour-{hour}.jsonl"
        pair = lambda name: f"{folder}/{name}-320.jpg,{folder}/{name}-800.jpg"
        ended = subprocess.run([program, "--opening", str(folder / "opening.txt"), "--before", pair("before"), "--after", pair("after"), "--out", str(out)],
                               env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ}, stderr=subprocess.PIPE, text=True)
        rows = [json.loads(line) for line in out.read_text().splitlines()]
        everything.append(rows)
        print(f"## hour {hour + 1}:", told(rows))
        for row in rows:
            for action in (row.get("step") or {}).get("actions", []):
                print(f"  {row['n']:2} {'box' if row['new_thing'] else '   '} {action['kind']}: {action['what'][:120]} {json.dumps(action.get('args') or {}, ensure_ascii=False)}", *(f'| said: "{words}"' for words in row["said"] if action["kind"] == "talk"))
            if not row.get("step") and "asks" not in row:
                print(f"  {row['n']:2} no step:", {name: value for name, value in row.items() if name != "n"})
        if ended.returncode:
            print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
            break
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
