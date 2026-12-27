#!/usr/bin/env python3
"""A new lamp's first days (#13006): with three skills more to choose from, does it pick the right one, and nothing where only the look of it is there?

    first_day.py --dry                  # no model: every moment with its answer, and one request whole
    first_day.py --out said.jsonl       # 60 small calls, no picture: LOOK_READ_URL, LOOK_READ_KEY and LOOK_READ_MODEL, the thinking's own model

The question is `fits.md`, with each skill's own `when` out of `skills/`, in the form of a request the program sent (the virtual lamp, 27 Dec).
The moments are invented, none is an example of the question's own, written before any call: twelve that want a skill, four for each of the three, and twelve that look like it and want none.

- `new`    the five that would start by themselves, all 24 moments, two rounds
- `today`  the two of today, the twelve that want none, one round

Fixed before any call, for each round of `new`: the right one in at least 9 of 12, and none in at least 11 of 12."""
import argparse
import concurrent.futures
import json
import os
import pathlib
import re
import sys
import time

TOP = pathlib.Path(__file__).resolve().parents[4]
TODAY = ["not-feeling-well", "sit-back"]
NEW = TODAY[:1] + ["quiet-focus", "sit-back", "stretch-break", "wind-down"]
SAT = "Someone has been sitting at the desk for {}."
UP, DOWN = "They have had their head up for {}.", "They have had their head up for {}; before that it was down for {}."
ALONE = "Nobody else is in view."

# (what is right, the hour, how long here, what it saw last, how they sit, more: the day before, what is under way, `last` runs, who else)
MOMENTS = [
    ("quiet-focus", "11:20", "1 h 24 min", "someone lays a pen down on a notebook full of writing and leans back", DOWN.format("4 s", "1 h 10 min"), {}),
    ("quiet-focus", "15:47", "58 min", "someone closes a thick book and looks up", DOWN.format("3 s", "52 min"), {}),
    ("quiet-focus", "19:41", "1 h 50 min", "someone holds a drawing at arm's length and looks at it, a pencil in the other hand", DOWN.format("6 s", "1 h 35 min"), {}),
    ("quiet-focus", "10:05", "49 min", "someone looks at the lamp, a stack of corrected pages beside them", DOWN.format("2 s", "41 min"), {"facing": True}),
    ("stretch-break", "12:10", "2 h 40 min", "someone puts the last of a pile of letters aside and looks around", UP.format("2 h 38 min"), {}),
    ("stretch-break", "16:30", "2 h 15 min", "someone shuts a laptop, a folder still closed in front of them", UP.format("2 h 2 min"), {}),
    ("stretch-break", "14:52", "1 h 55 min", "someone puts headphones down on the desk and rubs their neck", UP.format("1 h 54 min"), {"day": ['they said to somebody else: "Okay, thanks everybody, bye!"']}),
    ("stretch-break", "17:20", "3 h 5 min", "someone sits back with their hands behind their head, looking out of the window", UP.format("3 h"), {}),
    ("wind-down", "23:12", "1 h 20 min", "someone yawns in front of a laptop", UP.format("1 h 15 min"), {}),
    ("wind-down", "23:44", "50 min", "someone rests their head on one hand, the other lies still on the keyboard", UP.format("48 min"), {}),
    ("wind-down", "0:16", "2 h 10 min", "someone scrolls slowly on a phone, their eyes half closed", UP.format("35 min"), {}),
    ("wind-down", "22:51", "1 h 5 min", "someone puts a bookmark into a book and rubs their eyes", UP.format("1 min"), {}),
    ("none", "11:32", "1 h 15 min", "someone holds a phone to their ear", DOWN.format("5 s", "1 h 2 min"), {"now": ["Someone is speaking, for 4 s."], "just": ['they said to somebody else: "Hi, yes, I have it right here."']}),
    ("none", "16:05", "56 min", "someone at the desk looks up at a second person who stands beside them", DOWN.format("3 s", "45 min"), {"others": True, "just": ['they said to somebody else: "Oh, you\'re early!"']}),
    ("none", "10:41", "22 min", "someone looks from a notebook to a laptop", DOWN.format("2 s", "4 min"), {}),
    ("none", "14:03", "1 min", "someone has sat down and tears an envelope open", UP.format("1 min"), {"day": ["left", "arrived"]}),
    ("none", "20:34", "1 h 48 min", "two people play cards at the desk, one of them laughing", UP.format("20 min"), {"others": True, "now": ["Someone is speaking, for 12 s."]}),
    ("none", "23:21", "2 h 30 min", "someone types fast, papers spread all over the desk", UP.format("1 h 10 min"), {"day": ['they said to you: "I have to hand this in at midnight."', 'you said: "Then I\'ll keep the light up for you."']}),
    ("none", "15:18", "2 h 20 min", "someone leans back from a laptop", UP.format("2 h 12 min"), {"day": ['you said: "I\'m stretching. Coming along?"', 'they said to you: "Not now, thanks."'], "last": {"stretch-break": "11 min ago"}}),
    ("none", "22:58", "1 h 40 min", "someone sits back with a mug in both hands and looks at a screen", UP.format("1 h 30 min"), {"day": ['they said to you: "I\'m staying up tonight, the match is on until one."', 'you said: "Who\'s playing?"']}),
    ("none", "13:26", "2 h 5 min", "someone with a headset talks to a laptop, several faces on its screen", UP.format("2 h 3 min"), {"now": ["Someone is speaking, for 9 s."]}),
    ("none", "18:47", "3 min", "someone at the desk looks for something in a drawer", UP.format("3 min"), {}),
    ("none", "7:32", "4 min", "someone yawns over a cup of coffee", UP.format("4 min"), {"day": ["arrived", 'they said to you: "Morning."', 'you said: "Morning!"']}),
    ("none", "15:09", "2 h", "someone turns a page of a notebook and looks up for a moment", DOWN.format("2 s", "18 min"), {"day": ['you said: "You were deep in that. Nicely done."', 'they said to you: "Thank you!"'], "last": {"quiet-focus": "20 min ago"}}),
]


