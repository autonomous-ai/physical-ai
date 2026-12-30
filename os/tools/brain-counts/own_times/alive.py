#!/usr/bin/env python3
"""How alive an hour of the lamp was: what it did of its own accord, an hour, by its own day record. For a before and an after.

    alive.py --day 2026-12-31 --from HH:MM --to HH:MM RECORD      # the folder with day.*.jsonl, packed or plain; asks no model, prints no word anybody said
    alive.py --test

Counted is what was *carried out*, not what was wished: a move and a light that are told as done, a remark that was said, each
begun by a thought and by nobody's line. Beside it what a thought keeps or looks up, which no other program has to do: notes and searches.
**Different** ones are told apart by what they are: ten times the same small shift of its seat is one thing. For a remark, a note or a search each is
its own, but for one that says the same again. How it sits (shift, fold, stand) goes straight to the
body and the record doesn't say whether it was done, so those wishes stand by themselves. A thought made because "does a skill fit?" was asked isn't one of the thoughts here.

**Bar (the PM, #13196, 30 Dec):** its own acts and remarks an hour, 8 of 10 of the hour before or more. Under 20 in the hour before: too few to say.
Give both hours of one day with as many people about; an hour with people and one without can't be held against each other.
"""
import argparse
import collections
import datetime
import glob
import json
import os
import re
import tempfile
import zlib

ZONE = datetime.timezone(datetime.timedelta(hours=7))
KINDS = ("a move", "a light", "a remark", "a note", "a search")


def ms(day, clock):
    return int(datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)


def lines(path):
    with open(path, "rb") as file:
        data = file.read()
    if data[:2] != b"\x1f\x8b":
        yield from data.splitlines()
        return
    while data:
        unpack = zlib.decompressobj(31)
        try:
            text = unpack.decompress(data)
        except zlib.error:
            return
        yield from text.splitlines()
        data = unpack.unused_data


def files(folder):
    """The day's files, oldest first, packed or plain. One that lies there both ways, as while it is being packed, counts once."""
    plain = glob.glob(os.path.join(folder, "day.*.jsonl"))
    packed = [path for path in glob.glob(os.path.join(folder, "day.*.jsonl.gz")) if path[:-3] not in plain]
    return sorted(plain + packed, key=os.path.getmtime)


def rows(folder, begin, end):
    for path in files(folder):
        for line in lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if begin <= row.get("at_ms", 0) < end:
                yield row


def count(found):
    """Thoughts, and each thing done of its own accord as (kind, what)."""
    thoughts, does, seat = {}, [], 0
    for row in found:
        facts, by, what = row.get("facts") or {}, row.get("by"), row.get("what")
        if by == "stream" and what == "asked" and facts.get("cause") != "skills" and "-once" not in row["id"] and "-fits" not in row["id"]:
            thoughts[row["id"]] = facts.get("cause")
        elif by == "stream" and what == "answered" and row["id"] in thoughts:
            seat += len(re.findall(r"^\s*- act: *(shift|fold|stand)\b", str((row.get("words") or {}).get("text") or ""), re.M))
            for kind, text in re.findall(r"^\s*- (note|web_search): *(.+)$", str((row.get("words") or {}).get("text") or ""), re.M):
                does.append(("a note" if kind == "note" else "a search", re.sub(r"\W+", " ", text).strip().lower()))
        elif by == "act" and what == "did" and facts.get("outcome") == "did" and facts.get("cause") in thoughts:
            what = str(facts.get("what"))
            does.append(("a light" if what.startswith("light.") else "a move", what))
        elif by == "talker" and what == "ended" and facts.get("cause") == "moment" and facts.get("said"):
            does.append(("a remark", re.sub(r"\W+", " ", str((row.get("words") or {}).get("sent") or "")).strip().lower()))
    return thoughts, does, seat


def tell(thoughts, does, seat, hours):
    per = lambda n: f"{n / hours:.0f}"  # noqa: E731
    print(f"{hours:.2f} hours, {len(thoughts)} whole thoughts, {per(len(thoughts))} an hour\n\n| of its own accord | all | an hour | different ones | an hour |\n|---|---:|---:|---:|---:|")
    all_of, other = collections.Counter(kind for kind, _ in does), collections.Counter(kind for kind, _ in set(does))
    for kind in KINDS:
        print(f"| {kind} | {all_of[kind]} | {per(all_of[kind])} | {other[kind]} | {per(other[kind])} |")
    shown = sum(all_of[kind] for kind in KINDS[:3])
    print(f"| **acts and remarks, the bar's** | **{shown}** | **{per(shown)}** | **{sum(other[kind] for kind in KINDS[:3])}** | **{per(sum(other[kind] for kind in KINDS[:3]))}** |")
    most = collections.Counter(what for kind, what in does if kind == "a move").most_common(3)
    print("\nthe commonest moves: " + (", ".join(f"{what} {n}" for what, n in most) or "none"))
    print(f"how it sits, wished only: {seat}, {per(seat)} an hour")
    return shown


def test():
    def row(what, by, one, facts, words=None):
        return {"what": what, "by": by, "id": one, "at_ms": 5, "facts": facts, "words": words or {}}
    made = [row("asked", "stream", "s-1", {"cause": "clock"}), row("asked", "stream", "s-2", {"cause": "skills"}),
            row("answered", "stream", "s-1", {}, {"text": "thought: x\nactions:\n- act: shift\n- note: today: a cup\n- web_search: what a bell is for"}),
            row("answered", "stream", "s-2", {}, {"text": "- note: not one"}),
            row("did", "act", "s-1-0", {"outcome": "did", "cause": "s-1", "what": "move.shift"}), row("did", "act", "s-1-1", {"outcome": "did", "cause": "s-1", "what": "move.shift"}),
            row("did", "act", "s-1-2", {"outcome": "refused", "cause": "s-1", "what": "move.lean"}), row("did", "act", "act-9-0", {"outcome": "did", "cause": "s-1-0", "what": "move.drawn"}),
            row("did", "act", "s-1-3", {"outcome": "did", "cause": "s-1", "what": "light.warm"}), row("did", "act", "called-1", {"outcome": "did", "cause": "called", "what": "light.white"}),
            row("ended", "talker", "d-1", {"cause": "moment", "said": True}, {"sent": "What is that?"}), row("ended", "talker", "d-2", {"cause": "moment", "said": False}, {"sent": ""}),
            row("ended", "talker", "d-3", {"cause": "line", "said": True}, {"sent": "Yes."})]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "day.1.jsonl"), "w", encoding="utf-8") as file:
            file.write("\n".join(json.dumps(one) for one in made))
        thoughts, does, seat = count(rows(folder, 0, 10))
        assert not list(rows(folder, 6, 10))
    assert list(thoughts) == ["s-1"] and collections.Counter(kind for kind, _ in does) == {"a move": 2, "a light": 1, "a remark": 1, "a note": 1, "a search": 1}, does
    assert seat == 1 and tell(thoughts, does, seat, 0.5) == 4
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("record", nargs="?")
    args.add_argument("--day")
    args.add_argument("--from", dest="begin")
    args.add_argument("--to", dest="end")
    args.add_argument("--test", action="store_true")
    given = args.parse_args()
    if given.test:
        return test()
    if not (given.record and given.day and given.begin and given.end):
        args.error("RECORD, --day, --from and --to")
    begin, end = ms(given.day, given.begin), ms(given.day, given.end)
    tell(*count(rows(given.record, begin, end)), (end - begin) / 3_600_000)


if __name__ == "__main__":
    main()
