"""Same three rooms as six-rooms, changing only the sound evidence.

No change to the system question or a line without a detector reading.
Run offline to see the inputs. --run asks 48 questions per version.
"""
import argparse
from pathlib import Path
import runpy

room = runpy.run_path(str(Path(__file__).with_name("six-rooms.py")))
base = room["base"]
CUES = {
    "named": ("{ms} ms {when} the start of this line you heard something much like your name, "
              "Lamp: {score} of 100, and from 90 you are sure. Speech to text often writes "
              "Lamp as somebody else's name. Or they called somebody else whose name sounds like yours."),
    "readings": ("Two readings of the same speech follow. The ear listening for your name "
                 "heard a possible “Lamp” {ms} ms {when} the start of this line "
                 "(score {score} of 100). The written reading often mistakes a call to you for a "
                 "call to someone else. Which reading fits what you can see and what they say?"),
}


def question(version, place, words, score, offset):
    text = room["told"](place, words, None, offset)
    before, now = text.rsplit("\n", 1)
    cue = CUES[version].format(ms=abs(offset), when="before" if offset < 0 else "after",
                               score=int(score * 100 + .5))
    return "\n".join((before, cue, now))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--version", choices=CUES, default="named")
    args = parser.parse_args()
    for kind in ("for_me", "for_me_yours"):
        system = (base["MIND"] / (kind + ".md")).read_text().rstrip()
        for label in ("alone", "pair", "unseen", "other"):
            place = "pair" if label == "other" else label
            readings = room["OTHER" if label == "other" else "LINES"]
            answers = []
            for w, s in zip(readings, base["SCORES"]):
                text = question(args.version, place, w, s, 0)
                answers.append(base["ask"](system, text) if args.run else text)
            print(args.version, kind, label, answers.count("lamp"), answers, flush=True)


if __name__ == "__main__":
    main()
