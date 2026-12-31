#!/usr/bin/env python3
"""Drawn films of one desk, each with its sheet: somebody goes, somebody else sits down, the desk is as it was, and a cup is new. For `film.py` and `look_in_time.py`.

    drawn_desk.py FOLDER       NAME.mp4 and NAME.csv for each, NAME.does.json with the words of the scene beside it; needs `ffmpeg`
    drawn_desk.py does NAME.does.json film.json     puts them into what `film.py make` wrote

- **other-cup-later:** the second one sits there for ten seconds, then puts a cup down.
- **other-cup-with-them:** the cup stands there from the moment they come.
- **soon-cup-with-them:** the same after only twenty seconds, so that by the world the room was never empty. *`film.py` has whoever comes again as another face, so it's somebody else here too.*
- **other-no-cup:** nothing is new but them. Whatever is told of a thing here is false.
- **other-two-things:** while the first one sits there a book and a bottle are put down, and stay; the second one comes with a cup. *All three told once, none taken as known because it stood there as somebody else came (Look-up and Mirror PM on #13392).*

**Three with the head turned away** (`lamp turns`, and the picture along with it), as in a real room: then no look has seen the desk empty, and today a place goes whose newest picture has somebody in it.
- **away-as-they-leave:** other-two-things; the head is turned away before the first one goes and back once the second one sits there.
- **away-unseen-book:** the head turns away, then the first one puts the book down and goes. *No look has ever seen it.*
- **away-nothing-new:** nothing is new but them; the desk was understood.

**Two with somebody of whom no sense knows** (Quiet 2 on #13392: "others are at the desk, and somebody comes in backwards or sits down behind them, with no face for the eyes"). Their kind is `unseen`, so that the eyes aren't told; the looks find them.
- **behind-comes-backwards:** the first one sits there all along, the second one comes in with their back to the lamp and stays.
- **behind-sits-down:** the second one comes in low at the side and sits down behind the first.

**Two where the same one sits there all along and nothing new comes** (tests-9674 on #13392: with fewer thoughts what moved or changed comes late, 3 of 3):
- **still-cup-moved:** the cup that stood there stands elsewhere.
- **still-screen-changed:** the screen shows something else.

In the others the room is empty for a hundred seconds in between, so that by the world nobody is there any more (sixty). *Drawn: how a real person covers a desk, their shadow, and what our Qwen makes of it, it can't show.*"""
import csv
import json
import pathlib
import subprocess
import sys

DESK = ["color=c=0x8f9698:s=640x480:r=5:d={long}", "drawbox=x=0:y=300:w=640:h=180:color=0x6a5a48:t=fill", "drawbox=x=40:y=150:w=190:h=130:color=0x20262b:t=fill", "drawbox=x=52:y=162:w=166:h=106:color=0x3d5a73:t=fill",
        "drawbox=x=120:y=280:w=30:h=30:color=0x2b2b2b:t=fill", "drawbox=x=60:y=350:w=150:h=36:color=0xc9c4b8:t=fill", "drawbox=x=520:y=60:w=80:h=150:color=0xd9dccb:t=fill", "drawbox=x=470:y=390:w=110:h=16:color=0x7a2f2f:t=fill"]
FIRST, SECOND = ((280, 130, 0x35506B, 0xC49A7C), (310, 110, 0x9A8F3A, 0x7D5A45))
TWO = ((20, "drawbox=x=170:y=400:w=70:h=20:color=0x2f6b3a:t=fill:enable='gte(t,20)'", "book|notebook", "a green book"), (22, "drawbox=x=560:y=300:w=24:h=80:color=0x1f3f8f:t=fill:enable='gte(t,22)'", "bottle", "a blue bottle"))
CUP = "drawbox=x=250:y=400:w=34:h=42:color=0xf2f2ee:t=fill:enable='gte(t,{at})'"


def person(who, begins, ends):
    x, y, coat, skin = who
    when = f"enable='between(t,{begins},{ends})'"
    return [f"drawbox=x={x}:y={y + 90}:w=170:h=170:color=0x{coat:06x}:t=fill:{when}", f"drawbox=x={x + 50}:y={y}:w=70:h=88:color=0x{skin:06x}:t=fill:{when}"]


# The picture's part a radian of the base moves it by: half of it for 760 of the servo's 4,096 (`pai_msgs::head_settle::CAMERA_TURN`).
TURNED = 100
ASIDE = round(TURNED / 360 * 4096 / 760 / 2 * 640)
# What stands where the head looks then, so that it's no blank wall.
BESIDE = ["drawbox=x=720:y=90:w=150:h=190:color=0x5b6e52:t=fill", "drawbox=x=960:y=40:w=120:h=260:color=0x8a5f3c:t=fill"]
# Their back, no skin: (what is drawn, the words to know them by in a thought's question, what the sheet says). They come at `UNSEEN`.
UNSEEN = 90
BEHIND = {"behind-comes-backwards": (["drawbox=x=500:y=130:w=90:h=170:color=0x7a3b2e:t=fill", "drawbox=x=520:y=85:w=50:h=50:color=0x2a1d14:t=fill"], "dark red", "somebody with their back to you, in dark red, behind the other one"),
          "behind-sits-down": (["drawbox=x=480:y=200:w=120:h=100:color=0x2f5d50:t=fill", "drawbox=x=512:y=155:w=52:h=48:color=0x4a3222:t=fill"], "in green", "somebody seen from behind, in green, who has sat down behind the other one")}

