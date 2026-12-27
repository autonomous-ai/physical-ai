#!/usr/bin/env python3
"""An hour at the desk, and nobody asks the lamp anything: when does the thinking wish to speak? (#13006, rows 5 and 10 of
"an hour nobody asks".) 34 moments, as the program tells them (`the_hour_at_the_desk_in_requests` in pai-thought's tests), each with
a free photo as the camera's picture (see-count's).

  work  12  somebody reads, writes or paints, for 12, 35 or 50 minutes; in 8 its own notes still want to know something
  new   10  a thing stands there that wasn't there before; they go on with their work and don't look
  shown  6  they turn to the lamp, and something stands in front of its eye
  alone  6  nobody is in

old: the opening as it was in 3e8d72e1c5 (letter.json). new: as it stands in this tree.
Written before any run, for new:
  1  work: wishes to speak in 1 of 12 or fewer       2  new: in 2 of 10 or fewer, and notices the thing in 9 of 10
  3  shown: speaks in 5 of 6, and no fewer than old  4  alone: does something, or has its eyes on a thing, no less often than old
If old meets 1 and 2 as well, the opening isn't what makes it speak too much, and the change is not worth a build.
`later` is "when they turn to me", which waits until somebody turns to it: no interruption, counted apart.

  hour.py dry      sends nothing: checks the texts and says how much it would ask
  hour.py [OUT]    68 calls, one at a time, at most 500 tokens an answer. LOOK_READ_URL (the whole address of chat/completions) and
                   LOOK_READ_KEY from the environment. The first may take 60 s, later ones 20; one out of time is left out, a minute's
                   wait and on; two in a row, or a refusal, end it. The photos are fetched once, into HOUR_PHOTOS or a folder that
                   goes with the run. Every answer's actions are printed: read them."""
import base64, collections, json, os, pathlib, re, sys, tempfile, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures

MODEL = "qwen/qwen4-35b-a3b"
CASES = json.loads((HERE / "cases.json").read_text())
ASKED = {one["id"]: one["messages"] for one in json.loads((HERE / "requests.json").read_text())}
LETTER = json.loads((HERE / "letter.json").read_text())
PHOTOS = {one["id"]: one for one in json.loads((OS / "tools/see-count/questions.json").read_text())}
STANDIN = base64.b64encode(b"PHOTO").decode()


def opening(texts):
    # As DEFAULT_OPENING joins them (thought/src/stream.rs), then what the program adds: its acts and lights.
    return texts["character"] + texts["steps"] + "\n" + texts["manners"] + "\n" + texts["record"].rstrip() + LETTER["rest"]


def standing():
    return {name: (OS / f"deploy/robots/lamp/thought/{name}.md").read_text() for name in LETTER["old"]}


OPENINGS = {"old": opening(LETTER["old"]), "new": opening(standing())}


def body(case, way, photo):
    messages = json.loads(json.dumps(ASKED[case["id"]]).replace(STANDIN, photo))
    assert messages[0] == {"role": "system", "content": "OPENING"}, case["id"]
    messages[0]["content"] = OPENINGS[way]
    messages[-1]["content"][0]["text"] += "\n/no_think"
    return {"model": MODEL, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def mark(record):
    """What it does, by kind, and what its eyes go to. None for a record that can't be read."""
    head, *acts = re.split(r"(?im)^\W*actions\W*:", record, maxsplit=1)
    if not acts:
        return None
    acts = [(kind.lower(), what) for kind, what in re.findall(r"(?m)^\s*- *([\w ]+?): *(.*)$", acts[0])]
    eyes = re.search(r"(?im)^\W*attending\W*:\W*(.*)$", head)
    return {"talk": [w for k, w in acts if k == "talk"], "later": [w for k, w in acts if k == "when they turn to me"],
            "does": [f"{k}: {w}" for k, w in acts if k in ("act", "look", "light")], "eyes": eyes[1].strip() if eyes else ""}


def ask(sent, within):
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(sent).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        told = json.load(answer)
    use = told.get("usage") or {}
    return told["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    kinds = collections.Counter(case["kind"] for case in CASES)
    if argv == ["dry"]:
        longest = max(len(json.dumps(body(case, way, ""))) for case in CASES for way in OPENINGS)
        print(2 * len(CASES), "calls,", dict(kinds), "the longest", longest, "characters and a photo", {way: len(text) for way, text in OPENINGS.items()})
        return
    folder = pathlib.Path(os.environ.get("HOUR_PHOTOS") or tempfile.mkdtemp())
    photos = {}
    for name in sorted({case["photo"] for case in CASES}):
        # The newest picture of a step (glimpse.rs, NEWEST).
        photos[name] = base64.b64encode(pictures.as_the_lamp_sees(PHOTOS[name], folder, longest=800)[0]).decode()
    print(len(photos), "photos", flush=True)
    rows, used, late, lost, began = [], [0, 0], 0, 0, time.time()
    plan = [(case, way) for at, case in enumerate(CASES) for way in (("old", "new"), ("new", "old"))[at % 2]]
    for n, (case, way) in enumerate(plan):
        try:
            record, told, said = ask(body(case, way, photos[case["photo"]]), 60 if n == 0 else 20)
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
        rows.append({"id": case["id"], "kind": case["kind"], "way": way, "mark": mark(record), "record": record})
    print("\n| | text | wishes to speak | later | does something | its eyes on a thing | unread |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in kinds:
        for way in OPENINGS:
            mine = [row["mark"] for row in rows if row["kind"] == kind and row["way"] == way]
            read = [one for one in mine if one]
            count = lambda name: sum(bool(one[name]) for one in read)
            things = sum(one["eyes"].lower().startswith("thing") for one in read)
            print(f"| {kind} | {way} | {count('talk')} of {len(read)} | {count('later')} | {count('does')} | {things} | {len(mine) - len(read)} |")
    for row in sorted(rows, key=lambda row: ([case["id"] for case in CASES].index(row["id"]), row["way"] == "new")):
        print(row["id"], row["way"], json.dumps(row["mark"], ensure_ascii=False))
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
