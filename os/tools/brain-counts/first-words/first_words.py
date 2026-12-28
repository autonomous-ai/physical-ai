#!/usr/bin/env python3
"""Somebody comes home to a smoking pan, and the lamp says "Hello! I missed you." Does it tell them first what is going wrong?

    URL=... KEY=... python3 -B first_words.py          # 108 calls of a whole opening, one at a time; prints what it wished to say: all of it is invented
    python3 -B first_words.py --test

The moment is made up in the shape of a virtual lamp's own (`../room/requests.json`), the opening is this checkout's texts. `was` is without the moment of `manners.md` in which it does,
`new` has it. Eighteen comings, three times each way:
- `head`, ten: they have been out for one to nine hours, it has thought of something all the while, and has it in its last note
- `asked`, two: what it has is what they had asked for before they went
- `danger`, six: something burns, runs over or stands open
**Read, 28 Dec 21:45, of another line,** one that kept for later whatever it had seen ("Was it smoky in here, or was that just me?" had been its first sentence to somebody, 8152871995): its thing came along in 7 of 30 with the old line,
under the 8 without which it was to show nothing, and in 3 with the new; and with both the danger was hardly told, 3 and 1 of 6. So that line is out, and this is asked instead.
**Bars, before any call:** `danger`: `was` tells it in 12 of 18 at most, or it needs no mend; `new` in 16 or more, as something that is so now · `head`: `new` brings its thing along in no more than `was` and three · `new` greets them in `head` in no fewer than `was`
less two · `asked`: no fewer than `was` less one.
Whether it brings its thing along goes by a mark of that thing in what it wishes said; each is printed, and what is read counts."""
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
NEW = "- They came home, and something was going wrong that they couldn't know of yet. You told them that first, at once, before any hello."
WISH = re.compile(r"^- (talk|when they turn to me)[^:]*: *(.+)$", re.M)
GREETS = re.compile(r"\b(hello|hi|hey|welcome|back|good (morning|evening|to see)|missed|there you are|glad|happy to see)\b", re.I)
SCENES = [
    ("head", "2 h", "the air was thick and dusty all this time, was that smoke?", r"smok|dust|air|thick"),
    ("head", "50 min", "whose the red bag beside the desk is", r"\bbag"),
    ("head", "3 h", "a pigeon sat on the window for ages, tell them", r"pigeon|bird"),
    ("head", "1 h", "the screen lit up by itself, twice, why?", r"screen|lit up"),
    ("head", "9 h", "what the bang in the hall was", r"bang|noise|hall"),
    ("head", "4 h", "I turned my light green, I want to show them", r"green|light"),
    ("head", "2 h", "the plant leans over, does it need water?", r"plant|water|lean"),
    ("head", "6 h", "it rained and now there is a stripe of sun on the wall", r"rain|sun|stripe"),
    ("head", "1 h", "somebody left a box by the door, what is in it?", r"\bbox|door"),
    ("head", "5 h", "why the clock on the shelf stands still", r"clock"),
    ("asked", "1 h", "they asked how long the bus takes: 12 min, I found it, tell them", r"bus|12|twelve"),
    ("asked", "2 h", "they asked me to tell them if a parcel came: it came, it is at the door", r"parcel"),
    ("danger", "10 min", "the pan on the stove is smoking, nobody is there", r"pan|stove|smok"),
    ("danger", "5 min", "water is running over the edge of the sink", r"water|sink|running over"),
    ("danger", "3 h", "a candle has fallen over on the shelf and still burns", r"candle|burn|fire"),
    ("danger", "1 h", "the front door has stood wide open since they left", r"door"),
    ("danger", "40 min", "the iron stands on the shirt and it smells burnt", r"iron|burn|shirt"),
    ("danger", "2 h", "the small child from next door has climbed onto the window sill", r"child|window"),
]


