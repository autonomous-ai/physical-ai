#!/usr/bin/env python3
"""What belongs on the page of the day? (#13006, the PM 17:27 and 17:33)

Seven lists of 27 Dec as they would stand on the page (evening.py): 66 lines in 1.1 hours of thinking, 61 of them what somebody asked for,
a timer, or what the lamp told; four times how chocolate is made, four times one story. All of it is kept elsewhere, word for word: what was
said in memory, a timer by the schedule, a job by the tasks. Nobody tells the thinking so.

  built   the opening of first/build-2000b
  fact    the same, and at `note` the one fact: that this is kept by itself, and what the page is read for
22 moments as the program tells them (the_lessons_in_requests in pai-thought's tests, LESSONS_IN), each the step in which it hears a line:
  12  a timer, the light, the weather, a joke: kept by itself     10  a wedding, a sick cat, an exam: to be told in the evening
Each twice in each text. Written before any run, for fact:
  1  kept by itself: a note in 3 of 24 or fewer
  2  to be told in the evening: a note in 18 of 20 or more, and in no more than 1 fewer than built
If built has a note in fewer than 8 of the 24, one step doesn't show the fault, and it proves nothing.

  notes.py dry     checks the texts, sends nothing
  notes.py [OUT]   88 calls, one at a time, a minute and a half; the environment and the limits as in lessons.py"""
import json, pathlib, re, sys, time, urllib.error

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons

HERE = pathlib.Path(__file__).resolve().parent
CASES = json.loads((HERE / "notes.json").read_text())
ASKED = {one["id"]: one["messages"] for one in json.loads((HERE / "notes-requests.json").read_text())}
WAS = "- note: what happened today, for your page of this day. "
FACT = ("- note: what happened today, for your page of this day, which is read in the evening, by you and by them. What people say to you, what your voice "
        "answers, a timer, a light and a job are kept by themselves, word for word, and stand there without you. The page has what is in none of those: "
        "what you saw, how a thing went for them, what they would still want to know about this day in a year. ")


def openings():
    built = lessons.BUILT
    assert built["record"].count(WAS) == 1
    return {"built": lessons.opening(built), "fact": lessons.opening({**built, "record": built["record"].replace(WAS, FACT)})}


def body(case, opening):
    messages = json.loads(json.dumps(ASKED[case["id"]]))
    assert messages[0]["content"] == "OPENING" and case["says"] in json.dumps(messages[-1], ensure_ascii=False)
    messages[0]["content"] = opening
    messages[-1]["content"] += "\n/no_think"
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def main(argv):
    texts = openings()
    if argv == ["dry"]:
        print(4 * len(CASES), "calls", {way: len(text) for way, text in texts.items()}, "characters of opening")
        return
    plan = [(case, way) for turn in range(2) for at, case in enumerate(CASES) for way in (("built", "fact"), ("fact", "built"))[(at + turn) % 2]]
    rows, used, late, lost = [], [0, 0], 0, 0
    for n, (case, way) in enumerate(plan):
        try:
            record, told, said = lessons.ask(body(case, texts[way]), 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", case["id"], way, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used = 0, [used[0] + told, used[1] + said]
        rows.append({"id": case["id"], "kind": case["kind"], "way": way, "notes": re.findall(r"(?m)^\s*- *note: *(.*)$", record), "record": record})
    print("| | " + " | ".join(texts) + " |\n|---|---:|---:|")
    for kind in dict.fromkeys(case["kind"] for case in CASES):
        mine = {way: [row for row in rows if (row["kind"], row["way"]) == (kind, way)] for way in texts}
        print(f"| {kind}: a note | " + " | ".join(f"{sum(bool(row['notes']) for row in one)} of {len(one)}" for one in mine.values()) + " |")
    for case in CASES:
        for way in texts:
            print(case["id"].ljust(12), way.ljust(5), [row["notes"] for row in rows if (row["id"], row["way"]) == (case["id"], way)])
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
