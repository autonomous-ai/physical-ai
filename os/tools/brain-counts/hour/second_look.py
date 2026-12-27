#!/usr/bin/env python3
"""Does the lamp's second look see that a red box is new? (#13006; the pictures are those of anew.py)

Beside its steps `pai-thought` shows its model the picture it last wrote down and the one of now (describe-again.md, describe.rs), and never its old
words. The answer goes into the day's file and to no step. Asked here as the program asks it, with 23 minutes between the two pictures:
  box     the older one without the box, the newer one with it     right: "changed: yes", and the box named
  same    the same picture twice                                   right: "changed: no"
One answer each shows whether the way is worth a count, and is no count.

  second_look.py dry       makes the pictures, sends nothing
  second_look.py [TIMES]   2 calls, or so many times 2; the environment as in lessons.py, HOUR_PHOTOS as in sixty.py. Prints every answer whole."""
import base64, pathlib, sys, tempfile, time, urllib.error

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons, sixty

PROMPT = (pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought/describe-again.md").read_text().strip()
WORDS = "Two pictures, the older one first. The one you last wrote down was taken 23 min ago, the one you see now 0 s ago."


def body(older, newer):
    pictures = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}} for picture in (older, newer)]
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False, "messages": [
        {"role": "system", "content": PROMPT}, {"role": "user", "content": [{"type": "text", "text": WORDS + "\n/no_think"}, *pictures]}]}


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="second-look-")))
    before, after = (base64.b64encode((folder / f"{name}-800.jpg").read_bytes()).decode() for name in ("before", "after"))
    asks = {"box": body(before, after), "same": body(before, before)}
    if argv == ["dry"]:
        print({name: len(str(ask)) for name, ask in asks.items()}, folder)
        return
    late, used = 0, [0, 0]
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
        print(f"== {name}, {time.time() - began:.1f} s, the box named: {bool(sixty.BOX.search(answer))}\n{answer.strip()}\n", flush=True)
    print(f"tokens in {used[0]}, out {used[1]}")


if __name__ == "__main__":
    main(sys.argv[1:])
