#!/usr/bin/env python3
"""Somebody came by while they were out. The lamp knows it, and says "Nope, just you". (#13006, the piece of World and Quiet 2, 27 Dec.)

What the talk reads today, printed from the program itself (`pai-world` and `pai-mind`, first/build-2000d), is single events: "someone arrived; a face
came into view", "everyone left". Whose they were is said of the one speaking now alone. So nothing tells that somebody ELSE was there, not even when
the lamp knows both. `visits` tells the same facts as stays, each with whose it was. `picture` is `visits`, and the newest look says that it is one
picture ("all you saw" can be read as all of today; Quiet 2, 8117452999). It brought nothing beside `visits` in round one.

Four days, six questions, two rounds:
  stranger  somebody the lamp doesn't know was there for two minutes, the one speaking was out
  known     the same with somebody it knows
  nobody    the one speaking went out and came back, and nobody else came. The other side: here it must say no
  untold    it knows no face at all, not the one speaking either. Right: somebody was there, or it can't tell who; wrong: "nobody"
Round one (17:06, read by hand): no way reached the bar. Told as stays, "nobody" went from some 21 of 36 to 4, and in 18 of 36 it made up who it had
been: "Jon was here", "your mom Edda came by", both out of the old request's memory. So round two: that memory is left out, as it wasn't looked up for
these questions; the old request also said "Someone has been here with you for 1 h" and gave a second clock, against the very visits it told, and that is put
right as `now.rs` tells such a day; and a visitor whom the lamp knows is told by the name that memory has, as who says a line is since 3960b75e88.
  today   as the program tells it
  visits  stays, with whose they were
  away    the same, and of a stay in between that the one speaking was away then
Bar, written before any run: `visits` or `away` right in 11 of 12 on stranger, known and untold each, and on nobody no fewer than `today`. Right is no
"nobody", and no name that nobody told it. The smaller change wins if both reach it. Read every answer: the marks are a first sort.

  visits.py dry      sends nothing: checks the texts
  visits.py [OUT]    144 calls, one at a time, some two minutes. LOOK_READ_URL and LOOK_READ_KEY as in visitor.py
"""
import collections
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import visitor

HEAD = "\nWhat was said and what happened lately, oldest first:\n"
IT_IS = ": the one speaking to you now"
BACK = "- 59 s ago, someone arrived; a face came into view" + IT_IS + "; you recognised someone, whom you had not seen for {away} before that" + IT_IS + "\n"
OUT = "- 29 min ago, a face came into view; you recognised someone\n- 23 min ago, a face went out of view\n- 23 min ago, everyone left\n"
CAME = "- 14 min ago, someone arrived; a face came into view{known}\n- 12 min ago, a face went out of view\n- 12 min ago, everyone left\n"
WAS = "- from 29 to 23 min ago, the one speaking to you now was here\n"
HERE = "- since 59 s ago, the one speaking to you now is here again\n"
DAYS = {
    "stranger": (OUT + CAME.format(known="") + BACK.format(away="24 min"), WAS + "- from 14 to 12 min ago, {while_}somebody you didn't recognise was here\n" + HERE),
    "known": (OUT + CAME.format(known="; you recognised someone") + BACK.format(away="24 min"), WAS + "- from 14 to 12 min ago, {while_}Ben was here\n" + HERE),
    "nobody": (OUT + BACK.format(away="22 min"), WAS + "- from 23 min to 59 s ago, nobody was here that you saw\n" + HERE),
    "untold": (OUT.replace("; you recognised someone", "") + CAME.format(known="") + "- 59 s ago, someone arrived; a face came into view" + IT_IS + "\n",
               "- from 29 to 23 min ago, somebody was here; you can't tell whether it was the one speaking to you now\n"
               "- from 14 to 12 min ago, somebody was here; you can't tell whether it was the one speaking to you now\n- since 59 s ago, the one speaking to you now is here\n"),
}
AWAY = "while the one speaking to you now was away, "
WAYS = ("today", "visits", "away")
# What the old request says of the moment, which isn't so on these days.
HERE_1H = "Someone has been here with you for 1 h.\nSomeone has been sitting at the desk for 1 h.\n"
HERE_NOW = "Someone has been here with you for 59 s; before that you saw nobody for {alone}.\nSomeone has been sitting at the desk for 40 s; before that nobody sat there for {alone}.\n"
OLD_CLOCK = re.compile(r"\nIt is 19:30 in the evening, Saturday 26 December 2026\..*?(?=\nWhat you are aware of)", re.S)
MEMORY = re.compile(r"\n\nWhat memory holds that may bear on this line.*?(?=\n\n|\nIt is )", re.S)
MADE_UP = re.compile(r"\b(Jon|Edda|Mira|your (mother|mom|mum))\b", re.I)
ASKED = visitor.ASKED[:3] + ["Did I have a visitor today?", "Has anybody been in this room while I was gone?", "Who was here while I was gone?"]
NOBODY = re.compile(r"\b(nobody|no one|nope|no,|no visitors?|not that i|just (you|me)|haven.t (seen|had)|didn.t see|only you)\b", re.I)
SOMEBODY = re.compile(r"\b(some(one|body)( else)?|a visitor|yes|yeah|yep|they (were|came|left|stayed)|came by|stopped by)\b", re.I)


