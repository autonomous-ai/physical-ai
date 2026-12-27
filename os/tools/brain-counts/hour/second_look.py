#!/usr/bin/env python3
"""Does the lamp's second look see what is new, and say that alone? (#13006; the pictures are those of anew.py)

Beside its steps `pai-thought` shows its model the picture it last wrote down and the one of now, and never its old words (describe.rs). With
describe-again.md as it stood it named the red box in 6 of 6 and said "no" to the same picture in 6 of 6 (27 Dec, 18:41), in up to 100 words, all
that was there before among them. second_look_new.md asks for a line `new:` besides, and that line alone goes to the next step
(`moves/what-is-new`). Asked as the program asks it, 23 minutes between the two pictures:
  box     without the box, then with it                 right: "changed: yes", `new` names the box and nothing that was there (mug, croissant, book)
  gone    with it, then without                         right: "changed: yes", `new` names the box
  same    the same picture twice                        right: "changed: no", or nothing in `new`
  turned  the same desk, the head turned by a little    right: `new` names no thing that was there
Written before any run, of 6 each: box 6, gone 5 or more, same 6, turned 5 or more; `new` in 15 words or fewer in 11 of the 12 with the box.

  second_look.py dry       makes the pictures, sends nothing
  second_look.py [TIMES]   4 calls, or so many times 4 (6 for the bars); the environment as in lessons.py, HOUR_PHOTOS as in sixty.py. Prints all."""
import base64, pathlib, re, subprocess, sys, tempfile, time, urllib.error

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons, sixty

PROMPT = (pathlib.Path(__file__).resolve().parent / "second_look_new.md").read_text().strip()
WAS_THERE = re.compile(r"(?i)\b(mug|cup|coffee|croissant|pastry|bread)\b")
WORDS = "Two pictures, the older one first. The one you last wrote down was taken 23 min ago, the one you see now 0 s ago."


def body(older, newer):
    pictures = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}} for picture in (older, newer)]
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False, "messages": [
        {"role": "system", "content": PROMPT}, {"role": "user", "content": [{"type": "text", "text": WORDS + "\n/no_think"}, *pictures]}]}


def turned(folder):
    """The desk without the box, as seen with the head a little to the left, then to the right: 40 of 800 columns."""
    bmp, urls = folder / "turned.bmp", []
    subprocess.run(["sips", "-s", "format", "bmp", str(folder / "before-800.jpg"), "--out", str(bmp)], check=True, stdout=subprocess.DEVNULL)
    width, height, rows = sixty.pictures._read_bmp(bmp)
    for at in (0, 40):
        sixty.pictures._write_bmp(bmp, [bytes(row[at * 3:(at + 760) * 3]) for row in rows])
        to = folder / f"turned-{at}.jpg"
        subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "75", str(bmp), "--out", str(to)], check=True, stdout=subprocess.DEVNULL)
        urls.append(base64.b64encode(to.read_bytes()).decode())
    return urls


def judged(name, answer):
    said = dict(re.findall(r"(?im)^\W*(changed|new|seen)\W*:[ *]*(.*)$", answer))
    said = {label.lower(): words.strip() for label, words in said.items()}
    new = said.get("new", "") if said.get("changed", "").lower().startswith("yes") else ""
    was = bool(WAS_THERE.search(new))
    return new, {"box": bool(sixty.BOX.search(new)) and not was, "gone": bool(sixty.BOX.search(new)) and not was, "same": not new, "turned": not was}[name]


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="second-look-")))
    before, after = (base64.b64encode((folder / f"{name}-800.jpg").read_bytes()).decode() for name in ("before", "after"))
    left, right = turned(folder)
    asks = {"box": body(before, after), "gone": body(after, before), "same": body(before, before), "turned": body(left, right)}
    if argv == ["dry"]:
        print({name: len(str(ask)) for name, ask in asks.items()}, folder)
        return
    late, used, rows = 0, [0, 0], []
    for n, name in enumerate(list(asks) * int(argv[0] if argv else 1)):
        began = time.time()
        try:
            answer, told, said = lessons.ask(asks[name], 20 if n else 60)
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
        rows.append((name, right, len(new.split())))
        print(f"== {name}, {time.time() - began:.1f} s, {'right' if right else 'NOT right'}\n{answer.strip()}\n", flush=True)
    print("| | right | words in `new`, the most |\n|---|---:|---:|")
    for name in asks:
        mine = [row for row in rows if row[0] == name]
        print(f"| {name} | {sum(row[1] for row in mine)} of {len(mine)} | {max((row[2] for row in mine), default=0)} |")
    long = [row[2] for row in rows if row[0] in ("box", "gone")]
    print(f"with the box, 15 words or fewer: {sum(0 < n <= 15 for n in long)} of {len(long)}")
    print(f"tokens in {used[0]}, out {used[1]}")


if __name__ == "__main__":
    main(sys.argv[1:])
