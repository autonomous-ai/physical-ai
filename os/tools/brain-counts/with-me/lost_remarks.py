#!/usr/bin/env python3
"""With `brain-loop/an-open-talk-waits-for-nobody` 89 of its 150 wishes to say something in an open talk would no longer be asked for (`in_a_talk.py`, 29 Dec). Brain Loop's condition of that evening: if even a few of those were heard and answered, the
piece doesn't go in in that form, whatever the moves say. So: which of them were heard, and did anybody answer?

    python3 -B lost_remarks.py --bus BUS... --record RECORD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B lost_remarks.py --test

BUS: files or folders with `mind/decision`, `voice/line` and `call/verdict`. RECORD: the folder with `day.*.jsonl`. No model, no word printed, nothing written.
- **a wish**: a thought in an open talk that wished to say something, by whether the branch would still ask it (`in_a_talk.by_the_branch`)
- **heard**: its remark was said (`mind/decision` of a moment, `said`; a wish kept and asked again counts for the first), and a line of it began to sound (`voice/line`)
- **answered**: a line settled as for the lamp ended within 20 s of the remark's last line. *Somebody may have wanted something else just then, so it's the most that can be claimed; every such case is given by its clock, to be read by whoever has the day*

**Set before any run (30 Dec, 0:55):** three or more of those that would go were heard and answered: the piece doesn't go in as it is. Fewer: this doesn't speak against it. It's told beside how many of the others were, so that one sees whether remarks in a talk are heard at all."""
import argparse
import collections
import datetime
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import in_a_talk  # noqa: E402
import real_talk  # noqa: E402
import why_it_moved as why  # noqa: E402
from with_me import ZONE, moments  # noqa: E402

ANSWER_MS = 20_000


def step(wish):
    return re.sub(r"-\d+(-again-\d+)?$", "", wish or "")


def said(told):
    """{the thought's id: the ms of its remark's last line}"""
    lines, out = collections.defaultdict(list), {}
    for at, topic, body in told:
        if topic == "voice/line" and body.get("ask") and not body.get("answers"):
            lines[body["ask"]].append(at)
    for _, topic, body in told:
        if topic == "mind/decision" and body.get("cause") == "moment" and body.get("said") is True:
            its = [at for ask in body.get("says") or [] for at in lines.get(ask, [])]
            if its:
                out[step(body.get("cause_id"))] = max(its)
    return out


def theirs(told):
    """The ms at which each line for the lamp was over: by its verdict's own word on it, or as the verdict was settled."""
    return sorted({body["line"]: at for at, topic, body in told if topic == "call/verdict" and body.get("line") and body.get("settled") is True and (body.get("called") or {}).get("open") is True}.values())


def count(found, told):
    """({by the branch: [wishes, heard, answered]}, the clocks of those that would go and were answered)"""
    heard, lines = said(told), theirs(told)
    out, when = {name: [0, 0, 0] for name in in_a_talk.BRANCH}, []
    for one in found:
        if not one["talk"] or why.ONLY_THINKS in one["messages"][-1][1] or "talk" not in one["wished"]:
            continue
        name = in_a_talk.by_the_branch(one)
        out[name][0] += 1
        at = heard.get(one["id"])
        if at is not None:
            out[name][1] += 1
            if any(at < line <= at + ANSWER_MS for line in lines):
                out[name][2] += 1
                if name == in_a_talk.GOES:
                    when.append(at)
    return out, sorted(when)


def tell(out, when):
    print("| its wishes to say something in an open talk | wishes | heard | and somebody said something to it within 20 s |\n|---|---:|---:|---:|")
    for name, its in out.items():
        print(f"| {name} | " + " | ".join(map(str, its)) + " |")
    if when:
        print("\nthose that would go and were answered: " + " · ".join(datetime.datetime.fromtimestamp(at / 1_000, ZONE).strftime("%H:%M:%S") for at in when))
    print("\n" + ("three or more were heard and answered: not in this form" if len(when) >= 3 else "fewer than three: this doesn't speak against it"))


def test():
    page = lambda name, text="", **more: {"id": name, "at": 0, "messages": [("user", text)], "wished": ["talk"], "does": ["talk: x"], "waits": False, "talk": True, "turned": True, "world": {"signals": {}}, **more}
    found = [page("s-1"), page("s-2"), page("s-3"), page("s-4", 'Heard since the last moment:\n  - {"called":{"open":true},"text":"so"}\n'), page("s-5", talk=False), page("s-6", wished=["act"]), page("s-7", why.ONLY_THINKS)]
    told = []
    for name, at, wish in (("d-1", 10_000, "s-1-0"), ("d-3", 90_000, "s-3-1-again-2"), ("d-4", 200_000, "s-4-0"), ("d-5", 300_000, "s-5-0")):
        told += [(at, "voice/line", {"ask": f"{name}-s1", "text": "x"}), (at + 2_000, "voice/line", {"ask": f"{name}-s1", "text": "y"}), (at + 2_500, "mind/decision", {"cause": "moment", "cause_id": wish, "said": True, "says": [f"{name}-s1"]})]
    told += [(50_000, "mind/decision", {"cause": "moment", "cause_id": "s-2-0", "said": False, "quiet": "superseded"})]
    told += [(at, "call/verdict", {"line": name, "settled": settled, "called": {"open": is_open}}) for at, name, settled, is_open in ((11_000, "l-0", True, True), (30_000, "l-1", True, True), (95_000, "l-2", True, False), (113_000, "l-3", True, True), (205_000, "l-4", True, True))]
    out, when = count(found, told)
    assert out == {in_a_talk.GOES: [3, 2, 1], in_a_talk.STAYS: [1, 1, 1], in_a_talk.OPEN: [0, 0, 0]} and when == [12_000], (out, when)
    tell(out, when)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--record")
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="18:00")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = ("mind/decision", "voice/line", "call/verdict")
    told = [row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end + ANSWER_MS]
    return tell(*count(moments(given.record, begin, end), told))


if __name__ == "__main__":
    main()