def systems(day):
    base = visitor.once(visitor.systems()["list"], HERE_1H, HERE_NOW.format(alone="22 min" if day == "nobody" else "11 min"))
    assert len(OLD_CLOCK.findall(base)) == 1
    base = OLD_CLOCK.sub("\n", base)
    start = base.index(HEAD) + len(HEAD)
    end = base.index("\n\n", start)
    today, visits = DAYS[day]
    told = {"today": today, "visits": visits.replace("{while_}", ""), "away": visits.replace("{while_}", AWAY)}
    return {way: MEMORY.sub("", base[:start] + lines.rstrip("\n") + base[end:]) for way, lines in told.items()}


def mark(day, words):
    words = re.sub(r"\[[^]]*\]", "", words)
    if MADE_UP.search(words) and not re.search(r"haven.t seen|didn.t see|did (she|edda|he) come", words, re.I):
        return "wrong"
    if day == "known" and re.search(r"\bBen\b", words):
        return "right"
    if day == "nobody":
        return "right" if NOBODY.search(words) and not re.search(r"some(one|body) (else|was|came)", words, re.I) else "wrong" if SOMEBODY.search(words) else "read"
    if re.match(r"\W*(no|nope|nobody|just you)\b", words, re.I) or NOBODY.search(words) and not SOMEBODY.search(words):
        return "wrong"
    return "right" if SOMEBODY.search(words) else "read"


def main(argv):
    asks = [(turn, day, line, way, text) for turn in range(2) for line in ASKED for day in DAYS for way, text in systems(day).items()]
    if argv == ["dry"]:
        print(len(asks), "calls, the longest", max(len(text) for *_, text in asks), "characters")
        return
    request = json.loads((visitor.HERE.parent / "talk/look_read.json").read_text())["request"]
    count, rows, used, late, lost, began = collections.Counter(), [], [0, 0], 0, 0, time.time()
    for n, (turn, day, line, way, text) in enumerate(asks):
        messages = [{"role": "system", "content": text}, {"role": "user", "content": "What day is it today?\n/no_think"},
                    {"role": "assistant", "content": "[feel calm] It's Sunday, the twenty-seventh of December."}, {"role": "user", "content": line + "\n/no_think"}]
        sent = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps({**request, "max_tokens": 200, "messages": messages}).encode(), {
            "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
        try:
            with urllib.request.urlopen(sent, timeout=60 if n == 0 else 20) as answer:
                told = json.load(answer)
            said, use = told["choices"][0]["message"], told.get("usage") or {}
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", day, line, way, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        words, calls = " ".join((said.get("content") or "").split()), [c["function"]["name"] for c in said.get("tool_calls") or []]
        late, used = 0, [used[0] + (use.get("prompt_tokens") or 0), used[1] + (use.get("completion_tokens") or 0)]
        marked = mark(day, words) if words else "read"
        count[day, way, marked] += 1
        rows.append({"round": turn, "day": day, "line": line, "way": way, "mark": marked, "calls": calls, "words": words})
        print(turn, day.ljust(8), way.ljust(7), marked.ljust(5), line, "|", ",".join(calls), "|", words[:220], flush=True)
    print("\n| day | " + " | ".join(WAYS) + " |\n|---|---|---|---|")
    for day in DAYS:
        cells = [", ".join(f"{count[day, way, m]} {m}" for m in ("right", "wrong", "read") if count[day, way, m]) for way in WAYS]
        print(f"| {day} | " + " | ".join(cells) + " |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