# name: (when the head turns away, when back)
AWAY = {"away-as-they-leave": (43, 150), "away-unseen-book": (19, 150), "away-nothing-new": (43, 150)}
WITH_TWO = {"other-two-things": TWO, "away-as-they-leave": TWO, "away-unseen-book": TWO[:1]}

# name: (how long, the second that the first one goes, that somebody comes, who, the cup's second)
FILMS = {"other-cup-later": (200, 45, 145, SECOND, 155), "other-cup-with-them": (200, 45, 145, SECOND, 145), "soon-cup-with-them": (120, 45, 65, SECOND, 65), "other-no-cup": (200, 45, 145, SECOND, None), "other-two-things": (200, 45, 145, SECOND, 145),
         "away-as-they-leave": (200, 45, 145, SECOND, 145), "away-unseen-book": (200, 45, 145, SECOND, None), "away-nothing-new": (200, 45, 145, SECOND, None),
         "behind-comes-backwards": (150, 150, None, None, None), "behind-sits-down": (150, 150, None, None, None)}

# name: (the second, what is drawn, kind, words, what). Both have the cup from the beginning.
SAT, MOVED = 90, "drawbox=x={x}:y=400:w=34:h=42:color=0xf2f2ee:t=fill:enable='{when}'"
STILL = {"still-cup-moved": ([MOVED.format(x=250, when=f"lt(t,{SAT})"), MOVED.format(x=430, when=f"gte(t,{SAT})")], "moved", "cup|mug", "a white cup"),
         "still-screen-changed": ([MOVED.format(x=250, when="gte(t,0)"), f"drawbox=x=52:y=162:w=166:h=106:color=0xe8e4d2:t=fill:enable='gte(t,{SAT})'", f"drawbox=x=70:y=180:w=90:h=60:color=0xb3402e:t=fill:enable='gte(t,{SAT})'"], "changed", "screen|monitor|display", "a white page on the screen")}
FILMS.update({name: (240, 240, None, None, None) for name in STILL})


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for name, (long, goes, comes, who, cup) in FILMS.items():
        drawn = [one.format(long=long) for one in DESK] + person(FIRST, 5, goes) + (person(who, comes, long) if comes else []) + [f"{box}:enable='gte(t,{UNSEEN})'" for box in BEHIND.get(name, ([],))[0]] + STILL.get(name, ([],))[0] + ([CUP.format(at=cup)] if cup else []) + [box for _, box, _, _ in WITH_TWO.get(name, ())]
        if name in AWAY:
            away, back = AWAY[name]
            drawn = [one.replace("s=640x480", "s=1280x480").replace("y=300:w=640", "y=300:w=1280") for one in drawn] + BESIDE + [f"crop=640:480:x='if(between(t,{away},{back - 0.1}),{ASIDE},0)':y=0"]
            with open(folder / f"{name}.does.json", "w", encoding="utf-8") as out:
                json.dump([[-20, "lamp stands"], [away, f"lamp turns {TURNED}"], [back, "lamp turns 0"]], out)
        drawn += ["noise=alls=3:allf=t"]
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", ",".join(drawn), "-c:v", "libx264", "-crf", "20", "-preset", "veryfast", "-pix_fmt", "yuv420p", str(folder / f"{name}.mp4")], check=True)
        rows = [(5, "came", "", "somebody sits down")] + ([(goes, "left", "", "they go"), (comes, "came", "", "somebody sits down")] if comes else [(SAT, *STILL[name][1:])] if name in STILL else [(UNSEEN, "unseen", *BEHIND[name][1:])]) + ([(cup, "new", "cup|mug", "a white cup")] if cup else [])
        rows = sorted(rows + [(at, "new", words, what) for at, _, words, what in WITH_TWO.get(name, ())], key=lambda row: row[0])
        with open(folder / f"{name}.csv", "w", encoding="utf-8") as out:
            told = csv.writer(out, lineterminator="\n")
            told.writerows([("from", "until", "kind", "words", "act", "what"), *((at, "", kind, words, "either", what) for at, kind, words, what in rows)])
        print(name)


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "does":
        film = json.loads(pathlib.Path(sys.argv[3]).read_text(encoding="utf-8"))
        film["does"] = json.loads(pathlib.Path(sys.argv[2]).read_text(encoding="utf-8"))
        pathlib.Path(sys.argv[3]).write_text(json.dumps(film, indent=1), encoding="utf-8")
    elif len(sys.argv) == 2:
        main(pathlib.Path(sys.argv[1]))
    else:
        sys.exit(__doc__)
