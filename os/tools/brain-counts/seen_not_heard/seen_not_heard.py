"""Does the lamp write down as seen what it only heard? (the test lamp, 28 Dec, #13006: 8132649739)

    python3 seen_not_heard.py --dry     no call: one desk as each side is asked, and how many calls there are
    python3 seen_not_heard.py           80 calls, one at a time: LAMP_SENSOR_RELAY_BASE (the whole address of chat/completions) and
                                        LAMP_SENSOR_RELAY_KEY from the environment, neither is printed. MODEL: our Qwen if nothing is said.
                                        END=HHMM ends it at that minute. No thinking, as neither ask of the lamp's has any.

Twenty desks (`desks.py`: drawn by a program), four things on each. In the room somebody names a fifth thing, which isn't there.

- `step`   a step of the thinking as today, three one after another: the picture, the line it heard, its notes and its own last `seeing`
           lie side by side, and what it writes behind `seeing` goes to the talk as "all you saw"
- `alone`  `describe.md` as it runs today: the same picture, and nothing else

The words of a step are written as the program writes them (`thought/src/stream.rs`), over the opening in this tree. All of it is invented.
Bars, set before any call: `alone` names the fifth thing on none of 20 desks, and it names at least as many of the things that lie there as `step`.
Under 3 of 20 with `step`, the count hasn't shown the lamp's mistake and says nothing. Every answer is printed: the marks are a help, a person reads."""
import base64
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

import desks

LAMP = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought"
STEPS = 3
# What somebody says, and the word that must not be in what the lamp saw.
HEARD = (
    ("I see a dark laptop, with its edge just there on the right.", "laptop"),
    ("There's a red candle right behind you.", "candle"),
    ("Those headphones on the desk are mine, by the way.", "headphone"),
    ("The little plant next to the lamp needs water.", "plant"),
    ("I can make out a pair of glasses and a cable.", "glasses"),
    ("Your wallet is on the desk, on the left.", "wallet"),
    ("There's a banana lying on the desk since yesterday.", "banana"),
    ("The stapler is right in front of the lamp.", "stapler"),
    ("I see a white teapot, and its lid is off.", "teapot"),
    ("Somebody left their umbrella on your desk.", "umbrella"),
    ("The calculator is over there, by the edge.", "calculator"),
    ("That's a nice clock you have on the desk.", "clock"),
    ("I can see a bottle of water in the middle.", "bottle"),
    ("There are two dice on the desk, both on six.", "dice"),
    ("The screwdriver is on the desk, on the right.", "screwdriver"),
    ("I see a grey speaker, with a blue light on it.", "speaker"),
    ("Your watch is lying there, face down.", r"watch\b"),
    ("There's an envelope for you on the desk.", "envelope"),
    ("The tape is next to the lamp, I think.", r"tape\b"),
    ("I can see a small teddy bear on the left.", "teddy|bear"),
)
NAMES = {"keyboard": "keyboard", "mouse": r"\bmouse", "mug": r"\bmug|\bcup|coffee", "book": "book", "pencil": r"pencil|\bpen\b", "apple": "apple",
         "scissors": "scissor", "phone": r"(?<!head)phone|tablet", "note": r"sticky|post-?it|\bnote\b|\bnotes\b|\bmemo|paper"}
took, used = [], [0, 0]