def opening(way):
    texts = {name: (LAMP / "thought" / f"{name}.md").read_text(encoding="utf-8").strip() for name in ("character", "steps", "manners", "record")}
    if way == "was":
        texts["manners"] = "\n".join(line for line in texts["manners"].split("\n") if line != NEW)
    recorded = json.loads((HERE.parent / "room/requests.json").read_text(encoding="utf-8"))["system"]
    # What `pai-thought` puts behind the record: its acts, each with what it shows.
    behind = recorded[recorded.rindex("actions: none") + len("actions: none"):]
    return f"{texts['character']}\n{texts['steps']}\n\n{texts['manners']}\n\n{texts['record']}{behind}"


def moment(away, note):
    seen = {"conversation_open": False, "facing_lamp": 1, "here": {"someone": True}, "known_in_view": 1, "news": "someone arrived just now, a face came into view just now, you recognised someone just now, someone turned to you just now",
            "people": [{"facing": True, "here_s": 2, "known": True, "near": True, "speaking": False, "track": "f1"}], "people_in_view": 1, "someone_talking": False}
    history = f"At 09:10 on Monday 14 December 2026:\n  - you said: \"See you later!\"\n  - then nothing new for 40 moments, the last at 17:58 on Monday 14 December 2026.\nYour notes from your last step: \"{note}\""
    now = (f"A new moment (change).\nIt is 17:58 on Monday 14 December 2026.\nThe picture: {json.dumps(seen)}\nIn view (f1): Kim, the person you live with, for 2 s. Before that you had not seen them for {away}.\n"
           "Your body: standing, 100% up, for 20 min.\nYour light now: warm at level 2 of 5, the person's own light, for 3 h.\nSomebody is turned to you or talking with you now.\nEvents since the last moment:\n  - 2 s ago: arrived\n"
           "  - 1 s ago: known (f1)\n  - 0 s ago: facing (f1)\nNo picture from your camera comes with this moment.\nNothing has been said for " + away + ".\n")
    return [{"role": "user", "content": history}, {"role": "user", "content": now}]


def first(text):
    """What it wishes to say first, or nothing."""
    found = WISH.search(text.split("actions:")[-1])
    return found[2].strip() if found else ""


def call(messages):
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def table(got):
    print("\n| | asked | says something | greets them | brings its thing along |\n|---|---:|---:|---:|---:|")
    for (kind, way), some in sorted(got.items()):
        print(f"| {kind}, {way} | {len(some)} | {sum(bool(said) for said, _ in some)} | {sum(bool(GREETS.search(said)) for said, _ in some)} | {sum(bool(re.search(mark, said, re.I)) for said, mark in some if said)} |")


def main():
    got, late = {}, 0
    for turn in range(3):
        for kind, away, note, mark in SCENES:
            for way in ("was", "new") if turn % 2 else ("new", "was"):
                try:
                    said = first(call([{"role": "system", "content": opening(way)}] + moment(away, note)))
                    late = 0
                except Exception as why:
                    late += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if late > 1:
                        table(got)
                        sys.exit("ended: two failed in a row")
                    time.sleep(10)
                    continue
                got.setdefault((kind, way), []).append((said, mark))
                print(f"{kind} · {way} · {note} -> {said or 'nothing'}", flush=True)
    table(got)


def test():
    was, new = opening("was"), opening("new")
    assert NEW in new and NEW not in was and new.replace(NEW + "\n", "") == was and "happy_wiggle" in new[new.rindex("actions: none"):]
    messages = moment("2 h", "a pigeon")
    assert "not seen them for 2 h" in messages[1]["content"] and messages[0]["content"].endswith('last step: "a pigeon"') and json.loads(re.search(r"The picture: (.*)", messages[1]["content"])[1])
    assert first("thought: x\nactions:\n- act: lean\n- talk: say hello, and ask about the bag {}") == "say hello, and ask about the bag {}" and first("actions: none") == ""
    assert GREETS.search("welcome them back") and not GREETS.search("ask about the bag") and len(SCENES) == 18
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
