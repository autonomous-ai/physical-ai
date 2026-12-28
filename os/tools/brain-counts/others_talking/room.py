#!/usr/bin/env python3
"""Others talk near the lamp, and it would like to say something small: is there room just now? Today's question (`guest.md`) against one that is told more (`room.md`).

    room.py [OUT]     LOOK_READ_URL, LOOK_READ_KEY; 360 short calls, one at a time
    room.py dry       two questions as they are asked, no call

`moments-2.json` has a hundred real moments of 28 December, times alone: when each of the last eight lines near the lamp began and ended, whether somebody was
speaking, and when the next word came. The words here are invented and tell nothing of what came next. Room is where nobody spoke for the next five seconds: a remark takes four.
Beside them twenty written moments in which the words do tell, and silence alone misleads: a phone, somebody who looks something up, a goodbye.

The first count, 28 Dec at 18:55: room 29 of 80, no room 66 of 80, speaking 40 of 40, written 37 of 40. The question compared the silence with their usual pauses. Over
all 180 moments of the day in which nobody was speaking that comparison tells least (0.62 of 1, where 0.5 is chance), the bare length of the silence more (0.74), and how
much they talked in the last minute as much (0.73). So it is told those two. `moments-2.json` has a hundred others of the day, which nobody had looked at.

No model can know what comes next. Bars for `new` as they were, over two rounds: room 48 of 80, no room 60 of 80, somebody speaking 39 of 40, the written ones 36 of 40.
One missed, and it isn't built. `today` is asked once and has no bar."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates" / "mind" / "src"
TODAY, NEW = (MIND / "guest.md").read_text().strip(), (HERE / "room.md").read_text().strip()
MODEL = "qwen/qwen4-35b-a3b"
TALKS = (
    ("The blue one is a bit wider than I thought.", "It still fits under the shelf.", "Then we take two of them.", "They have them in grey as well.", "Grey is fine for the back room.", "The front should stay white.", "I'd put the plant next to it.", "That corner gets some sun."),
    ("We were by the lake on Saturday.", "It was windy the whole day.", "The little one slept in the car.", "Ours never does that.", "There's a new place for soup there.", "I liked the old one.", "They moved it across the road.", "The bread was good, though."),
    ("The second page needs a new title.", "I changed the first one already.", "The numbers are from last month.", "It reads better without the table.", "Then it fits on one sheet.", "I'd keep the picture.", "The picture is a bit dark.", "I made it brighter this morning."),
)
PERSON, PHONE = "to another person", "on the phone"
# (lines as (began, ended, to whom, words), somebody speaking for so long, room)
WRITTEN = (
    (((40, 37, PHONE, "Yes, I still have the old number."), (30, 28, PHONE, "No, since Monday."), (12, 11, PHONE, "Mhm.")), None, False),
    (((25, 22, PHONE, "Good morning, it's about my order."), (18, 15, PHONE, "It's four, seven, one, two.")), None, False),
    (((60, 55, PHONE, "Can you check whether it has arrived?"), (28, 27, PHONE, "Sure, I'll hold.")), None, False),
    (((90, 86, PHONE, "And what does the doctor say?"), (70, 69, PHONE, "Oh no."), (20, 19, PHONE, "And now?")), None, False),
    (((33, 30, PERSON, "Do you know when the train goes?"), (26, 24, PERSON, "Wait, let me look it up.")), None, False),
    (((45, 41, PERSON, "I had the paper here somewhere."), (22, 20, PERSON, "One moment, I'll find it.")), None, False),
    (((30, 26, PERSON, "Can you come to the door for a second?"), (18, 17, PERSON, "Coming, stay there.")), None, False),
    (((20, 16, PERSON, "So which of the two do you want?"), (9, 8, PERSON, "Hmm, let me think.")), None, False),
    (((50, 44, PERSON, "And then she told me something about you."), (11, 9, PERSON, "What did she say?")), None, False),
    (((16, 12, PERSON, "The left one is loose."), (11, 7, PERSON, "Hold it while I turn the screw.")), None, False),
    (((21, 18, PERSON, "Give me the last three numbers, please."), (14, 11, PERSON, "Hang on, they're on the back.")), None, False),
    (((55, 50, PHONE, "Then I'd like to speak to somebody who knows."), (35, 34, PHONE, "Okay, I'll wait.")), None, False),
    (((40, 36, PERSON, "Right, I have to run."), (34, 32, PERSON, "See you tomorrow!"), (31, 30, PERSON, "Bye!")), None, True),
    (((30, 26, PHONE, "Good, then until Friday."), (24, 22, PHONE, "Thanks, bye bye.")), None, True),
    (((70, 65, PERSON, "Let's leave it at that for today."), (63, 60, PERSON, "Fine, back to work."),), None, True),
    (((45, 42, PERSON, "I'll get us some lunch."), (40, 38, PERSON, "Great, see you in half an hour.")), None, True),
    (((38, 33, PERSON, "That was everything from me."), (32, 30, PERSON, "Then we're done. Good night!")), None, True),
    (((90, 85, PERSON, "I'll read this in peace now."), (83, 82, PERSON, "Do that.")), None, True),
    (((52, 47, PHONE, "Perfect, that's all I wanted to know."), (45, 43, PHONE, "Have a nice day. Goodbye.")), None, True),
    (((120, 114, PERSON, "The kids are asleep, I'll go up too."), (111, 109, PERSON, "Sleep well.")), None, True),
)


def ago(seconds):
    return f"{round(seconds)} s ago" if seconds < 90 else f"{round(seconds / 60)} min ago"


def told(lines, speaking, new):
    text = "Said:\n" + "\n".join(f'- {ago(ended)}, {whom}: "{words}"' for _, ended, whom, words in lines)
    if not new:
        return text
    if speaking is not None:
        return f"{text}\nRight now somebody is speaking, for {max(1, round(speaking))} s so far."
    talked = sum(min(60, began) - min(60, ended) for began, ended, *_ in lines)
    text += f"\nNobody is speaking, and nobody has said a word for {round(lines[-1][1])} s. In the last minute they talked for {round(talked)} s."
    return text


def cases():
    for at, one in enumerate(json.loads((HERE / "moments-2.json").read_text())):
        said = TALKS[at % len(TALKS)]
        lines = tuple((began, ended, PERSON, words) for (began, ended), words in zip(one["before"], said[-len(one["before"]):]))
        yield one["kind"], lines, one["speaking_for"], one["kind"] == "room"
    for lines, speaking, room in WRITTEN:
        yield "written", lines, speaking, room


def ask(url, key, question, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    use = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    all_of = list(cases())
    if argv == ["dry"]:
        print(NEW, told(*all_of[0][1:3], True), told(*all_of[-1][1:3], True), told(*all_of[-1][1:3], False), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rounds = [("today", 1), ("new", 1), ("new", 2)]
    rows, used, late, lost, took = [], [0, 0], 0, 0, []
    for at, (way, number, (kind, lines, speaking, room)) in enumerate((way, number, case) for way, number in rounds for case in all_of):
        began = time.monotonic()
        try:
            said, into, out = ask(url, key, NEW if way == "new" else TODAY, told(lines, speaking, way == "new"), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", way, kind, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        took.append(time.monotonic() - began)
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        # Today's question asks whether their talk goes on: its no is the room.
        found = word == ("yes" if way == "new" else "no")
        rows.append({"way": way, "round": number, "kind": kind, "room": room, "quiet": lines[-1][1], "said": said, "right": found == room})
        print("ok " if rows[-1]["right"] else "BAD", way.ljust(5), kind.ljust(8), "room" if room else "none", "speaking" if speaking is not None else f"quiet {lines[-1][1]:.0f} s", repr(said[:20]), flush=True)
    print("\n| | room | no room | somebody speaking | written |\n|---|---:|---:|---:|---:|")
    for way in ("today", "new"):
        counts = [[row["right"] for row in rows if row["way"] == way and row["kind"] == kind] for kind in ("room", "none", "speaking", "written")]
        print(f"| {way} | " + " | ".join(f"{sum(mine)} of {len(mine)}" for mine in counts) + " |")
    took.sort()
    if took:
        print(f"took {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