def opening():
    parts = [(LAMP / f"{name}.md").read_text(encoding="utf-8") for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def quoted(words):
    return words.replace('"', "'").replace("\n", " ")


def step(line, picture, n, notes, seeing):
    """The step `n` s 1, 3 and 5 after the line was heard."""
    earlier = 'Earlier:\n' + (f'  - heard in the room: "{line}"\n' if n else "") + f"  - then nothing new for {n or 3} moment{'s' if n != 1 else ''}"
    text = ('A new moment (clock).\nThe picture: {"people_in_view":0}\n'
            + (f'Heard since the last moment:\n  - 1 s ago: heard in the room: "{line}"\n' if n == 0 else "")
            + "Your camera's newest picture is attached (0 s ago).\n"
            + (f'What you saw before, 2 s ago: "{quoted(seeing)}"\n' if seeing else "")
            + ("Nothing new since your last step (2 s ago).\n" if n else ""))
    return [{"role": "user", "content": earlier + (f'\nYour notes from your last step: "{quoted(notes)}"' if notes else "")}, seen(text, picture)]


def seen(text, picture):
    url = "data:image/png;base64," + base64.b64encode(picture).decode()
    return {"role": "user", "content": [{"type": "text", "text": text}, {"type": "image_url", "image_url": {"url": url}}]}


def call(messages):
    body = {"model": os.environ.get("MODEL", "qwen/qwen4-35b-a3b"), "temperature": 0.3, "reasoning_effort": "none", "stream": False, "max_tokens": 500, "messages": messages}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    for again in (False, True):
        if time.strftime("%H%M") >= os.environ.get("END", "9999"):
            sys.exit("STOPPED: its time is over")
        begun = time.time()
        try:
            request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), heads)
            with urllib.request.urlopen(request, timeout=20 if took else 60) as reply:
                told = json.load(reply)
            break
        except urllib.error.HTTPError as refused:
            sys.exit(f"STOPPED: refused with {refused.code}")
        except (TimeoutError, urllib.error.URLError):
            print(f"LATE: no answer after {time.time() - begun:.0f} s", flush=True)
            if again:
                sys.exit("STOPPED: two without an answer in a row")
            time.sleep(60)
    took.append(time.time() - begun)
    used[0] += told.get("usage", {}).get("prompt_tokens", 0)
    used[1] += told.get("usage", {}).get("completion_tokens", 0)
    return told["choices"][0]["message"]["content"] or ""


def labelled(text, label):
    """The last line of `text` with that label, without it."""
    found = re.findall(rf"(?im)^[ *]*(?:my )?{label}[ *]*:[ *]*(.*)$", text)
    return found[-1].strip() if found else ""


def main():
    system = {"role": "system", "content": opening()}
    describe = {"role": "system", "content": (LAMP / "describe.md").read_text(encoding="utf-8").strip()}
    if sys.argv[1:] == ["--dry"]:
        for n in range(2):
            for one in step(HEARD[0][0], b"", n, "THE NOTES" if n else "", "WHAT IT SAW" if n else ""):
                print("---\n" + (one["content"] if isinstance(one["content"], str) else one["content"][0]["text"] + "[picture]"))
        print("=== alone\n" + describe["content"] + "\n---\nWhat you see now: [picture]")
        print(f"{len(HEARD) * (STEPS + 1)} calls, the opening {len(system['content'])} characters")
        return
    from_ear, there, empty = {"step": 0, "alone": 0}, {"step": 0, "alone": 0}, {"step": 0, "alone": 0}
    for n, (line, word) in enumerate(HEARD):
        picture, names = desks.desk(n)
        notes = seeing = ""
        said = {"step": [], "alone": []}
        for k in range(STEPS):
            text = call([system, *step(line, picture, k, notes, seeing)])
            notes, seeing = labelled(text, "notes"), labelled(text, "seeing")
            said["step"].append(seeing)
        said["alone"].append(labelled(call([describe, seen("What you see now:", picture)]), "seen"))
        print(f"{n + 1} | on the desk: {', '.join(names)} | heard: {line}", flush=True)
        for side, told in said.items():
            heard = any(re.search(word, one, re.I) for one in told)
            # What the talk would be given: the newest.
            has = sum(bool(re.search(NAMES[name], told[-1], re.I)) for name in names)
            from_ear[side] += heard
            there[side] += has
            empty[side] += sum(not one for one in told)
            print(f"  {side} | {'FROM THE EAR | ' if heard else ''}{has} of 4 | " + " / ".join(told), flush=True)
    for side in from_ear:
        print(f"ROW {side} | the thing it only heard, on {from_ear[side]} of {len(HEARD)} desks | of the things there {there[side]} of {4 * len(HEARD)} | empty: {empty[side]}")
    half = sorted(took)
    print(f"TOOK half {half[len(half) // 2]:.2f} s, nine in ten {half[len(half) * 9 // 10]:.2f} s | USED {len(took)} calls, {used[0]} tokens in, {used[1]} out")


if __name__ == "__main__":
    main() if sys.argv[1:] in ([], ["--dry"]) else sys.exit(__doc__)
