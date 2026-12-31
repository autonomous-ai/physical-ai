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

In the others the room is empty for a hundred seconds in between, so that by the world nobody is there any more (sixty). *Drawn: how a real person covers a desk, their shadow, and what our Qwen makes of it, it can't show.*"""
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
# name: (when the head turns away, when back)
AWAY = {"away-as-they-leave": (43, 150), "away-unseen-book": (19, 150), "away-nothing-new": (43, 150)}
WITH_TWO = {"other-two-things": TWO, "away-as-they-leave": TWO, "away-unseen-book": TWO[:1]}

# name: (how long, the second that the first one goes, that somebody comes, who, the cup's second)
FILMS = {"other-cup-later": (200, 45, 145, SECOND, 155), "other-cup-with-them": (200, 45, 145, SECOND, 145), "soon-cup-with-them": (120, 45, 65, SECOND, 65), "other-no-cup": (200, 45, 145, SECOND, None), "other-two-things": (200, 45, 145, SECOND, 145),
         "away-as-they-leave": (200, 45, 145, SECOND, 145), "away-unseen-book": (200, 45, 145, SECOND, None), "away-nothing-new": (200, 45, 145, SECOND, None)}


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for name, (long, goes, comes, who, cup) in FILMS.items():
        drawn = [one.format(long=long) for one in DESK] + person(FIRST, 5, goes) + person(who, comes, long) + ([CUP.format(at=cup)] if cup else []) + [box for _, box, _, _ in WITH_TWO.get(name, ())]
        if name in AWAY:
            away, back = AWAY[name]
            drawn = [one.replace("s=640x480", "s=1280x480").replace("y=300:w=640", "y=300:w=1280") for one in drawn] + BESIDE + [f"crop=640:480:x='if(between(t,{away},{back - 0.1}),{ASIDE},0)':y=0"]
            with open(folder / f"{name}.does.json", "w", encoding="utf-8") as out:
                json.dump([[-20, "lamp stands"], [away, f"lamp turns {TURNED}"], [back, "lamp turns 0"]], out)
        drawn += ["noise=alls=3:allf=t"]
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", ",".join(drawn), "-c:v", "libx264", "-crf", "20", "-preset", "veryfast", "-pix_fmt", "yuv420p", str(folder / f"{name}.mp4")], check=True)
        rows = [(5, "came", "", "somebody sits down"), (goes, "left", "", "they go"), (comes, "came", "", "somebody sits down")] + ([(cup, "new", "cup|mug", "a white cup")] if cup else [])
        rows = sorted(rows + [(at, "new", words, what) for at, _, words, what in WITH_TWO.get(name, ())], key=lambda row: row[0])
        with open(folder / f"{name}.csv", "w", encoding="utf-8") as out:
            out.write("from,until,kind,words,act,what\n" + "".join(f"{at},,{kind},{words},either,{what}\n" for at, kind, words, what in rows))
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
