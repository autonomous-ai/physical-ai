"""Show the timing marks for tongue10 or feeling10 by case ID.

    python3 -B -I tongue_time.py RUN
    python3 -B -I tongue_time.py RUN --list feeling

RUN is the same single list used with by_kind.py, including cases.jsonl.
No audio needed. A timing mark alone cannot pass a case.
"""
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "voice_among_people"))
import by_kind
import own_sound


def timing(run, which="tongue"):
    ids = [f"{which}-{n:02}" for n in range(1, 11)]
    told = list(by_kind.V.rows(str(run)))
    rows = {one["cause"]: one for one in by_kind.cases(told)}
    for case, cause, ends, why in own_sound.matched(run, ids, told):
        row = rows.get(cause)
        if why or not row or row["kind"] not in by_kind.KINDS or row["first"] is None:
            print(case, "?")
        else:
            # Giving way to a speaker can be right in by_kind. These lists also require a whole answer.
            whole = all(end["ended"] == "whole" for end in ends.values())
            print(case, "yes" if whole and not row["wrong"] else "no")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("--list", dest="which", choices=("tongue", "tonguevi", "feeling"), default="tongue")
    args = parser.parse_args()
    try:
        timing(args.run, args.which)
    except (OSError, ValueError, KeyError, TypeError, IndexError, EOFError):
        raise SystemExit("Cannot read this list. No count.") from None
