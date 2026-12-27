#!/usr/bin/env python3
"""Does the lamp's second look see what is new, and say that alone? (#13006; the pictures are those of anew.py)

Beside its steps `pai-thought` shows its model the picture it last wrote down and the one of now, and never its old words (describe.rs). With
describe-again.md as it stood it named the red box in 6 of 6 and said "no" to the same picture in 6 of 6 (27 Dec, 18:41), in up to 100 words, all
that was there before among them. second_look_new.md asks for a line `new:` besides, and that line alone goes to the next step
(`moves/what-is-new`). Asked as the program asks it, 23 minutes between the two pictures:
  box     without the box, then with it                 right: "changed: yes", `new` names the box and nothing that was there (mug, croissant, book)
  gone    with it, then without                         right: "changed: yes", `new` names the box
  same    the same picture twice                        right: "changed: no", or nothing in `new`
  turned  the same desk, the head turned by a little    right: nothing in `new`
  far     the same, turned by four times as much        right: nothing in `new`
  moved   the box lies further down, the head is still   right: `new` names the box
First run, 27 Dec, before 18:50, second_look_new.md, the first four, read by eye: box 6 of 6, gone 6, same 6, turned 4: "the notebook has shifted slightly".
The model isn't told that the head is its own and turns. second_look_head.md says so, and nothing else differs.
Written before the second run, of 6 each, for `head`: box, gone, same and moved 6, or no fewer than `new` where that has less; turned and far 5 or more.
`new` had 16 words at the most with the box, one more than its first bar; 20 is the bar now.

Second run, 27 Dec, before 18:52: `head` box, gone, same, turned 6 of 6; far 0 of 6 ("a croissant appeared"), moved 1 of 6 (`new` 0 of 6).
BOTH RUNS SHOWED PICTURES OF 800 PIXELS. The lamp's second look gets those of 320 (describe.rs takes `Frame::data_url`, the small one).
Third: `told` says with the two pictures how the head turned between them, which the eyes know from `body/joint_states`; `small` is the same with 320.
  both    the head turned by a little, and the box came  right: `new` names the box
Written before the third run, of 6 each, for `told`: box, same, both 6; turned, far, moved 5 or more. `small` has no bar: it says whether the size matters.

  second_look.py dry       makes the pictures, sends nothing
  second_look.py [TIMES]   10 calls, or so many times 10 (6 for the bars): `told` box, same, moved, turned, far, both, `small` box, same, moved, both; the environment as in lessons.py, HOUR_PHOTOS as in sixty.py. Prints all."""
import base64, pathlib, re, subprocess, sys, tempfile, time, urllib.error

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons, sixty

PROMPTS = {name: (pathlib.Path(__file__).resolve().parent / f"second_look_{name}.md").read_text().strip() for name in ("told", "head", "new")}
PROMPTS["small"] = PROMPTS["told"]
TURNED = {"turned": "3 degrees to the right", "far": "12 degrees to the right", "both": "3 degrees to the left"}
WAS_THERE = re.compile(r"(?i)\b(mug|cup|coffee|croissant|pastry|bread)\b")
WORDS = "Two pictures, the older one first. The one you last wrote down was taken 23 min ago, the one you see now 0 s ago."


def body(prompt, name, older, newer):
    way = f"Between them your head turned {TURNED[name]}." if name in TURNED else "Your head looked the same way both times."
    words = f"{WORDS} {way}" if prompt in ("told", "small") else WORDS
    pictures = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}} for picture in (older, newer)]
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False, "messages": [
        {"role": "system", "content": PROMPTS[prompt]}, {"role": "user", "content": [{"type": "text", "text": words + "\n/no_think"}, *pictures]}]}


