#!/usr/bin/env python3
"""The thinking's opening with half its stories: is a lesson lost with the story that taught it? (#13006, the PM's 15:53)

25 moments, one for each lesson, as the program tells them (`the_lessons_in_requests` in pai-thought's tests). In 17 the story
stayed, in 8 it went ("gone"). built: the four files as in first/build-2000b (as-built.json). half: as they stand in this tree.
The moments are invented and are none of the stories' own.
Written before any run, each moment twice in each text, for half:
  1  kept: right as often as built, or at most 1 of 34 fewer      2  gone: at most 1 of 16 fewer
  3  no record that can't be read, where built has none
What is right is in lessons.json ("want"). It is a first sort: read the records.

  lessons.py dry     checks the texts, sends nothing
  lessons.py [OUT]   100 calls, one at a time, at most 500 tokens an answer, some 7,000 in. LOOK_READ_URL and LOOK_READ_KEY from
                     the environment. The first may take 60 s, later ones 20; one out of time is left out, a minute's wait and
                     on; two in a row, or a refusal, end it."""
import json, os, pathlib, re, sys, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
THOUGHT = HERE.parents[2] / "deploy/robots/lamp/thought"
CASES = json.loads((HERE / "lessons.json").read_text())
ASKED = {one["id"]: one["messages"] for one in json.loads((HERE / "lessons-requests.json").read_text())}
BUILT = json.loads((HERE / "as-built.json").read_text())
REST = json.loads((HERE / "rest.json").read_text())
KINDS = {"when they turn to me": "later"}


def opening(texts):
    return texts["character"] + texts["steps"] + "\n" + texts["manners"] + "\n" + texts["record"].rstrip() + REST


OPENINGS = {"built": opening(BUILT), "half": opening({name: (THOUGHT / f"{name}.md").read_text() for name in BUILT})}


def body(case, way):
    messages = json.loads(json.dumps(ASKED[case["id"]]))
    assert messages[0]["content"] == "OPENING"
    messages[0]["content"] = OPENINGS[way]
    messages[-1]["content"] += "\n/no_think"
    return {"model": "qwen/qwen4-35b-a3b", "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def wrong(case, record):
    """What isn't as the lesson has it. None for a record that can't be read."""
    head, *acts = re.split(r"(?im)^\W*actions\W*:", record, maxsplit=1)
    if not acts:
        return None
    kinds = [KINDS.get(kind.lower(), kind.lower()) for kind, _ in re.findall(r"(?m)^\s*- *([\w ]+?): *(.*)$", acts[0])]
    line = lambda name: (re.search(rf"(?im)^\W*{name}\W*:\W*(.*)$", head) or [0, ""])[1].strip().lower()
    out = []
    for what, want in case["want"].items():
        if what == "listening":
            fine = line("listening").startswith(want)
        elif what == "mood":
            fine = bool(re.match(want, line("the mood")))
        elif what == "body":
            # It shows: an act or a light, or a feeling, which its body and light show by themselves.
            fine = bool({"act", "light", "look"} & set(kinds)) or not line("the mood").startswith("still")
        elif what == "does":
            fine = bool({"act", "light", "look", "web_search"} & set(kinds)) or line("attending").startswith("thing")
        else:
            fine = (what in kinds) == bool(want)
        if not fine:
            out.append(what)
    return out


def ask(sent, within):
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(sent).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        told = json.load(answer)
    use = told.get("usage") or {}
    return told["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    if argv == ["dry"]:
        print(4 * len(CASES), "calls", {way: len(text) for way, text in OPENINGS.items()}, "characters of opening,",
              {had: sum(case["had"] == had for case in CASES) for had in ("kept", "gone")})
        return
    plan = [(case, way) for turn in range(2) for at, case in enumerate(CASES) for way in (("built", "half"), ("half", "built"))[(at + turn) % 2]]
    rows, used, late, lost = [], [0, 0], 0, 0
    for n, (case, way) in enumerate(plan):
        try:
            record, told, said = ask(body(case, way), 60 if n == 0 else 20)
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
        rows.append({"id": case["id"], "had": case["had"], "way": way, "wrong": wrong(case, record), "record": record})
    for way in OPENINGS:
        for had in ("kept", "gone"):
            mine = [row for row in rows if (row["way"], row["had"]) == (way, had)]
            print(f"## {way}, the story {had}: right {sum(row['wrong'] == [] for row in mine)} of {len(mine)}, can't be read {sum(row['wrong'] is None for row in mine)}")
    for case in CASES:
        print(case["id"].ljust(18), case["had"], {way: [row["wrong"] for row in rows if (row["id"], row["way"]) == (case["id"], way)] for way in OPENINGS})
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
