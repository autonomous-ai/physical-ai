#!/usr/bin/env python3
"""Thoughts that the end of something of its own began (`new`: "own" in the day's record): how had it ended, and what came of the thought? In the second head's hour 105 of 346 whole thoughts, 82 of them led to nothing (the PM, 8217553542 on #13196).
Sounds' line for the design (8218408454): what ended as it was meant to was known from the moment it was asked for, so it calls nobody; what was stopped, failed or never began does. How many are there of each?

    python3 -B how_it_ended.py RECORD --day 2026-12-30 --from 15:51 --to 16:50 --bus FILE...        RECORD: the folder with `day.*.jsonl`; FILE: with act/progress and voice/line
    python3 -B how_it_ended.py --test

No model is asked and no word is printed: counts alone. Of each such thought the ends (`act/progress`: done, stopped, failed) since the thought before it began. It stands in the first row that holds:
- **not as meant**: something it had said, or wished for in a thought, was stopped, failed, never began or gave way to a hand. In the second table by why, as its part tells it (Reviewer 1, 8218742657: 44 of 54 were remarks let go as others were talking); a thought with two whys stands under each
- **it had asked them something**: all as meant, and a line it said in that time has a question mark
- **as meant**: something it had said or wished for was done, and nothing else of its own
- **other parts' alone**: a head that turned to a face, a light of its mood. *Those begin no thought from `dfa0f08397` on*
- **no end found**: a look-up's answer, a sign-in, a wish that was left out, or a recording with a hole

**Led to something** is what somebody could notice or what stays, as the PM counted it: a remark, a move, a light, a skill or a search, a note; a feeling alone is nothing. Of whole thoughts only; those that failed stand beside it.

**Bars, set on 30 Dec, 18:00, before it read anything:** "it calls nobody" is worth it with at least half of these thoughts as meant, and it's safe if at most 1 in 5 of those led to something. More than that: what they led to is said by kind, and each is to be found again in the next thought before anybody builds it.
Fewer than twenty as meant: too few to say. No end found in more than 1 in 5: the recording doesn't carry it, and nothing is said.
*It can't say* whether the same would have come of the next thought: that one is told of the end all the same."""
import argparse
import bisect
import collections
import datetime
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import same_result as same  # noqa: E402
import why_it_moved as why  # noqa: E402
import with_me  # noqa: E402

KINDS = NOT_MEANT, ASKED, MEANT, OTHERS, NONE = ("not as meant", "it had asked them something", "as meant", "other parts' alone", "no end found")
ENDS = ("done", "stopped", "failed")
TOPICS = ("act/progress", "voice/line")
NOTHING = "a feeling that shows"


def bus(files):
    """[(ms, topic, body)] of the two topics, by the reader of recordings."""
    reader = same.lost_remarks.real_talk
    before, reader.WANTED = reader.WANTED, TOPICS
    try:
        return sorted(((at, topic, body) for file in files for at, topic, body in reader.rows(file)), key=lambda one: one[0])
    finally:
        reader.WANTED = before


def thoughts(folder):
    """[(ms, id, what was new, [kinds it led to] or None where it never came to its end)], every one that was asked, in order."""
    parts, asked, out = {}, {}, []
    for row in with_me.rows(folder):
        what, name, facts = row.get("what"), row.get("id"), row.get("facts") or {}
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and facts.get("round") == 1 and facts.get("cause") in ("clock", "change"):
            messages = with_me.of(row, "words", "messages") or []
            asked[name] = len(out), (with_me.told(messages[-1].get("content"), parts) or "") if messages else ""
            out.append([row["at_ms"], name, facts.get("new"), None])
        elif what == "answered" and name in asked:
            n, page = asked.pop(name)
            if facts.get("ended") == "whole":
                text = with_me.of(row, "words", "text") or ""
                out[n][3] = [kind for kind, _ in same.deeds(text, why.ONLY_THINKS not in page) if kind != NOTHING]
    return sorted(out, key=lambda one: one[0])


def its_own(body, ids):
    """Something it said, whoever asked for the words, or that a thought of its own wished for."""
    return body.get("kind") == "speech" or any(name in ids for name in (body.get("cause"), re.sub(r"-(feel|\d+(-again-\d+)?)$", "", body.get("id") or "")))


