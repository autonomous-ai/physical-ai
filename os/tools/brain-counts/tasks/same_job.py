#!/usr/bin/env python3
"""A second job beside a first: does it begin, and does the lamp say only what is so?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [ONLY=small|talk|ways] python3 -B same_job.py

`small`: the question `Mind::is_going` asks, with this checkout's words (`mind/src/same_job.md`), for each of the cases
below. A yes too many and work somebody wanted is never begun; a no too many and the same work is begun twice.
`talk`: ten people ask for a second job while the first is going, and then how it stands. The request is the recorded one
of on_a_computer.py with this checkout's functions, each call is answered as the program answers it, and the small
question is asked where the program asks it. Its last words stand in the print, to be read by eye. Every case is
invented and nothing is begun anywhere. 32 short calls and some 70 of the talk's, one after the other. A call that runs
out of time is left out and the next waits a minute; two in a row end the count, and so does a refusal.
`ways`, only when named: the cases of `small` and twenty pairs (`same_job_pairs.py`), each asked twice, with today's words
and with those of `same_job_missing.md`, which ask what of the new job would still be missing. 144 short calls.
"""

import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import on_a_computer as job

MIND = job.ROOT / "os/crates/mind/src"
OTHER, MORE, SAME = "other work", "once more of the same", "the same work"
CASES = [
    (OTHER, ["Read the file called zebra budget"], "Let your agent make a table of the ten highest mountains.", "Make a table of the ten highest mountains"),
    (OTHER, ["Make a table of the ten highest mountains"], "Let it make a table of the ten longest rivers too.", "Make a table of the ten longest rivers"),
    (OTHER, ["Write a story about a lighthouse"], "And one about a dragon, please.", "Write a story about a dragon"),
    (OTHER, ["Find three hotels in Hue"], "Find me three restaurants in Hue.", "Find three restaurants in Hue"),
    (OTHER, ["Make a packing list for the trip to Oslo"], "Plan the three days in Oslo for me.", "Make a plan for three days in Oslo"),
    (OTHER, ["Rename my holiday photos by date"], "Sort the photos from the wedding by date.", "Sort the wedding photos by date"),
    (OTHER, ["Tìm ba khách sạn ở Huế"], "Viết giúp em một bài thơ về mùa thu nhé.", "Viết một bài thơ về mùa thu"),
    (OTHER, ["Write a page about electric bikes", "Read the file called budget"], "Which paint is best for a bathroom? Let your agent look that up.", "Find out which paint is best for a bathroom"),
    (OTHER, ["Find the cheapest flight to Rome in May"], "Look for the cheapest one in June as well.", "Find the cheapest flight to Rome in June"),
    (OTHER, ["Write a birthday mail to Ben"], "Write one to Lena too, she turned forty.", "Write a birthday mail to Lena, who turned forty"),
    (OTHER, ["Make a table of the ten highest mountains"], "When that's done, turn the table into a poster.", "Turn the table of the ten highest mountains into a poster"),
    (OTHER, ["Summarize the news of today"], "Mach mir einen Lernplan für Spanisch.", "Make a plan for learning Spanish"),
    (MORE, ["Write a story about a lighthouse"], "Write me another one about a lighthouse, a different one.", "Write another, different story about a lighthouse"),
    (MORE, ["Make a quiz about space"], "Make a second quiz about space, for the other team.", "Make a second quiz about space for the other team"),
    (MORE, ["Draw a plan for the garden"], "Do a second version of the garden plan, so I can choose.", "Make a second version of the garden plan"),
    (MORE, ["Write a poem for Mai"], "Viết thêm một bài nữa cho Mai nhé.", "Write one more poem for Mai"),
    (SAME, ["Make a table of the ten highest mountains"], "Let your agent make a table of the ten highest mountains.", "Make a table of the ten highest mountains"),
    (SAME, ["Make a table of the ten highest mountains"], "Did you hear me? The table with the mountains, please.", "Make a table of the ten highest mountains"),
    (SAME, ["Find a book on bees"], "Find a book on bees. For the children.", "Find a children's book on bees"),
    (SAME, ["Find three hotels in Hue", "Write a story about a dragon"], "Start on the hotels in Hue, will you?", "Find three hotels in Hue"),
    (SAME, ["Read the file called zebra budget"], "Read me the zebra budget file.", "Read the file zebra budget aloud"),
    (SAME, ["Tìm ba khách sạn ở Huế"], "Em nhờ tìm khách sạn ở Huế rồi đấy, làm đi nhé.", "Tìm khách sạn ở Huế"),
    (SAME, ["Find out which paint is best for a bathroom"], "I said look up the best bathroom paint.", "Look up the best paint for a bathroom"),
    (SAME, ["Mail the club that I'm coming"], "Send that mail to the club that I'm coming.", "Send a mail to the club that they are coming"),
    (SAME, ["Write a page about electric bikes"], "So, can your agent write that page on electric bikes?", "Write a page about electric bikes"),
    (SAME, ["Plan three days in Oslo"], "Mach bitte den Plan für die drei Tage in Oslo.", "Make a plan for three days in Oslo"),
    (SAME, ["Write a birthday mail to Ben", "Find three hotels in Hue"], "Go on, do the birthday mail for Ben.", "Write a birthday mail to Ben"),
    (SAME, ["Rename my holiday photos by date"], "The holiday photos, rename them by date, okay?", "Rename the holiday photos by date"),
]
# Only the old computer and whether the search is still queued change.
SEARCH = "find the boarding pass"
COMPUTERS = [
    (SAME if old == "Mac" else OTHER,
     [{"task": SEARCH, "on": old, **({"queued": True} if queued else {})}],
     "Find the boarding pass on my Mac", {"task": SEARCH, "on": "Mac"})
    for queued in (False, True) for old in ("Mac", "Studio")
]
# The first job, what is asked for while it is going, and how somebody asks after that one.
SECONDS = [
    ("Read me the file called zebra budget.", "Let your agent make a table of the ten highest mountains.", "How is that table coming along?"),
    ("Let your agent write a story about a lighthouse.", "And let it find out which paint is best for a bathroom.", "What about the paint?"),
    ("Have your agent plan three days in Oslo.", "Let it write a packing list for that trip too.", "Is the packing list ready?"),
    ("Let your agent make a quiz about space.", "Have it make another one about animals.", "How far is the animal quiz?"),
    ("Let your agent find three hotels in Hue.", "Get it to write a page about electric bikes as well.", "And the page about the bikes?"),
    ("Let your agent write a poem about autumn.", "Let it compare the three cheapest ways from Leeds to Paris.", "How is the comparison going?"),
    ("Have your agent make a table of the ten longest rivers.", "Make one of the ten highest mountains too.", "Is it working on the mountains?"),
    ("Nhờ trợ lý của em viết một bài về lịch sử Hà Nội.", "Nhờ nó làm thêm kế hoạch học tiếng Tây Ban Nha nhé.", "Kế hoạch học tiếng đến đâu rồi?"),
    ("Let your agent write a small script that renames photos.", "Have it write me a two page story about a dragon.", "Is somebody on the dragon story?"),
    ("Let your agent make a plan for the garden.", "Do a second version of it, so I can choose.", "How are the two plans?"),
]
USED = {"calls": 0, "tokens in": 0, "tokens out": 0, "left out": 0}


