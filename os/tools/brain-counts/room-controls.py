"""Paired controls for six-rooms. Same fragments, same rooms.

Compare nobody visible against 76cedb1941 and test saying all six
to a second person without a name sound. No network unless --run.
"""
import argparse
from pathlib import Path
import runpy

room = runpy.run_path(str(Path(__file__).with_name("six-rooms.py")))
base = room["base"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    for kind in ("for_me", "for_me_yours"):
        system = (base["MIND"] / (kind + ".md")).read_text().rstrip()
        for label in ("unseen-76ced", "pair-no-name"):
            answers = []
            for words, score in zip(room["LINES"], base["SCORES"]):
                if label == "unseen-76ced":
                    text = room["ROOM"]["unseen"] + base["told"](words, 0, score, "76cedb1941")
                else:
                    text = room["told"]("pair", words, None, 0)
                answers.append(base["ask"](system, text) if args.run else text)
            print(kind, label, answers.count("lamp"), answers, flush=True)


if __name__ == "__main__":
    main()