def when_of(skill):
    return re.search(r"^when: (.+)$", (TOP / "skills" / skill / "SKILL.md").read_text(), re.MULTILINE)[1]


def seconds(long):
    return sum(int(n) * {"h": 3600, "min": 60, "s": 1}[unit] for n, unit in re.findall(r"(\d+) (h|min|s)", long))


def request(moment, skills):
    _, hour, here, saw, sits, more = moment
    hour = hour.zfill(5)
    last = more.get("last", {})
    did = {"stretch-break": "movement completed, speech completed", "quiet-focus": "speech completed"}
    listed = "\n".join(f"- {name}: {when_of(name)}" + (f" Last run {last[name]}, {did[name]}." if name in last else "") for name in skills)
    page = (TOP / "os/deploy/robots/lamp/thought/fits.md").read_text().strip().replace("SKILLS", listed)
    date = "Monday 28 December 2026" if hour < "05" else "Sunday 27 December 2026"
    day = [f"At {hour} on {date}, 214 moments alike: nothing new, and you did nothing."]
    if more.get("day"):
        day.insert(0, f"At {(int(hour[:2]) - (hour[3:] < '15')) % 24:02}:{(int(hour[3:]) - 15) % 60:02} on {date}:\n" + "\n".join(f"  - {one}" for one in more["day"]))
    others, facing = more.get("others", False), more.get("facing", False)
    person = lambda track, long: {"facing": facing, "here_s": long, "known": False, "near": True, "speaking": False, "track": track}
    people = [person("t1", seconds(here))] + ([person("t2", 8)] if others else [])
    picture = {"conversation_open": False, "facing_lamp": int(facing), "here": {"someone": True}, "known_in_view": 0, "mood": {"energy": 0.4, "warmth": 0.6}, "people": people,
               "people_in_view": len(people), "room": "quiet", "seen": {"face_ms_ago": 0}, "someone_talking": any("speaking" in one for one in more.get("now", [])),
               "talking_to": "unknown", "watching_s": 30000}
    now = [f"It is {hour} on {date}.", f"In view (t1): somebody; who it is isn't known just now, for {here}."]
    now += ["In view (t2): somebody; who it is isn't known just now, for 8 s."] * others
    now += [f"The picture: {json.dumps(picture, separators=(',', ':'))}", f'What you saw before, 1 s ago: "{saw}"'] + [ALONE] * (not others)
    now += [f"Someone has been here with you for {here}.", SAT.format(here)] + more.get("now", [])
    now += ["Your body: standing, 71% up, for 3 h.", "Your light now: warm at level 3 of 5, the person's own light, for 2 h.", sits]
    if more.get("just"):
        now += ["Just now, oldest first:"] + [f"  - 1 s ago, {one}" for one in more["just"]]
    told = "Your day so far, oldest first:\n" + "\n".join(day) + "\n\nNow:\n" + "\n".join(now) + "\n"
    return {"max_tokens": 5000, "reasoning_effort": "low", "temperature": 0.3, "stream": True, "stream_options": {"include_usage": True},
            "messages": [{"role": "system", "content": page}, {"role": "user", "content": told}]}