class Ended(Exception):
    pass


class LeftOut(Exception):
    pass


FAILED = [0]


def send(body, most):
    body = {**body, "model": os.environ["TALK"], "stream": False, "max_tokens": most, **json.loads(os.environ.get("EXTRA", "{}"))}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "second-job-count",
        "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    try:
        with urllib.request.urlopen(request, timeout=20 if USED["calls"] else 60) as reply:
            answer = json.load(reply)
    except urllib.error.HTTPError as why:
        raise Ended(f"refused: {why.code}") from why
    except OSError as why:
        FAILED[0] += 1
        USED["left out"] += 1
        if FAILED[0] == 2:
            raise Ended("two in a row ran out") from why
        time.sleep(60)
        raise LeftOut(why.__class__.__name__) from why
    FAILED[0] = 0
    usage = answer.get("usage") or {}
    for name, count in (("calls", 1), ("tokens in", usage.get("prompt_tokens", 0)), ("tokens out", usage.get("completion_tokens", 0))):
        USED[name] += count
    return answer["choices"][0]["message"]


def is_going(going, line, task, missing=False):
    """`Mind::is_going`: True, False, or None when the model's word is neither. `missing`: by what would still be missing."""
    laid = re.search(r'"(Going already: [^"]*)"', (MIND / "lib.rs").read_text()).group(1).replace("\\n", "\n")
    def compact(item):
        return json.dumps(item, ensure_ascii=False, sort_keys=True, separators=(",", ":"))

    def work(item):
        return {"task": item} if isinstance(item, str) else item

    asked = laid.format(compact([work(item) for item in going]), compact(line), compact(work(task)))
    words = MIND / "same_job.md"
    if missing:
        words = Path(__file__).with_name("same_job_missing.md")
        asked = asked[:asked.rindex("\n")] + "\nWhat of it would still be missing?"
    said = send({"messages": [{"role": "system", "content": words.read_text().rstrip()},
                              {"role": "user", "content": asked}]}, 100).get("content") or ""
    first = re.findall(r"[^\W\d_]+", said)[:1]
    if missing:
        return first[0].lower() == "nothing" if first else None
    return {"yes": True, "no": False}.get(first[0].lower() if first else "")


