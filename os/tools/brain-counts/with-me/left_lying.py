#!/usr/bin/env python3
"""Somebody called the lamp, the answer was written, and nobody heard a word of it. What became of it then (#13122, 29 December: Reviewer 4's evening, "who won the world cup", answered at 18:24 as they called again for something else)?

    python3 -B left_lying.py BUS... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B left_lying.py --test

BUS: files or folders with `mind/decision` and `act/progress`. No model is asked and no word is printed.

`pai-mind` says the same words again only where the voice ended them as `expired` (`aloud.rs`, `ran_out`). Where no end comes at all it gives up 1.5 s after the voice's 8, takes the words back, and the line waits: but nothing goes on with it until somebody
calls the lamp anew. So for each line answered `unsaid`: why the voice ended its words, and whether, and after how long, a later decision said something to it. `withdrawn` is what is told of words the mind took back itself.

**Set before the run.** Ten or more in a day of calls, or one in fifty of the lines that were to be answered: it's worth a mend of its own, in `pai-mind`, that says them again as for `expired`. Fewer: a line in the list, as Reviewer 4's own mend takes the
cause of the one we know."""
import argparse
import collections
import datetime
import pathlib
import statistics
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import real_talk  # noqa: E402
from with_me import ZONE  # noqa: E402

MANY, SHARE = 10, 0.02


def count(told):
    """(how many lines were to be answered, [(ms, why the voice ended it, seconds until something was said to it or none)])."""
    whys, decided = {}, collections.defaultdict(list)
    for at, topic, body in told:
        if topic == "act/progress" and body.get("why"):
            whys.setdefault(body.get("id"), body["why"])
        elif topic == "mind/decision" and body.get("cause") == "line":
            for line in {body.get("cause_id"), *(body.get("also") or [])}:
                decided[line].append((at, body))
    out, meant = [], 0
    for its in decided.values():
        meant += any(body.get("said") or body.get("quiet") == "unsaid" for _, body in its)
        first = next(((at, body) for at, body in its if body.get("quiet") == "unsaid"), None)
        if first is None:
            continue
        at, body = first
        # The talk's own id, its parts (`-p2`) and its lines (`-s1`) are the decision's.
        mine = [why for name, why in whys.items() if name and (name == body.get("id") or name.startswith(f"{body.get('id')}-"))]
        later = next((when for when, other in its if when > at and other.get("said")), None)
        out.append((at, mine[0] if mine else "never told an end", None if later is None else (later - at) / 1000))
    return meant, sorted(out)


def tell(meant, lying):
    print(f"{meant} lines were to be answered, {len(lying)} of them written and heard by nobody\n\n| why the voice ended it | how many | answered later | s until then, the middle | never |\n|---|---:|---:|---:|---:|")
    for why, many in collections.Counter(why for _, why, _ in lying).most_common():
        after = [late for _, its, late in lying if its == why and late is not None]
        print(f"| `{why}` | {many} | {len(after)} | {f'{statistics.median(after):.0f}' if after else '-'} | {many - len(after)} |")
    print("\n" + " · ".join(f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S}" for at, *_ in lying))
    if not meant:
        return print("no line was to be answered in these files: nothing is told by this")
    verdict = "worth a mend of its own" if len(lying) >= MANY or len(lying) >= SHARE * meant else "a line in the list"
    print(verdict)
    return verdict


def test():
    said = lambda at, line, **more: (at, "mind/decision", {"id": f"d-{at}", "cause": "line", "cause_id": line, "said": True, **more})
    lost = lambda at, line, **more: said(at, line, **{"said": False, "quiet": "unsaid", **more})
    end = lambda at, name, why: (at, "act/progress", {"id": name, "status": "failed", "why": why})
    told = [said(1, "a"), lost(1_000, "b"), end(1_001, "d-1000-s1", "dropped"), said(211_000, "c", also=["b"]), lost(300_000, "e"), lost(400_000, "f"), end(400_001, "d-400000-p2", "expired"), said(402_000, "f"),
            said(500_000, "g", said=False, quiet="stopped"), (600_000, "mind/decision", {"id": "m", "cause": "moment", "cause_id": "s-1", "said": False, "quiet": "unsaid"})]
    meant, lying = count(told)
    assert (meant, lying) == (5, [(1_000, "dropped", 210.0), (300_000, "never told an end", None), (400_000, "expired", 2.0)]), (meant, lying)
    assert tell(meant, lying) == "worth a mend of its own"
    assert tell(200, lying) == "a line in the list" and tell(0, []) is None
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("bus", nargs="*")
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="18:30")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = ("mind/decision", "act/progress")
    return tell(*count(sorted((row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end), key=lambda row: row[0])))


if __name__ == "__main__":
    main()