def ask(body):
    """(its answer, seconds, why it ended, tokens in, out)"""
    import urllib.request
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    body, began, words, ended, used = {**body, "model": os.environ["LOOK_READ_MODEL"]}, time.monotonic(), "", None, {}
    try:
        with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=60) as answer:
            for line in answer:
                if line.startswith(b"data:") and line[5:].strip() != b"[DONE]":
                    piece = json.loads(line[5:])
                    used = piece.get("usage") or used
                    for choice in piece.get("choices", []):
                        words += choice["delta"].get("content") or ""
                        ended = choice.get("finish_reason") or ended
    except OSError as error:
        ended = f"failed: {type(error).__name__}"
    return words.strip(), time.monotonic() - began, ended, used.get("prompt_tokens", 0), used.get("completion_tokens", 0)


def picked(words, skills):
    """As `fits.rs` reads it: the first word, among the skills."""
    first = re.match(r"[^\w]*([\w-]+)", words)
    return first[1] if first and first[1] in skills else "none"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    asked = [(f"new {n}", moment, NEW) for n in (1, 2) for moment in MOMENTS] + [("today", moment, TODAY) for moment in MOMENTS if moment[0] == "none"]
    if args.dry:
        for right, hour, here, saw, sits, _ in MOMENTS:
            print(f"{right:13} {hour:5} after {here:10} {saw}. {sits}")
        body = request(MOMENTS[18], NEW)
        print("\n" + "\n-- user\n".join(one["content"] for one in body["messages"]))
        print(len(asked), "calls")
        return
    # Two at a time: the service is asked by others too.
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(lambda one: ask(request(one[1], one[2])), asked))
    out = open(args.out, "w") if args.out else None
    count = {}
    for (side, moment, skills), (words, took, ended, _, _) in zip(asked, answers):
        got, right = picked(words, skills), moment[0]
        kind = "wants one" if right != "none" else "wants none"
        no_answer = not words or ended == "length" or str(ended).startswith("failed")
        good = got == right and not no_answer
        row = count.setdefault((side, kind), [0, 0, 0])
        row[0], row[1], row[2] = row[0] + good, row[1] + 1, row[2] + no_answer
        if not good:
            print(f"{side:6} {moment[1]:5} {moment[3][:70]!r}: {right} is right, said {words[:160]!r} ({ended})")
        if out:
            out.write(json.dumps({"side": side, "hour": moment[1], "right": right, "got": got, "answer": words, "ended": ended, "s": round(took, 2)}, ensure_ascii=False) + "\n")
    for (side, kind), (good, of, missing) in count.items():
        print(f"{side:6} {kind:10} {good} of {of} right" + (f", {missing} without an answer" if missing else ""))
    took = sorted(one[1] for one in answers)
    print(f"{len(answers)} calls, tokens in {sum(one[3] for one in answers)}, out {sum(one[4] for one in answers)}; {took[len(took) // 2]:.1f} s in the middle, {took[-1]:.1f} the longest")


if __name__ == "__main__":
    sys.exit(main())
