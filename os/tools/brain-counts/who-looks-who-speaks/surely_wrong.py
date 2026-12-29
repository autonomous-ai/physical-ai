#!/usr/bin/env python3
"""Where the world says whose words a line was: how often was that surely the wrong one? (Stage's ruling on #13165, 8192448988: beside "known in time" stands "it never names a wrong one".)
Nobody wrote down who spoke, so this can't say how often it was right. It counts only what can't be true, whoever spoke. From the bus's record; no model, nothing written, counts alone.

    python3 -B surely_wrong.py --from 08:02 [--to 14:53] [--day YYYY-MM-DD] FILE...
    python3 -B surely_wrong.py --test

FILE and topics as in `lost_where.py`. Of all lines with words, whomever they were for, on which a face was ever told:
- **the lamp's own voice**: `pai-mind` settled the line as the lamp's (`own`), and a face stands beside it at the end. Nobody in view said that.
- **two in one line**: the face told while it was said, or first, wasn't the one at the end. One of the two was wrong, and a program that went by the first has gone by it. The same person under another id,
  or under a number the world joined later, is one (`three_models.py`, `who`).
- **taken back**: a face was told, and at the end none. It may have been right; it stands apart and counts for nothing.

**Bar, from before any run:** the first two together on at most 1 in 10 of the lines on which a face was told; under twenty such lines nothing is said. **It can show that the row is missed and never that it is
held:** a wrong name that nothing contradicts isn't seen."""
import argparse
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost_where
import three_models as day_of

ENOUGH, APART_MS, OCCASIONS = 20, 60_000, 10


def faces_told(names, since, until):
    """{line: [(ms, the id of the face said to say it, or None)]} from `signals.line`, each change once."""
    return lost_where.while_said(names, since, until, lambda line: line.get("face") if line.get("seen_by") == "face" else None)


def occasions(times):
    """How many separate times these are, a new one where none had come for a minute (the PM, 8202193815 on #13165)."""
    times = sorted(times)
    return sum(not n or at - times[n - 1] > APART_MS for n, at in enumerate(times))


def count(rows, told):
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    worded, own, entries, day = {}, {}, {}, day_of.Day(rows)
    for at, topic, body in rows:
        if topic == day_of.LINE and body.get("final") and body.get("words"):
            worded.setdefault(body["line"], at)
        elif topic == day_of.VERDICT and body.get("settled", True):
            own[body["line"]] = body.get("said_to") == "own"
        elif topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                face = how[1] if how[0] == "face" else None
                if not entries.get(name) or entries[name][-1][1] != face:
                    entries.setdefault(name, []).append((at, face))
    found = {"named": 0, "own": 0, "two": 0, "back": 0}
    named, wrong = [], []
    for name, said_at in worded.items():
        every = [(at, face and day.who(face, at)) for at, face in [*told.get(name, ()), *entries.get(name, ())]]
        faces = {face for _, face in every if face}
        if not faces:
            continue
        # The entry in `happened` is the last word, where there is one.
        last = (entries.get(name) or told.get(name))[-1]
        last = last[1] and day.who(last[1], last[0])
        found["named"] += 1
        named.append(said_at)
        kind = "own" if own.get(name) and last else "two" if len(faces) > 1 else "back" if not last else None
        if kind:
            found[kind] += 1
        if kind in ("own", "two"):
            wrong.append(said_at)
    return {**found, "occasions": occasions(named), "wrong on": occasions(wrong)}


def show(found):
    wrong = found["own"] + found["two"]
    print(f"""| of the lines on which a face was told | {found['named']} |
|---|---:|
| the lamp's own voice, and a face beside it at the end | {found['own']} |
| one face first and another at the end | {found['two']} |
| **surely wrong once** | **{wrong}** |
| … on how many occasions, a minute apart; of | {found['wrong on']}; {found['occasions']} |
| told and taken back, may have been right | {found['back']} |

""" + ("too few to say anything" if found["named"] < ENOUGH or found["occasions"] < OCCASIONS else "missed" if wrong * 10 > found["named"] else "not missed by what can be seen here; whether the names are right it doesn't say"))


def test():
    say = lambda **said: {"people": [{"track": "t1", "face": {"n": 1, "ids": ["f1", "f1b"]}}, {"track": "t2", "face": {"n": 2, "ids": ["f2"]}}], "said": said}
    rows = [(1, day_of.VERDICT, {"line": "x", "at_us": 1000}), (2, day_of.WORLD, say())]
    for n in range(1, 7):
        rows += [(10 * n, day_of.LINE, {"line": f"l{n}", "final": True, "words": "x", "start_us": 5}), (10 * n + 1, day_of.VERDICT, {"line": f"l{n}", "at_us": (10 * n + 1) * 1000, "said_to": "own" if n in (2, 6) else "lamp"})]
    end = ("face", "face 1")
    rows.append((90, day_of.WORLD, say(l1=end, l2=end, l3=end, l4=(None, None), l5=end, l6=(None, None))))
    rows.append((91, day_of.LINE, {"line": "l7", "final": True, "start_us": 5}))      # no words: not one of them
    # Right all along under two ids of one person · the lamp's own · another first · taken back · told at the end alone · its own, and no face at all.
    told = {"l1": [(8, None), (9, "f1b")], "l3": [(28, "f2"), (29, "f1")], "l4": [(39, "f1")], "l7": [(70, "f2")]}
    found = count(sorted(rows, key=lambda row: row[0]), told)
    assert found == {"named": 5, "own": 1, "two": 1, "back": 1, "occasions": 1, "wrong on": 1}, found
    assert [occasions(at) for at in ([], [0, 60_000, 120_000], [120_001, 0, 60_000])] == [0, 1, 2]
    show(found)
    show({"named": 20, "own": 1, "two": 1, "back": 0, "occasions": 12, "wrong on": 2})
    show({"named": 20, "own": 1, "two": 2, "back": 0, "occasions": 12, "wrong on": 2})
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    show(count(rows, faces_told(asked.files, since, until)))


if __name__ == "__main__":
    main()