def not_meant(body):
    """Why it didn't end as meant, None where it did. One that gave way to a hand is told as done."""
    if body["status"] == "done" and body.get("why") != "hand" and body.get("began") is not False and not body.get("undone"):
        return None
    how = "never began" if body.get("began") is False else body["status"]
    return f"{body.get('kind') or '?'}, {how}: {body.get('why') or ('a step left out' if body.get('undone') else 'no why')}"


def sort(ends, asks):
    own = [body for body in ends if body["own"]]
    if any(map(not_meant, own)):
        return NOT_MEANT
    if own:
        return ASKED if asks else MEANT
    return OTHERS if ends else NONE


def count(found, told, since, until):
    ids = {name for _, name, _, _ in found}
    ends = [(at, {**body, "own": its_own(body, ids)}) for at, topic, body in told if topic == "act/progress" and body.get("status") in ENDS]
    lines = [at for at, topic, body in told if topic == "voice/line" and "?" in (body.get("text") or "")]
    when = [at for at, _ in ends]
    out, led = {kind: [0, 0, 0] for kind in KINDS}, collections.defaultdict(collections.Counter)
    of, others, whys = collections.Counter(), [0, 0], collections.defaultdict(lambda: [0, 0, 0])
    for n, (at, _, new, its) in enumerate(found):
        if not since <= at < until:
            continue
        if new != "own":
            others[0] += its is not None
            others[1] += bool(its)
            continue
        before = found[n - 1][0] if n else at - 60_000
        those = [body for _, body in ends[bisect.bisect_right(when, before):bisect.bisect_right(when, at)]]
        kind = sort(those, any(before < line <= at for line in lines))
        out[kind][0] += 1
        out[kind][1] += its is not None
        out[kind][2] += bool(its)
        led[kind].update(set(its or ()))
        for reason in {not_meant(body) for body in those if body["own"]} - {None}:
            whys[reason] = [a + b for a, b in zip(whys[reason], (1, its is not None, bool(its)))]
        if kind == MEANT:
            of["+".join(sorted({body.get("kind") or "?" for body in those if body["own"]}))] += 1
    return out, led, of, others, whys


def verdict(out):
    total = sum(its[0] for its in out.values())
    if not total or out[NONE][0] * 5 > total:
        return "NOTHING SAID: no end found for more than 1 in 5"
    if out[MEANT][1] < 20:
        return "TOO FEW"
    much, safe = out[MEANT][0] * 2 >= total, out[MEANT][2] * 5 <= out[MEANT][1]
    return ("WORTH IT" if much else "NOT HALF OF THEM") + " · " + ("SAFE" if safe else "NOT SAFE: look for each in the next thought")


def tell(out, led, of, others, whys):
    print("| begun by an end of its own | thoughts | whole | of these led to something | to what |\n|---|---:|---:|---:|---|")
    for kind in KINDS:
        print(f"| {kind} | " + " | ".join(map(str, out[kind])) + " | " + (" · ".join(f"{name} {n}" for name, n in led[kind].most_common()) or "–") + " |")
    print(f"| *all that something else began* | – | {others[0]} | {others[1]} | |")
    print("\nas meant, what had ended: " + (" · ".join(f"{name} {n}" for name, n in of.most_common()) or "–"))
    if whys:
        print("\n| not as meant, by why | thoughts | whole | of these led to something |\n|---|---:|---:|---:|")
        for reason, its in sorted(whys.items(), key=lambda one: -one[1][0]):
            print(f"| {reason} | " + " | ".join(map(str, its)) + " |")
    print("\n" + verdict(out))


