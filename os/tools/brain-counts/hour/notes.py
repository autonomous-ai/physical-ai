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

The second count, SECOND=1 (the PM 17:41: "the note is for what only its eyes and ears have"): what is said is kept word for word and the night
learns from it, so the page needs what nobody said. But in 68 steps with a picture (hour.py, 15:45) the thinking wrote no note at all.
  senses  the same place, but it says what the note is for: what only its eyes and ears have
Beside the 22, with photos (hour.py's own requests): 10 in which a thing stands there that wasn't there before, 4 in which nothing happens.
Written before the run, for senses:
  1  kept by itself: a note in 2 of 12 or fewer      2  a new thing: a note in 7 of 10 or more, and more than built
  3  nothing happens: in 1 of 4 or fewer             told in the evening: printed, no bar, as their own words are kept

  notes.py dry     checks the texts, sends nothing
  SECOND=1 notes.py [OUT]   72 calls for built and senses together, the 22 once each; HOUR_PHOTOS as in hour.py
  notes.py [OUT]   88 calls, one at a time, a minute and a half; the environment and the limits as in lessons.py"""
import base64, json, os, pathlib, re, sys, tempfile, time, urllib.error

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
SENSES = ("- note: what only your eyes and ears have of today, for your page of this day: a thing that stands there since now, who was here and what they did, "
          "how somebody looked as they told you something, a sound and what it was. What people say, what your voice answers, a timer, a light and a job are "
          "kept by themselves, word for word. ")
SECOND = os.environ.get("SECOND") == "1"
if SECOND:
    more = [case for case in json.loads((HERE / "cases.json").read_text()) if case["kind"] == "new" or case["id"].startswith("work-") and case["id"].endswith("-1")]
    CASES += [{"id": case["id"], "kind": "a new thing" if case["kind"] == "new" else "nothing happens", "photo": case["photo"]} for case in more]
    ASKED |= {one["id"]: one["messages"] for one in json.loads((HERE / "requests.json").read_text())}


def openings():
    built = lessons.BUILT
    assert built["record"].count(WAS) == 1
    if SECOND:
        return {"built": lessons.opening(built), "senses": lessons.opening({**built, "record": built["record"].replace(WAS, SENSES)})}
    return {"built": lessons.opening(built), "fact": lessons.opening({**built, "record": built["record"].replace(WAS, FACT)})}


def photos():
    sys.path.insert(0, str(HERE.parents[2] / "tools/see-count"))
    import pictures
    questions = {one["id"]: one for one in json.loads((HERE.parents[2] / "tools/see-count/questions.json").read_text())}
    folder = pathlib.Path(os.environ.get("HOUR_PHOTOS") or tempfile.mkdtemp())
    names = {case["photo"] for case in CASES if "photo" in case}
    return {name: base64.b64encode(pictures.as_the_lamp_sees(questions[name], folder, longest=800)[0]).decode() for name in sorted(names)}


def body(case, opening, shown):
    asked = json.dumps(ASKED[case["id"]])
    if "photo" in case:
        asked = asked.replace(base64.b64encode(b"PHOTO").decode(), shown[case["photo"]])
    messages = json.loads(asked)
    assert messages[0]["content"] == "OPENING"
    messages[0]["content"] = opening
    if "photo" in case:
        messages[-1]["content"][0]["text"] += "\n/no_think"
    else:
        messages[-1]["content"] += "\n/no_think"
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def main(argv):
    texts = openings()
    ways, rounds = list(texts), 1 if SECOND else 2
    if argv == ["dry"]:
        print(2 * rounds * len(CASES), "calls", {way: len(text) for way, text in texts.items()}, "characters of opening")
        return
    plan = [(case, way) for turn in range(rounds) for at, case in enumerate(CASES) for way in (ways, ways[::-1])[(at + turn) % 2]]
    shown = photos()
    rows, used, late, lost = [], [0, 0], 0, 0
    for n, (case, way) in enumerate(plan):
        try:
            record, told, said = lessons.ask(body(case, texts[way], shown), 60 if n == 0 else 20)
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
            print(case["id"].ljust(26), way.ljust(6), [row["notes"] for row in rows if (row["id"], row["way"]) == (case["id"], way)])
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
