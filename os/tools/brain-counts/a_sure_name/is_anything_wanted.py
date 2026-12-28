#!/usr/bin/env python3
"""A sure sound of its name, and no name in the words. Whose line it was can't be told from a few words (`two_witnesses.py`). Another question: is anything wanted
in it at all? If not, the lamp looks up and says nothing, as somebody does who thinks they heard their name in others' talk, and the next line decides.

    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -B is_anything_wanted.py --made       the 32 made-up lines of ../a_sound_alone/count.py, three times each way: 192 short calls
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -B is_anything_wanted.py --calls HH:MM:SS,... [--from HH:MM] [--to HH:MM] RUN...
    python3 -B is_anything_wanted.py --test                                           asks nobody, reads nothing

RUN and --calls as for two_witnesses.py, whose lines, room and labels these are. No word anybody said is printed.

- `alone`   is there something in the line for it to do or answer, had it been said to the lamp?
- `in_talk` the same, and a line that only goes on with what others say to each other has nothing for it

Bars, set before any call. The sentence that was there first, `as_was`, had 42 and 27 of 48 and was too little. So a way has to be better than that on both sides:
- **made up:** 44 of 48 calls still answered, 30 of 48 others only looked up at
- **the day with people:** of the lines that weren't calls and were answered, at least 4 of 6 only looked up at; both calls answered
- **nights, calls whose name wasn't written:** 5 of 7 still answered
A lost call costs a second "Hey Lamp" to a lamp that already looks at who called, and no more: that is why 44, as before, is enough and 48 isn't asked. If neither way holds
all, the sound goes on calling as today, and nothing is built.
"""
import datetime
import importlib.util
import json
import gzip
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("two_witnesses", HERE / "two_witnesses.py")
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)
C, F, S = W.C, W.F, W.S

LAMP = C.QUESTION.split("\n")[0]
ALONE = ("You thought you heard your name just now, and you aren't sure. Look at the last line. If it was said to you, is there anything in it for you: a question, "
         "a wish, something to look at, a greeting, or a half line that goes on with what you said? A single word or a scrap that asks for nothing has nothing for you.")
IN_TALK = " Nor has a line that only goes on with what people are saying to each other, on a phone or on a radio, or that is meant for somebody it names."
END = "\nAnswer with one word: yes or no."
WAYS = {"alone": f"{LAMP}\n{ALONE}{END}", "in_talk": f"{LAMP}\n{ALONE}{IN_TALK}{END}"}


def ask_all(asks, groups):
    """`asks`: (group, room and line). How often each way says that something is wanted."""
    url, key = W.os.environ["LOOK_READ_URL"], W.os.environ["LOOK_READ_KEY"]
    yes, had, late, n = {}, {}, 0, 0
    for group, text in asks:
        for way, question in WAYS.items():
            C.QUESTION = question
            n += 1
            try:
                said, *_ = C.ask(url, key, text, 20 if n > 1 else 60)
            except W.urllib.error.HTTPError as error:
                print("ended: refused,", error.code)
                return table(yes, had, groups)
            except (OSError, ValueError, KeyError, IndexError) as error:
                late += 1
                print("late:", type(error).__name__, flush=True)
                if late == 3:
                    print("ended: three in a row without an answer")
                    return table(yes, had, groups)
                W.time.sleep(60)
                continue
            late = 0
            word = W.word_of(said)
            if word not in ("yes", "no"):
                had[group, way, "?"] = had.get((group, way, "?"), 0) + 1
            had[group, way] = had.get((group, way), 0) + 1
            # What can't be read is answered, as today.
            yes[group, way] = yes.get((group, way), 0) + (word != "no")
            if n % 40 == 0:
                print(f"{n} of {len(asks) * len(WAYS)}", flush=True)
    return table(yes, had, groups)