def test():
    end = lambda at, name, status="done", kind="speech", **more: (at, "act/progress", {"id": name, "status": status, "kind": kind, **more})
    line = lambda at, text: (at, "voice/line", {"text": text})
    found = [[1000, "r-1", "first", []], [2000, "r-2", "own", []], [3000, "r-3", "own", ["a note"]], [4000, "r-4", "own", None], [5000, "r-5", "own", ["a move"]], [6000, "r-6", "own", []], [7000, "r-7", "event", ["a move"]], [8000, "r-8", "own", []], [9000, "r-9", "own", []]]
    told = [end(1500, "say-1"), end(1600, "attention-1", kind="move"), line(1500, "So it is."),                 # its words, done; and another part's turn beside them
            end(2500, "r-1-0", "stopped", "move"), end(2600, "say-2"),                                        # its own wish stopped, though its words were done
            end(3500, "attention-2", kind="move"),                                                            # another part's alone
            end(4500, "say-3"), line(4500, "Would you like that?"),                                           # it asked them something
            end(5500, "r-5-1-again-1", "started", "move"),                                                    # no end at all
            end(7500, "r-7-0", kind="light"),                                                                 # its own wish by the ask's id alone
            end(8500, "say-4", "stopped", began=False, why="others_talk"), end(8600, "say-5", "stopped", began=False, why="others_talk")]                                                       # words that never began
    out, led, of, others, whys = count(found, told, 0, 10_000)
    assert out == {NOT_MEANT: [2, 2, 1], ASKED: [1, 1, 1], MEANT: [2, 2, 0], OTHERS: [1, 0, 0], NONE: [1, 1, 0]}, out
    assert of == {"speech": 1, "light": 1} and whys == {"move, stopped: no why": [1, 1, 1], "speech, never began: others_talk": [1, 1, 0]} and others == [2, 1] and led[ASKED] == {"a move": 1}, (of, others, led)
    # An end is told to one thought alone: the first that begins behind it.
    assert count(found, [end(2000, "say-1"), end(2001, "say-2", "failed")], 1500, 3500)[0][MEANT][0] == 1
    # A dance without its light isn't as meant. And whose it is may stand in the cause.
    assert sort([{"status": "done", "undone": [1], "own": True}], False) == NOT_MEANT and its_own({"kind": "move", "id": "x", "cause": "r-1"}, {"r-1"}) and not its_own({"kind": "move", "id": "attention-9-1", "cause": "attention"}, {"r-1"})
    full = lambda meant, led, other, none=0: {NOT_MEANT: [0] * 3, ASKED: [0] * 3, MEANT: [meant, meant, led], OTHERS: [other, other, 0], NONE: [none, none, 0]}
    assert verdict(full(40, 8, 40)) == "WORTH IT · SAFE" and "NOT SAFE" in verdict(full(40, 9, 40)) and verdict(full(40, 1, 41)).startswith("NOT HALF") and verdict(full(19, 0, 0)) == "TOO FEW" and verdict(full(40, 0, 0, 11)).startswith("NOTHING")
    # The whole way, from the files.
    with tempfile.TemporaryDirectory() as folder:
        record, topics = pathlib.Path(folder, "day.1.jsonl"), pathlib.Path(folder, "bus.jsonl")
        rows = []
        for at, name, new, its in found:
            rows.append({"by": "stream", "what": "asked", "id": name, "at_ms": at, "facts": {"round": 1, "cause": "clock", "new": new}, "words": {"messages": [{"role": "user", "content": "x"}]}})
            acts = "".join(f"\n- {'note' if one == 'a note' else 'act'}: y" for one in its or ()) or "\n- none"
            rows.append({"by": "stream", "what": "answered", "id": name, "at_ms": at + 300, "facts": {"ended": "whole" if its is not None else "cut"}, "words": {"text": "the mood: happy\nactions:" + acts}})
        record.write_text("".join(json.dumps(row) + "\n" for row in rows))
        topics.write_text("".join(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in told))
        assert thoughts(folder) == found, thoughts(folder)
        assert count(thoughts(folder), bus([str(topics)]), 0, 10_000)[0] == out
    # A move that gave way to a hand is told as done, and wasn't as meant.
    assert not_meant({"status": "done", "why": "hand", "kind": "move"}) == "move, done: hand" and sort([{"status": "done", "why": "hand", "own": True}], False) == NOT_MEANT and not_meant({"status": "done", "why": "else"}) is None
    tell(out, led, of, others, whys)
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = argparse.ArgumentParser()
    given.add_argument("record")
    given.add_argument("--day", required=True)
    given.add_argument("--from", dest="since", required=True)
    given.add_argument("--to", required=True)
    given.add_argument("--bus", nargs="+", required=True)
    given = given.parse_args()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    tell(*count(thoughts(given.record), bus(given.bus), ms(given.since), ms(given.to)))


if __name__ == "__main__":
    main()
