#!/usr/bin/env python3
"""Nobody is there, and the ear makes words out of the room's noise. As what are they told to the thinking? From the bus; no model, nothing is written.

    python3 -B told_as_people.py --day YYYY-MM-DD --from HH:MM[:SS] --to HH:MM[:SS] FILE_OR_FOLDER...
    python3 -B told_as_people.py --test

Read are `hearing/line`, `call/verdict` and `act/request`; printed are counts, no word and no id.

The thinking is told each line with whom it was said to, by `call/verdict`'s `said_to` (`stream.rs`, `addressed_to`): "said to somebody else" for `person`, "said on the phone", "they spoke to
themselves", … and "nobody spoke" for `nobody`, or "they said" for as long as no verdict names one. **All but the last two of these say that a person is there.** In the hour alone of 30 December
it asked for 116 notes for the day's page, 35 of them about people, with nobody in view (core-loop-m2, #13165).

- *Short:* under 0.7 s from the line's start to its end, Pipeline's first mark of noise. How loud it was isn't on this topic.
- **Decides, set before the run:** half or more of the lines with words in an hour with nobody there are told as a person's: then what is told is the cause to look at first, before the thinking.
  Under a tenth: it isn't, and the thinking makes them up from something else. Between: said as it is. Fewer than twenty lines: nothing."""
import argparse, collections, datetime, os, sys  # noqa: E401

import restless
from restless import ZONE, rows

restless.TOPICS = (*restless.TOPICS, "hearing/line")
PEOPLE, NOBODY, OPEN = ("person", "phone", "self", "pet"), ("nobody", "own", "radio"), "no verdict on it"


def count(found):
    """{(told as, short or longer): how many lines}, how many notes were asked for, and how many of these within 60 s behind a line told as a person's."""
    lines, to, called, notes = {}, {}, set(), []
    for at, topic, body in found:
        if topic == "hearing/line" and body.get("final") and body.get("words"):
            lines[body["line"]] = (at, (body.get("end_us") or 0) - (body.get("start_us") or 0) < 700_000)
        elif topic == "call/verdict":
            if body.get("said_to"):
                to[body["line"]] = body["said_to"]
            (called.add if body["called"]["open"] else called.discard)(body["line"])
        elif topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") == "note":
            notes.append(at)
    told = {line: "the lamp" if line in called else to.get(line, OPEN) for line in lines}
    persons = [lines[line][0] for line, one in told.items() if one in PEOPLE]
    return collections.Counter((told[line], short) for line, (_, short) in lines.items()), len(notes), sum(any(0 <= at - said < 60_000 for said in persons) for at in notes)


def show(found):
    sums, notes, behind = count(found)
    n = sum(sums.values())
    print("| told to the thinking as | short | longer | says that a person is there |\n|---|---:|---:|---|")
    for name in sorted({name for name, _ in sums}, key=lambda name: -(sums[name, True] + sums[name, False])):
        print(f"| {name} | {sums[name, True]} | {sums[name, False]} | {'yes' if name in PEOPLE or name == 'the lamp' else 'as long as none names one' if name == OPEN else 'no' if name in NOBODY else 'somebody spoke'} |")
    people = sum(sums[name, short] for name in PEOPLE for short in (True, False))
    print(f"\n- {n} lines with words, **{people} told as a person's, said to somebody else than the lamp**")
    print(f"- {notes} notes asked for, {behind} within 60 s behind such a line")
    if n < 20:
        return print("- fewer than twenty lines: nothing")
    return print("- " + ("**half or more: what is told is the cause to look at first**" if 2 * people >= n else "under a tenth: the thinking has them from something else" if 10 * people < n else "between a tenth and half: said as it is"))


def test():
    line = lambda at, name, ms, words="x": (at, "hearing/line", {"line": name, "final": True, "words": words, "start_us": 0, "end_us": ms * 1000})
    said = lambda at, name, to, open_=False: (at, "call/verdict", {"line": name, "said_to": to, "called": {"open": open_}})
    note = lambda at, of="thought": (at, "act/request", {"from": of, "action": {"kind": "note"}})
    found = [line(0, "a", 500), said(1, "a", "person"), line(10, "b", 900), said(11, "b", "nobody"), line(20, "c", 300, None), line(30, "d", 200), line(40, "e", 200), said(41, "e", "person"), said(42, "e", "nobody"),
             line(50, "f", 200), said(51, "f", None, True), note(60_000), note(60_001), note(1_000, "talk")]
    sums, notes, behind = count(found)
    assert sums == {("person", True): 1, ("nobody", False): 1, (OPEN, True): 1, ("nobody", True): 1, ("the lamp", True): 1}, sums
    assert (notes, behind) == (2, 0), (notes, behind)
    assert count([*found, note(59_999)])[2] == 1
    show(found)
    show([one for n in range(20) for one in (line(n, f"p{n}", 100), said(n, f"p{n}", "person"))])
    print("OK")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000)
    return show(sorted((row for file in files for row in rows(file) if ms(given.begin) <= row[0] < ms(given.to)), key=lambda row: row[0]))


if __name__ == "__main__":
    main()