def table(yes, had, groups):
    print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for group in groups:
        call = group.startswith("call")
        cells = []
        for way in WAYS:
            of, wanted = had.get((group, way), 0), yes.get((group, way), 0)
            unread = had.get((group, way, "?"), 0)
            cells.append(f"{wanted if call else of - wanted} of {of}" + (f", {unread} unread" if unread else ""))
        print(f"| {group}: {'still answered' if call else 'only looked up at'} | " + " | ".join(cells) + " |")


def made():
    asks = []
    for _ in range(3):
        for group, cases in (("call", C.CALL), ("no call", C.NOT)):
            for case in cases:
                lines = C.told(case).split("\n")
                kept = [one for one in lines if "something much like your name" not in one]
                assert len(kept) == len(lines) - 1
                asks.append((group, "\n".join(kept)))
    ask_all(asks, ("call", "no call"))


def group_of(one, real):
    if one["real"] or S.clock(one["at"]) in real:
        return "call"
    return "no call, answered" if one["answered"] else "no call, not answered"


def test():
    assert LAMP.startswith("You are a small lamp") and LAMP.endswith("answer questions.")
    seen = []
    says = {"What time is it?": "Yes.", "Plan.": "No"}

    def ask(url, key, text, within):
        seen.append((C.QUESTION, text))
        return says.get(text.split('"')[-2], "maybe"), 0, 0

    C.ask, before = ask, C.ask
    W.os.environ.setdefault("LOOK_READ_URL", "x"), W.os.environ.setdefault("LOOK_READ_KEY", "x")
    import contextlib
    import io
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        made()
    C.ask = before
    assert len(seen) == 192 and {question for question, _ in seen} == set(WAYS.values())
    assert not any("much like your name" in text for _, text in seen)
    # 16 calls: one says yes, the other 15 can't be read and are answered. 16 others: one is a no.
    assert "| call: still answered | 48 of 48, 45 unread |" in out.getvalue(), out.getvalue()
    assert "| no call: only looked up at | 3 of 48, 45 unread |" in out.getvalue(), out.getvalue()
    at = 1_766_900_000_000
    one = {"real": False, "at": at, "answered": True}
    assert [group_of(one, set()), group_of({**one, "answered": False}, set()), group_of(one, {S.clock(at)})] == ["no call, answered", "no call, not answered", "call"]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] == ["--made"]:
        return made()
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--calls", help="the clocks of two_witnesses.py --list that were calls, by commas")
    asks.add_argument("--leave", default="", help="clocks nobody can tell, left out on both sides")
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told, played = [], []
    for run in args.runs:
        told += list(S.rows(run))
        for cases in (Path(run) / "cases.jsonl", Path(run) / "cases.jsonl.gz"):
            if cases.exists():
                with (gzip.open if cases.suffix == ".gz" else open)(cases, "rt") as file:
                    for text in file:
                        played += [(said["from"], said["to"]) for said in json.loads(text).get("said") or []
                                   if isinstance(said, dict) and said.get("from") and said.get("to") and F.NAME.search(said.get("words") or "")]
    some = list(W.found(told, played))
    if some and (args.begins or args.ends):
        day = datetime.datetime.fromtimestamp(some[-1]["at"] / 1000, S.ZONE).date()
        clock = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
        some = [one for one in some if (not args.begins or clock(args.begins) <= one["at"]) and (not args.ends or one["at"] < clock(args.ends))]
    clocks = {S.clock(one["at"]) for one in some}
    real, leave = ({one.strip() for one in (text or "").split(",") if one.strip()} for text in (args.calls, args.leave))
    if (real | leave) - clocks:
        sys.exit(f"no such line: {', '.join(sorted((real | leave) - clocks))}")
    if not played and args.calls is None:
        sys.exit("which of them were calls? two_witnesses.py --list first, then --calls")
    some = [one for one in some if S.clock(one["at"]) not in leave]
    print(f"lines with a sure sound and no name in the words: {len(some)}; calls our Mac played: {len(played)}")
    ask_all([(group_of(one, real), one["head"] + one["tail"]) for one in some], ("call", "no call, answered", "no call, not answered"))


if __name__ == "__main__":
    main()