def jpeg(folder, name, rows, wide=None):
    if wide:
        rows = sixty.pictures._shrunk(len(rows[0]) // 3, len(rows), [bytes(row) for row in rows], {"at": [0.5, 0.5], "share": 1.0}, wide)
    bmp, to = folder / "made.bmp", folder / f"{name}.jpg"
    sixty.pictures._write_bmp(bmp, [bytes(row) for row in rows])
    subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "75", str(bmp), "--out", str(to)], check=True, stdout=subprocess.DEVNULL)
    return base64.b64encode(to.read_bytes()).decode()


def rows_of(folder, name):
    bmp = folder / "made.bmp"
    subprocess.run(["sips", "-s", "format", "bmp", str(folder / f"{name}-800.jpg"), "--out", str(bmp)], check=True, stdout=subprocess.DEVNULL)
    return [bytearray(row) for row in sixty.pictures._read_bmp(bmp)[2]]


def pairs(folder, wide=None):
    made = lambda name, rows: jpeg(folder, f"{name}-{wide}", rows, wide)
    without, with_box = rows_of(folder, "before"), rows_of(folder, "after")
    seen = lambda at, columns, rows=without: [row[at * 3:(at + columns) * 3] for row in rows]
    down = [bytearray(row) for row in without]
    # The box with the wood around it, 160 rows further down.
    for y in range(204, 358):
        down[y + 160][8 * 3:176 * 3] = with_box[y][8 * 3:176 * 3]
    no, yes = made("no", without), made("yes", with_box)
    return {"box": (no, yes), "gone": (yes, no), "same": (no, no), "moved": (yes, made("down", down)),
            "turned": (made("l40", seen(0, 760)), made("r40", seen(40, 760))),
            "far": (made("l160", seen(0, 640)), made("r160", seen(160, 640))),
            "both": (made("b40", seen(40, 760)), made("b0", seen(0, 760, with_box)))}


def judged(name, answer):
    said = dict(re.findall(r"(?im)^\W*(changed|new|seen)\W*:[ *]*(.*)$", answer))
    said = {label.lower(): words.strip() for label, words in said.items()}
    new = said.get("new", "") if said.get("changed", "").lower().startswith("yes") else ""
    was = bool(WAS_THERE.search(new))
    return new, {"box": bool(sixty.BOX.search(new)) and not was, "gone": bool(sixty.BOX.search(new)) and not was, "same": not new, "turned": not new, "far": not new, "moved": bool(sixty.BOX.search(new)) and not was,
                 "both": bool(sixty.BOX.search(new)) and not was}[name]


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="second-look-")))
    shown, small = pairs(folder), pairs(folder, 320)
    asks = {("told", name): body("told", name, *shown[name]) for name in ("box", "same", "moved", "turned", "far", "both")}
    asks |= {("small", name): body("small", name, *small[name]) for name in ("box", "same", "moved", "both")}
    if argv == ["dry"]:
        print({name: len(str(ask)) for name, ask in asks.items()}, folder)
        return
    late, used, rows = 0, [0, 0], []
    for n, (prompt, name) in enumerate(list(asks) * int(argv[0] if argv else 1)):
        began = time.time()
        try:
            answer, told, said = lessons.ask(asks[prompt, name], 20 if n else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("left out:", name, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used = 0, [used[0] + told, used[1] + said]
        new, right = judged(name, answer)
        rows.append(((prompt, name), right, len(new.split())))
        print(f"== {prompt} {name}, {time.time() - began:.1f} s, {'right' if right else 'NOT right'}\n{answer.strip()}\n", flush=True)
    print("| | right | words in `new`, the most |\n|---|---:|---:|")
    for name in asks:
        mine = [row for row in rows if row[0] == name]
        print(f"| {' '.join(name)} | {sum(row[1] for row in mine)} of {len(mine)} | {max((row[2] for row in mine), default=0)} |")
    long = [row[2] for row in rows if row[0][1] in ("box", "both")]
    print(f"with the box, 20 words or fewer: {sum(0 < n <= 20 for n in long)} of {len(long)}")
    print(f"tokens in {used[0]}, out {used[1]}")


if __name__ == "__main__":
    main(sys.argv[1:])
