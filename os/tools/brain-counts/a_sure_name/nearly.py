#!/usr/bin/env python3
"""A sleeping lamp that only pricks up its ears at something like its name, unseen: how many calls would reach it, and how often would it listen for nothing?

    python3 -B -I nearly.py [--from HH:MM] [--to HH:MM] RUN...
    python3 -B -I nearly.py --test

RUN as for name_facts.py. With a cases.jsonl(.gz) beside it, the calls our Mac played: of those with the name in them, how many the sound reached by each score.
Without one, a day of the room: how many hearings an hour reach it, how many times it would begin to listen (one after another within 10 s are one time), and in how
many of those a line was then taken as said to the lamp. Its own voice is left out. `name/heard` tells hearings from 0.5 on. No model, no word printed.
"""
import argparse
import bisect
import datetime
import gzip
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("name_facts", HERE / "name_facts.py")
F = importlib.util.module_from_spec(spec)
spec.loader.exec_module(F)
S = F.S
SCORES = (0.5, 0.6, 0.7, 0.8, 0.9)


def hearings(told):
    """Each hearing: when it began to be told, unix ms, the surest it was, and whether the lamp itself was heard then."""
    found, own, taken = {}, [], []
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "name/heard" and body.get("hearing"):
            one = found.setdefault(body["hearing"], [at, 0])
            one[1] = max(one[1], body.get("score") or 0)
        elif topic == "ears/level":
            own.append((at, bool(body.get("own_voice"))))
        elif topic == "call/verdict" and body.get("settled") and body.get("called", {}).get("open"):
            taken.append(at)
    when = [at for at, _ in own]
    out = []
    for at, score in sorted(found.values()):
        near = own[bisect.bisect_left(when, at - 700):bisect.bisect_right(when, at + 300)]
        out.append((at, score, any(mine for _, mine in near)))
    return out, taken


def calls(run):
    for name in ("cases.jsonl", "cases.jsonl.gz"):
        path = Path(run) / name
        if path.exists():
            with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as file:
                for text in file:
                    case = json.loads(text)
                    for said in case.get("said") or []:
                        if isinstance(said, dict) and said.get("from") and said.get("to") and F.NAME.search(said.get("words") or ""):
                            yield said["from"], said["to"], str(said.get("voice") or case.get("voice") or "-")


def times(some, least):
    """How often it would begin to listen: hearings within 10 s of the one before are one time. The first moment of each and the last."""
    out = []
    for at, score, own in some:
        if score < least or own:
            continue
        if out and at - out[-1][1] < 10_000:
            out[-1][1] = at
        else:
            out.append([at, at])
    return out


def tell(run, told, played):
    some, taken = hearings(told)
    out = [f"## {Path(run).name}"]
    if played:
        voices = sorted({voice for *_, voice in played})
        out += [f"{len(played)} calls with its name in them", "", "| the sound at least | reached | " + " | ".join(voices) + " |", "|---|" + "---:|" * (1 + len(voices))]
        best = [(voice, max((score for at, score, _ in some if begins - 300 <= at <= ends + 1_500), default=0)) for begins, ends, voice in played]
        for least in SCORES:
            by = [f"{sum(score >= least for one, score in best if one == voice)} of {sum(one == voice for one, _ in best)}" for voice in voices]
            out.append(f"| {least} | {sum(score >= least for _, score in best)} of {len(best)} | " + " | ".join(by) + " |")
        return out
    ats = [at for at, *_ in told]
    hours = (max(ats) - min(ats)) / 3_600_000 if ats else 0
    if not hours:
        return out + ["nothing in it"]
    out += [f"{hours:.1f} hours, no played calls", "", "| the sound at least | hearings | times it would listen | an hour | with a line taken as its own within 15 s |", "|---|---:|---:|---:|---:|"]
    for least in SCORES:
        begun = times(some, least)
        mine = sum(any(begins - 2_000 <= at <= ends + 15_000 for at in taken) for begins, ends in begun)
        out.append(f"| {least} | {sum(score >= least and not own for _, score, own in some)} | {len(begun)} | {len(begun) / hours:.1f} | {mine} |")
    return out


def test():
    at = 1_766_900_000_000
    name = lambda ms, which, score: (at + ms, "name/heard", {"hearing": which, "score": score})
    told = [(at, "ears/level", {"own_voice": False}), name(1_000, 1, 0.55), name(1_200, 1, 0.93), name(6_000, 2, 0.62), name(60_000, 3, 0.7),
            (at + 119_900, "ears/level", {"own_voice": True}), name(120_000, 4, 0.99), (at + 5_000, "call/verdict", {"settled": True, "called": {"open": True}}),
            (at + 3_600_000, "ears/level", {"own_voice": False})]
    day = "\n".join(tell("day", told, []))
    assert "| 0.5 | 3 | 2 | 2.0 | 1 |" in day and "| 0.9 | 1 | 1 | 1.0 | 1 |" in day, day
    played = [(at + 500, at + 2_500, "K"), (at + 59_000, at + 61_000, "M"), (at + 200_000, at + 202_000, "M")]
    night = "\n".join(tell("night", told, played))
    assert "| 0.5 | 2 of 3 | 1 of 1 | 1 of 2 |" in night and "| 0.9 | 1 of 3 | 1 of 1 | 0 of 2 |" in night, night
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    for run in args.runs:
        told = [one for one in S.rows(run) if one[1] in ("name/heard", "ears/level", "call/verdict")]
        if told and (args.begins or args.ends):
            day = datetime.datetime.fromtimestamp(max(at for at, *_ in told) / 1000, S.ZONE).date()
            clock = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
            told = [one for one in told if (not args.begins or clock(args.begins) <= one[0]) and (not args.ends or one[0] < clock(args.ends))]
        print("\n".join(tell(run, told, list(calls(run)))) + "\n")


if __name__ == "__main__":
    main()