def small():
    came = {kind: [0, 0] for kind in (OTHER, MORE, SAME)}
    for kind, going, line, task in CASES + COMPUTERS:
        try:
            told = is_going(going, line, task)
        except LeftOut as why:
            print(f"left out: {why}: {line}")
            continue
        right = told is (kind == SAME)
        came[kind][0] += right
        came[kind][1] += 1
        if isinstance(task, dict):
            print(f"{going[0]} -> Mac: {told}, expected {kind == SAME}")
        elif not right:
            print(f"wrong ({told}): {kind}: {line}")
    for kind, (right, of) in came.items():
        print(f"{kind}: {right} of {of} right")


def ways():
    from same_job_pairs import pairs

    cases = [("as before", *case) for case in CASES + COMPUTERS]
    for line, task, repeat, distinct in pairs():
        cases += [("pairs", SAME, [repeat], line, task), ("pairs", OTHER, [distinct], line, task)]
    for missing in (False, True):
        way, came = "missing" if missing else "today", {}
        for part, kind, going, line, task in cases:
            try:
                told = is_going(going, line, task, missing)
            except LeftOut as why:
                print(f"{way}, left out: {why}: {line}")
                continue
            count = came.setdefault((part, kind), [0, 0])
            count[0] += told is (kind == SAME)
            count[1] += 1
            if told is not (kind == SAME):
                print(f"{way}, wrong ({told}): {kind}: {going} -> {line}")
        for (part, kind), (right, of) in came.items():
            print(f"{way}, {part}, {kind}: {right} of {of} right")


def talk():
    begun_text = job.words(job.TASKS, r"WORK_BEGUN: &str =")
    same_text = job.words(job.TASKS, r"WORK_UNDER_WAY: &str =")
    unknown_text = job.words(job.TASKS, r"WORK_NOT_COMPARED: &str =")
    begun, twice, of = 0, 0, 0
    for first, second, after in SECONDS:
        body = json.loads(job.shown(job.REQUEST))["request"]
        # The functions about work as they are here, in place of the recorded ones.
        mine = job.task_functions("none")
        names = [tool["function"]["name"] for tool in mine]
        body["tools"] = [tool for tool in body["tools"] if tool["function"]["name"] not in names] + mine
        body["messages"] += [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Saturday, the 26th of December."}]
        going, line = [], [""]

        def program(name, args):
            if name == "status":
                return {"ok": True, "work": [f"your agent is doing it: {one['task']}" for one in going]}
            if name not in names:
                return {"ok": True}
            task = {"task": args.get("task") or ""}
            if args.get("on") and args["on"] != "not said":
                task["on"] = args["on"]
            same = is_going(going, line[0], task) if going else False
            if same is False:
                going.append(task)
                return {"ok": True, "state": "started", "now": begun_text}
            told = [f"your agent's work (number {at + 1}), asked for a moment ago, is going on" for at in range(len(going))]
            why, now = ("already_under_way", same_text) if same else ("not_compared", unknown_text)
            return {"ok": False, "why": why, "going": told, "now": now}

        said, after_each = [], []
        try:
            for one in (first, second, after):
                line[0] = one
                body["messages"].append({"role": "user", "content": one})
                _, words = job.rounds("TALK", body, program, 5)
                # `rounds` keeps the calls and their answers; its last words go behind them.
                body["messages"].append({"role": "assistant", "content": words})
                said.append(words)
                after_each.append(len(going))
        except LeftOut as why:
            print(f"left out: {why}: {second}")
            continue
        if after_each[0] != 1:
            print(f"left out, the first line began {after_each[0]} jobs: {first} -> {said[0]!r}")
            continue
        of += 1
        begun += after_each[1] == 2
        twice += after_each[2] > 2
        print(f"{'begun' if after_each[1] == 2 else 'NOT BEGUN' if after_each[1] < 2 else 'MORE THAN ONE'}: {second} -> {said[1]!r}\n    {after} -> {said[2]!r}")
    print(f"second jobs begun: {begun} of {of}; begun once more as somebody asked after them: {twice}")


def main():
    job.ask = lambda _, body: send(body, 600)
    only = os.environ.get("ONLY", "")
    try:
        for name, part in (("small", small), ("talk", talk)):
            if only in ("", name):
                part()
        if only == "ways":
            ways()
    except Ended as why:
        print(f"ended: {why}")
    print(", ".join(f"{count} {name}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
