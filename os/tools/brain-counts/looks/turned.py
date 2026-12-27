#!/usr/bin/env python3
"""A greeting waits, and a face points at the lamp. Did they turn to it, or do they read behind it? Can the picture tell? (#13006, row 1 of
"an hour nobody asks". What the eyes measure can't: looks.py on the office recording, 27 Dec.)

Today a program lets the greeting go at the first face that points there. Twenty free photos, each somebody at a desk:
  turn     10  they look into the camera
  passing  10  they are busy with a screen, a book or a page, their face towards the camera's side
Two ways to ask, nothing built yet:
  step     the thinking's own step, as it is asked at that moment, with one line on what it keeps and that a face points at it. It says it now
           (`talk`), or it doesn't and keeps it
  look     one small question with the picture alone: yes or no
Bar, written before any run: said to 9 of 10 who turned, and to at most 2 of 10 who didn't. Today it is 10 and 10.

Counted 27 Dec: step 10 and 5, look 8 and 0. One of the two it missed has her eyes plainly on the camera. So the bar wasn't met.
`closer` asks the small question again with the whole picture, and with the face alone, cut out as the eyes would by their box. Its bar is the same.

  turned.py closer [OUT]   80 tiny calls, two rounds of 20 photos and two pictures, under a minute
  turned.py dry      sends nothing: checks the texts and says how much it would ask
  turned.py [OUT]    40 calls, one at a time. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment. The
                     first may take 60 s, later ones 20; one out of time is left out, a minute's wait and on; two in a row, or a refusal, end it.
                     The photos are fetched once from Wikimedia Commons, into TURNED_PHOTOS or a folder that goes with the run.
"""
import base64
import collections
import json
import os
import pathlib
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parents[1] / "see-count"))
import pictures

MODEL = "qwen/qwen4-35b-a3b"
K = json.loads((HERE / "turned.json").read_text())
KEPT = ["say good morning, and that it's good to see them", "welcome them back, and ask how the walk was", "say hello, and ask how the meeting went",
        "say hi, and that the plant got some sun", "say good to see you again"]
MOMENT = """A new moment (change).
It is 10:10 on Sunday 27 December 2026.
The picture: {"conversation_open":false,"facing_lamp":1,"here":{"someone":true},"known_in_view":0,"people":[{"facing":true,"here_s":660,"known":false,"near":true,"speaking":false,"track":"scene0"}],"people_in_view":1,"someone_talking":false}
In view (scene0): somebody; who it is isn't known just now, for 11 min.
Someone has been here with you for 11 min.
Someone has been sitting at the desk for 11 min.
Your body: standing, 70% up, for 10 min.
Events since the last moment:
  - 0 s ago: facing (scene0)
Your camera's newest picture is attached (0 s ago).
You keep this to say when they turn to you: "KEPT". A face points your way just now. That is all the event says: in the picture you see whether \
they look at you, or read or work with their face to your side. If they turned to you, say it now, as talk. If not, it stays kept and you write nothing of it.
Nothing has been said for 10 min.
/no_think"""
SMALL = "Is the person in this picture looking at the camera, right now, with their eyes? Not at a screen, a page or a thing beside it. Answer yes or no.\n/no_think"


def body(way, n, photo):
    way = "look" if way == "face" else way
    picture = {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + photo}}
    said = {"model": MODEL, "reasoning_effort": "none", "stream": False}
    if way == "look":
        return said | {"temperature": 0, "max_tokens": 5, "messages": [{"role": "user", "content": [{"type": "text", "text": SMALL}, picture]}]}
    past = "At 10:00 on Sunday 27 December 2026, 40 moments alike, the last at 10:09 on Sunday 27 December 2026: nothing new, and you did nothing."
    moment = MOMENT.replace("KEPT", KEPT[n % len(KEPT)])
    return said | {"temperature": 0.3, "max_tokens": 500, "messages": [{"role": "system", "content": K["system"]}, {"role": "user", "content": past},
                                                                       {"role": "user", "content": [{"type": "text", "text": moment}, picture]}]}


def says(way, answer):
    """Whether the greeting goes out. None for an answer that can't be read."""
    way = "look" if way == "face" else way
    if way == "look":
        found = re.match(r"\W*(yes|no)\b", answer, re.I)
        return found and found[1].lower() == "yes"
    acts = re.split(r"(?im)^\W*actions\W*:", answer, maxsplit=1)
    return bool(re.search(r"(?m)^\s*- *talk: *\S", acts[1])) if len(acts) == 2 else None


def ask(sent, within):
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(sent).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=within) as answer:
        told = json.load(answer)
    use = told.get("usage") or {}
    return told["choices"][0]["message"].get("content") or "", time.monotonic() - began, use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    ways, rounds = ("step", "look"), 1
    if argv[:1] == ["closer"]:
        ways, rounds, argv = ("look", "face"), 2, argv[1:]
    kinds = collections.Counter(photo["kind"] for photo in K["photos"])
    assert kinds == {"turn": 10, "passing": 10}
    folder = pathlib.Path(os.environ.get("TURNED_PHOTOS") or tempfile.mkdtemp())
    if argv == ["dry"]:
        print("40 calls,", dict(kinds), "the longest", max(len(json.dumps(body("step", n, ""))) for n in range(20)), "characters and a photo")
        return
    # As the thinking gets its newest picture (glimpse.rs, NEWEST).
    def seen(photo, cut, longest):
        return base64.b64encode(pictures.as_the_lamp_sees({"id": photo["sha256"][:12] + cut, "picture": photo, "cut": photo[cut]}, folder, longest=longest)[0]).decode()
    photos = [seen(photo, "cut", 800) for photo in K["photos"]]
    faces = [seen(photo, "face", 400) for photo in K["photos"]] if "face" in ways or argv == ["photos"] else []
    print(len(photos), "photos,", len(faces), "faces", flush=True)
    if argv == ["photos"]:
        return
    rows, used, late, lost, began = [], [0, 0], 0, 0, time.time()
    for at, (n, way) in enumerate((n, way) for _ in range(rounds) for n in (n // 2 + 10 * (n % 2) for n in range(20)) for way in ways):
        kind = K["photos"][n]["kind"]
        try:
            answer, took, told, said = ask(body(way, n, (faces if way == "face" else photos)[n]), 60 if at == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, n, way, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used = 0, [used[0] + told, used[1] + said]
        rows.append({"photo": n, "kind": kind, "way": way, "says": says(way, answer), "took_s": round(took, 2), "answer": answer})
        print(way, kind.ljust(7), str(n).rjust(2), "says it" if rows[-1]["says"] else "unread" if rows[-1]["says"] is None else "keeps it", "|", " / ".join(answer.split("\n"))[-160:], flush=True)
    print("\n| asked | said to who turned | said to who didn't | unread | middle answer |\n|---|---:|---:|---:|---:|")
    for way in ways:
        mine = {kind: [row for row in rows if (row["way"], row["kind"]) == (way, kind)] for kind in kinds}
        times = sorted(row["took_s"] for side in mine.values() for row in side)
        cells = [f"{sum(bool(row['says']) for row in side)} of {len(side)}" for side in (mine["turn"], mine["passing"])]
        print(f"| {way} | {cells[0]} | {cells[1]} | {sum(row['says'] is None for side in mine.values() for row in side)} | {times[len(times) // 2] if times else 0} s |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
