"""Show the timing column of the existing tongue10 result by case ID.

    python3 -B -I tongue_time.py RUN

RUN is the same single list used with by_kind.py, including cases.jsonl.
No microphone needed. This column alone cannot pass a language case.
"""
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "voice_among_people"))
import by_kind
from tongue_read import IDS, windows


def timing(run):
    # windows and by_kind.cases both use V.read's answers in playback order.
    # The former also checks the case IDs and each start against its question.
    spans = windows(run)
    rows = list(by_kind.cases(list(by_kind.V.rows(str(run)))))
    if len(rows) != len(IDS) or any(r["kind"] not in by_kind.KINDS for r in rows):
        raise ValueError("Incomplete list")
    for case, span, row in zip(IDS, spans, rows):
        print(case, "?" if span is None else "no" if row["wrong"] else "yes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    try:
        timing(parser.parse_args().run)
    except (OSError, ValueError, KeyError, TypeError, IndexError, EOFError):
        raise SystemExit("Cannot match ten answers to ten questions. No count.") from None
