#!/usr/bin/env python3
"""One face, three, one and none on the screen the lamp stands before, twelve times: for "a full room", "who is here" and "who has left" of `world_true.py`, where no three people can be found.

    full_room.py --try FOLDER      one pass, two minutes: does `world/state` count three at all?
    full_room.py --play FOLDER     the whole list, 19 minutes, full screen on this Mac
    full_room.py --test

It asks whether the world says what the eyes saw, within half a second, and not whether the eyes see well: so a picture does as well as a person. What it fills is a row of its own, "arranged, on a screen".
The people are six stills of the Wikitongues recordings (Wikimedia Commons, free licences; `full_room.json`), fetched by their checksums into FOLDER and kept nowhere else.
**Before it:** the test memory lies in the lamp, so that nobody on a picture is ever kept as somebody it knows; nobody sits or walks past before it.
A pass is 4 s of one face, 16 s of three, 4 s of one and 70 s of an empty screen: an occasion begins only once a whole minute had none."""
import argparse
import base64
import json
import pathlib
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
TIMES, EMPTY_FIRST = 12, 15
PASS = ((4, 1), (16, 3), (4, 1), (70, 0))        # for how many seconds how many faces
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
PAGE = """<!doctype html><meta charset="utf-8"><title>A full room</title>
<style>html,body{margin:0;height:100%;background:#777;cursor:none}main{display:grid;grid-template-columns:repeat(3,1fr);gap:1vw;height:100%}
img{width:100%;height:100vh;object-fit:cover;visibility:hidden}img.on{visibility:visible}</style><main></main>
<script>const trios=TRIOS,plan=PLAN,room=document.querySelector("main"),began=performance.now();
const all=trios.map(three=>three.map(one=>{const it=new Image();it.src="data:image/jpeg;base64,"+one;return it}));
let last="";setInterval(()=>{const s=(performance.now()-began)/1000,now=plan.find(([from,to])=>from<=s&&s<to)||[0,0,0,0],key=now.join();
if(key===last)return;last=key;const three=all[now[3]%all.length];three.forEach((it,n)=>it.classList.toggle("on",now[2]===3||now[2]===1&&n===1));
room.replaceChildren(...three)},50)</script>"""


def plan(times=TIMES):
    """[(from, to, how many faces, which pass)], in seconds."""
    out, at = [], EMPTY_FIRST
    for n in range(times):
        for lasts, faces in PASS:
            out.append((at, at + lasts, faces, n))
            at += lasts
    return out


def page(faces, times=TIMES):
    trios = [faces[n:n + 3] for n in range(0, len(faces) - 2, 3)]
    return PAGE.replace("TRIOS", json.dumps(trios)).replace("PLAN", json.dumps(plan(times)))


def play(folder, times):
    sys.path.insert(0, str(HERE.parents[1] / "see-count"))
    import pictures
    folder.mkdir(parents=True, exist_ok=True)
    stills = json.loads((HERE / "full_room.json").read_text(encoding="utf-8"))
    faces = [base64.b64encode(pictures.fetched(one, folder).read_bytes()).decode() for one in stills]
    shown, lasts = folder / "full-room.html", plan(times)[-1][1]
    shown.write_text(page(faces, times), encoding="utf-8")
    awake = subprocess.Popen(["caffeinate", "-d", "-t", str(lasts + 30)])
    chrome = subprocess.Popen([CHROME, f"--user-data-dir={folder / 'chrome'}", "--no-first-run", "--kiosk", shown.as_uri()], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    print("begun", time.strftime("%H:%M:%S"), flush=True)
    try:
        time.sleep(lasts + 5)
    finally:
        chrome.terminate()
        awake.terminate()
    print("over ", time.strftime("%H:%M:%S"))


def test():
    import world_true
    kinds = ("who is here", "who has left", "a full room")

    def occasions(eyes=lambda n, s, faces: faces):
        """How many occasions of each kind the scorer makes of the list, where the eyes find `eyes(pass, second of it, faces shown)`."""
        looks, passes = [], plan()
        for tick in range(passes[-1][1] * 5):
            s = tick / 5
            now = next((one for one in passes if one[0] <= s < one[1]), None)
            count = eyes(now[3], s - EMPTY_FIRST - now[3] * sum(lasts for lasts, _ in PASS), now[2]) if now else 0
            looks.append((int(s * 1000), {"faces": [{"confidence": 0.9, "ymin": 0.3, "ymax": 0.5}] * count}))
        said = {topic: [] for topic in world_true.TOPICS}
        said["humans/faces/tracked"] = looks
        began = world_true.stretches([(at, world_true.faces(body)) for at, body in looks])
        times = {kind: [at for what, at, _ in world_true.cases(said) if what == kind] for kind in kinds}
        return tuple(len({sum(b <= at for b in began[kind]) for at in times[kind]} - {0}) for kind in kinds)
    assert plan()[-1][1] == 1_143
    print("the eyes find: every face", occasions())
    assert occasions() == (12, 12, 12)
    late = occasions(lambda n, s, faces: min(faces, 2) if s < 5.5 else faces)
    never = occasions(lambda n, s, faces: min(faces, 2))
    twice = occasions(lambda n, s, faces: min(faces, 2) if n in (3, 7) else faces)
    walks = occasions(lambda n, s, faces: 1 if n in (3, 7) and 50 < s < 53 else faces)
    print("the third 1.5 s late", late, "| never the third", never, "| not in two passes", twice, "| somebody walks past in two gaps", walks)
    assert late == (12, 12, 12) and never == (12, 12, 0) and twice == (12, 12, 10) and walks[2] == 12 and min(walks) >= 10
    made = page(list("abcdef"))
    assert '[["a", "b", "c"], ["d", "e", "f"]]' in made and "TRIOS" not in made and "PLAN" not in made
    assert len(json.loads((HERE / "full_room.json").read_text(encoding="utf-8"))) == 6
    print("full_room: as meant")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("folder", nargs="?", type=pathlib.Path)
    ask.add_argument("--try", dest="once", action="store_true")
    ask.add_argument("--play", action="store_true")
    ask.add_argument("--test", action="store_true")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.folder or asked.once == asked.play:
        ask.error("--try or --play, and a FOLDER")
    play(asked.folder.resolve(), 1 if asked.once else TIMES)


if __name__ == "__main__":
    main()
