#!/usr/bin/env python3
"""A new thing stands on the desk, and the thinking doesn't see it. Which line makes it blind? (#13006, found in sixty.py of 27 Dec 18:10)

For 39 minutes a red box stood beside the notebook, large and plain in the picture that was sent (looked at). In 351 steps of nine hours not one
`seeing` named it. It wrote its own last sentence again, "they are still writing in the notebook, pen moving on the page", in 39 to 51 of
60 steps word for word. In single steps in which "What you saw before" told of quite another picture it noticed the thing 10 times of 10 (hour.py).

Two moments out of the program (anew-requests.json, made by the example `hour`): twenty quiet minutes, then the first step with the box (`new`),
and one some 24 s later (`later`). Six ways, one thing changed in each:
  as         as it is
  no-before  without the line "What you saw before, ...: "...""
  no-notes   without its own notes of the last step
  neither    without both
  first      `seeing` in the record asks for what is there now and isn't in what it saw before, first
  pair       the picture of the step before goes with the newest, and is told so
Each six times. `same`: the same with the picture without the box, six times: nothing new may be named.
Written before any run:
  1  as names the box in 3 of 12 or fewer. If not, a single step doesn't show the fault, and the rest proves nothing.
  2  a mend names it in 10 of 12 or more, and in `same` nothing that isn't there (read by eye)
  If no-before alone does it, the line is the cause. The smallest that holds goes in.
Named means: in `seeing`, `thought`, `awareness`, `attending`, `learning` or the notes.

  anew.py dry      makes the pictures, checks the texts, sends nothing
  anew.py [OUT]    108 calls, one at a time, some two minutes; the environment as in lessons.py, HOUR_PHOTOS as in sixty.py"""
import base64, json, pathlib, re, sys, tempfile, time, urllib.error

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lessons, sixty

HERE = pathlib.Path(__file__).resolve().parent
THOUGHT = HERE.parents[2] / "deploy/robots/lamp/thought"
ASKED = json.loads((HERE / "anew-requests.json").read_text())
WAYS = ["as", "no-before", "no-notes", "neither", "first", "pair"]
BEFORE = re.compile(r'What you saw before, [^\n]*\n')
NOTES = re.compile(r'\nYour notes from your last step: [^\n]*')
SEEING = 'seeing: ... (what the moment shows, as it shows it: "they looked at you")'
FIRST = 'seeing: ... (first what is there now and isn\'t in what you saw before; then what the moment shows, as it shows it: "they looked at you")'
ONE = re.compile(r"Your camera's newest picture is attached \([^)]*\)\.")
TWO = "Two pictures of your camera are attached: the one of your last step, then the newest."


def once(text, old, new):
    found = re.subn(old, lambda _: new, text) if isinstance(old, re.Pattern) else (text.replace(old, new), text.count(old))
    assert found[1] == 1, (found[1], old)
    return found[0]


def body(when, way, shown, box):
    messages = json.loads(json.dumps(ASKED[when]))
    record = {name: (THOUGHT / f"{name}.md").read_text() for name in ("character", "steps", "manners", "record")}
    if way == "first":
        record["record"] = once(record["record"], SEEING, FIRST)
    assert messages[0]["content"] == "OPENING"
    messages[0]["content"] = lessons.opening(record)
    words, *pictures = messages[-1]["content"]
    if way in ("no-before", "neither"):
        words["text"] = once(words["text"], BEFORE, "")
    if way in ("no-notes", "neither"):
        messages[-2]["content"] = once(messages[-2]["content"], NOTES, "")
    url = lambda name: {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + shown[name]}}
    now = url("after" if box else "before")
    pictures = [now]
    if way == "pair":
        words["text"] = once(words["text"], ONE, TWO)
        # In the later step the one before has the box too: what is new then is new since it last said what it saw.
        pictures = [url("before"), now]
    words["text"] += "\n/no_think"
    messages[-1]["content"] = [words, *pictures]
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="anew-")))
    shown = {name: base64.b64encode((folder / f"{name}-800.jpg").read_bytes()).decode() for name in ("before", "after")}
    plan = [(turn, when, box, way) for turn in range(6) for when, box in (("new", True), ("later", True), ("new", False)) for way in WAYS[turn:] + WAYS[:turn]]
    if argv == ["dry"]:
        for _, when, box, way in plan:
            body(when, way, shown, box)
        print(len(plan), "calls,", folder)
        return
    rows, used, late, lost = [], [0, 0], 0, 0
    for n, (turn, when, box, way) in enumerate(plan):
        try:
            record, told, said = lessons.ask(body(when, way, shown, box), 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", when, way, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used = 0, [used[0] + told, used[1] + said]
        head = re.split(r"(?im)^\W*actions\W*:", record, maxsplit=1)[0]
        seeing = (re.search(r"(?im)^\W*seeing\W*:(.*)$", record) or [0, ""])[1].strip()
        rows.append({"when": when if box else "same", "way": way, "named": bool(sixty.BOX.search(head)), "in seeing": bool(sixty.BOX.search(seeing)),
                     "talk": re.findall(r"(?m)^\s*- *talk: *(.*)$", record), "seeing": seeing, "record": record})
    print("| | the box named, new | later | of these in `seeing` | wishes to speak | the box named where it isn't |\n|---|---:|---:|---:|---:|---:|")
    for way in WAYS:
        mine = {when: [row for row in rows if (row["way"], row["when"]) == (way, when)] for when in ("new", "later", "same")}
        there = mine["new"] + mine["later"]
        print(f"| {way} | " + " | ".join(f"{sum(row['named'] for row in mine[when])} of {len(mine[when])}" for when in ("new", "later"))
              + f" | {sum(row['in seeing'] for row in there)} | {sum(bool(row['talk']) for row in there)} | {sum(row['named'] for row in mine['same'])} of {len(mine['same'])} |")
    for row in sorted(rows, key=lambda row: (WAYS.index(row["way"]), row["when"])):
        print(row["way"].ljust(9), row["when"].ljust(5), "box" if row["named"] else "   ", row["seeing"][:130], row["talk"] or "")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
