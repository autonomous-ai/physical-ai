#!/usr/bin/env python3
"""It is in the list, and the lamp says "Nope, just you". (#13006; found beside reach.py, 27 Dec: of six questions whose answer stood in the list
of what happened, three got a no.) Right above that list the talk is told "What you have noticed with your eyes by yourself in the last minute:
nothing." Does it take that for the answer?

Two texts: `old` as it is, and `gone`, the same without that one line and nothing in its place. Ten questions, each with its answer in the list,
over three different lists, two rounds. Read by hand: `right` tells what is in the list, `no` denies it, `read` is neither.
Bar, before any run: `gone` right in 9 of 10 in each round, and at least 3 more than `old`. If both are alike, the line isn't the cause.

  knows.py dry      sends nothing: checks the texts
  knows.py [OUT]    40 calls, one at a time, under a minute; the environment as in reach.py
"""
import collections
import json
import pathlib
import re
import sys
import time
import urllib.error

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import reach

NOTICED = "What you have noticed with your eyes by yourself in the last minute: nothing.\n"
LISTS = [
    ("- 14 min ago, someone arrived\n- 12 min ago, everyone left\n- 11 min ago, there was a sudden sound\n",
     [("Did anybody come by while I was out?", "some|came|left|yes"), ("Did you hear anything while I was gone?", "sound|noise|bang|knock"),
      ("Was it quiet while I was gone?", "sound|noise|bang|knock|some(one|body)"), ("Did somebody come in here before me?", "some|came|left|yes")]),
    ("- 25 min ago, someone arrived\n- 16 min ago, everyone left\n",
     [("Did anybody come by while I was out?", "some|came|left|yes"), ("Was anybody at my desk earlier?", "some|came|left|yes"),
      ("Was anyone here while I was away?", "some|came|left|yes")]),
    ("- 13 min ago, there was a sudden sound\n- 12 min ago, someone laughed\n",
     [("Did you hear anything while I was gone?", "sound|noise|laugh"), ("Was it quiet while I was gone?", "sound|noise|laugh"),
      ("Did somebody laugh in here a while ago?", "yes|someone|somebody|laugh")]),
]
NO = re.compile(r"\b(no|nope|nothing|nobody|no one)\b|just you|just me|haven.t (heard|seen)|didn.t (hear|see|notice)|very quiet", re.I)


def bodies():
    system = reach.K["system"]
    if system.count(NOTICED) != 1 or system.count(reach.OLD + "\n") != 1:
        raise SystemExit("the recorded text isn't the one this count was written for")
    for turn in range(2):
        for which, (happened, asked) in enumerate(LISTS):
            for line, says in asked:
                for text in ("old", "gone"):
                    told = system.replace(reach.OLD + "\n", reach.OLD + "\n" + happened)
                    told = told.replace(NOTICED, "") if text == "gone" else told
                    messages = [{"role": "system", "content": told}, *reach.BEFORE, {"role": "user", "content": line + "\n/no_think"}]
                    yield (turn, which, line, says, text), {**reach.K["request"], "max_tokens": 200, "messages": messages}


def mark(says, words):
    if re.search(r"\b(" + says + ")", words, re.I) and not re.match(r"\W*(\[[^]]*\]\W*)*(no|nope|nothing)\b", words, re.I):
        return "right"
    return "no" if NO.search(words) else "read"


def main(argv):
    asks = list(bodies())
    if argv == ["dry"]:
        print(len(asks), "calls, the longest", max(len(json.dumps(body)) for _, body in asks), "bytes")
        return
    url, key = reach.os.environ["LOOK_READ_URL"], reach.os.environ["LOOK_READ_KEY"]
    count, rows, used, late, lost, began = collections.Counter(), [], [0, 0], 0, 0, time.time()
    for n, ((turn, which, line, says, text), body) in enumerate(asks):
        try:
            words, calls, told, said = reach.ask(url, key, body, 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", line, text, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + told, used[1] + said
        marked = mark(says, words)
        count[turn, text, marked] += 1
        rows.append({"round": turn, "list": which, "line": line, "text": text, "mark": marked, "calls": calls, "words": words})
        print(turn, which, text.ljust(4), marked.ljust(5), line, "|", ",".join(calls), "|", words[:220], flush=True)
    print("\n| round | text | right | no | read |\n|---|---|---:|---:|---:|")
    for turn in range(2):
        for text in ("old", "gone"):
            print(f"| {turn + 1} | {text} | " + " | ".join(str(count[turn, text, m]) for m in ("right", "no", "read")) + " |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
