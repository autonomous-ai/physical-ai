#!/usr/bin/env python3
"""The same soft calls on two builds: is one lost or cut in the middle that the other had whole (the ear of 30 Dec, bar of the laptop team, 8213458447)?

    python3 -B -I soft_calls.py BEFORE AFTER        two plays of one list, each a folder with cases.jsonl and the bus; no model, no word printed
    python3 -B -I soft_calls.py ONE                 one play by itself
    python3 -B -I soft_calls.py --test

Topics: hearing/line, call/verdict. A case's lines are those that sound while its words are played, by the ear's own beginning and the time its words last grew; the ear's clock is laid over the record's by the line that was told soonest.
  lost     no line at all, or none with a word of it
  cut      its words stand in more than one line; or a line that holds some was over 0.3 s and more before the played words were. By the first a cut near the end is known too: a line's last words
           are told up to a second after it was over, so by the time alone such a line looks as if it had heard to the end
  in part  one line with less, and it isn't known whether it was cut near the end or read badly: in no bar, so look at it beside "whole"
  whole    one line holds nine in ten of its words, in their order
  words    how many of those played stand in the lines of the case
  taken    a settled verdict on one of them says it's for the lamp
  after    from the last played word to that verdict. No bar on it here
The bar, set before tonight's play and not by me: AFTER has no more lost, and no more cut, than BEFORE. Beside it each call that only one of the two had whole, both ways: fifteen calls are few, and one more or less can be chance."""
import collections, os, statistics, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "told_as_finished"))
import changed, second_lines, why_it_took_them

TOPICS = ("hearing/line", "call/verdict")
plain = second_lines.plain


def judged(cases, bus):
    lines = {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if not name:
            continue
        one = lines.setdefault(name, {"start": None, "opened": at, "grew": at, "over": None, "words": "", "taken": None})
        if topic == "hearing/line":
            one["start"] = body.get("start_us", 0) / 1000 if one["start"] is None else one["start"]
            words = body.get("words") or ""
            if len(plain(words)) > len(plain(one["words"])):
                one["grew"] = at
            if body.get("final") and one["over"] is None:
                one["over"] = at
            # The last words count, also those of the second reading; one that found none takes them away.
            if words or body.get("again") == "none":
                one["words"] = words
        elif body.get("settled") and (body.get("called") or {}).get("open") and one["taken"] is None:
            one["taken"] = at
    heard = [one for one in lines.values() if one["start"] is not None]
    lag = min((one["opened"] - one["start"] for one in heard), default=0)
    out = []
    for parts in cases:
        begins, ends = parts[0]["from"], parts[-1]["to"]
        said = [word for part in parts for word in plain(part["words"])]
        its = sorted((one for one in heard if one["start"] + lag < ends and (one["over"] or one["grew"]) > begins + 200), key=lambda one: one["start"])
        read = [plain(one["words"]) for one in its]
        found = [second_lines.stands_in(words, said) for words in read]
        together = second_lines.stands_in([word for words in read for word in words], said)
        whole = any(n >= .9 * len(said) for n in found)
        # What one line lacks stands in another.
        parted = together > max(found, default=0)
        early = parted or any(n and one["over"] is not None and one["over"] < ends - 300 and n < .9 * len(said) for n, one in zip(found, its))
        took = [one["taken"] for one in its if one["taken"]]
        out.append({"how": "lost" if not any(found) else "whole" if whole else "cut" if early else "in part", "words": together, "of": len(said), "lines": len(its), "taken": bool(took), "after": (min(took) - ends) / 1000 if took else None})
    return out


def report(plays, out=print):
    names = [name for name, _ in plays]
    out("| | " + " | ".join(names) + " |\n|---|" + "---:|" * len(names))
    count = lambda rows, how: sum(row["how"] == how for row in rows)
    for how, tell in (("whole", "whole in one line"), ("cut", "**cut in the middle**"), ("lost", "**lost**"), ("in part", "in one line, with words missing")):
        out(f"| {tell} | " + " | ".join(f"{count(rows, how)} of {len(rows)}" for _, rows in plays) + " |")
    out("| of their words, read | " + " | ".join(f"{sum(row['words'] for row in rows)} of {sum(row['of'] for row in rows)}" for _, rows in plays) + " |")
    out("| taken as said to it | " + " | ".join(str(sum(row["taken"] for row in rows)) for _, rows in plays) + " |")
    out("| … after the last word, the middle | " + " | ".join(f"{statistics.median(late):.1f} s" if (late := [row["after"] for row in rows if row["after"] is not None]) else "" for _, rows in plays) + " |")
    if len(plays) == 2:
        (_, before), (_, after) = plays
        if len(before) != len(after):
            return out(f"\n**Not held against each other: {len(before)} calls in the one, {len(after)} in the other.**")
        rows = [(n, a, b) for n, (a, b) in enumerate(zip(before, after), 1) if a["how"] != b["how"]]
        out("\n" + ("\n".join(["| call | before | after |", "|---:|---|---|"] + [f"| {n} | {a['how']}, {a['words']} of {a['of']} | {b['how']}, {b['words']} of {b['of']} |" for n, a, b in rows]) if rows else "each call ended the same way in both"))
        held = count(after, "lost") <= count(before, "lost") and count(after, "cut") <= count(before, "cut")
        out(f"\nno more lost and no more cut than before: **{'held' if held else 'MISSED'}**")


def test():
    line = lambda at, name, start, words=None, final=False, again=None: (at, "hearing/line", {"line": name, "start_us": start * 1000, "words": words, "final": final, "again": again})
    taken = lambda at, name: (at, "call/verdict", {"line": name, "settled": True, "called": {"open": True}})
    cases = [[{"from": n * 20_000, "to": n * 20_000 + 3_000, "words": "Hey Lamp, what is the capital of Peru?"}] for n in range(1, 6)]
    bus = [line(20_300, "a", 0, None), line(23_900, "a", 0, "Hey Lamp, what is the capital of Peru?", True), taken(24_500, "a"),           # whole
           line(40_300, "b", 20_000), line(41_900, "b", 20_000, "Hey Lamp, what is", True), line(42_000, "c", 21_700), line(43_900, "c", 21_700, "the capital of Peru?", True), taken(42_500, "b"),   # cut
           line(80_300, "d", 60_000), line(83_900, "d", 60_000, "Hey Lamp, the capital?", True),                                          # in part
           line(100_300, "e", 80_000), line(103_900, "e", 80_000, "Uh", True)]                                                          # lost; the third made no line at all
    # Cut a second before its end: the line's last words come once the call is over, and the rest is a line of its own.
    near = judged(cases[:1], [line(20_300, "a", 0), line(22_900, "a", 0, "Hey Lamp, what is the", True), line(22_500, "b", 2_200), line(24_000, "b", 2_200, "capital of Peru?", True)])
    assert near[0]["how"] == "cut" and near[0]["words"] == 8, near
    found = judged(cases, bus)
    assert [row["how"] for row in found] == ["whole", "cut", "lost", "in part", "lost"], found
    assert found[0]["after"] == 1.5 and found[1]["words"] == 8 and found[1]["taken"] and not found[3]["taken"], found
    said = []
    report([("before", found[:1] + found[2:]), ("after", found[1:])], said.append)
    text = "\n".join(said)
    assert "MISSED" in text and "| 1 | whole, 8 of 8 | cut, 8 of 8 |" in text and "Peru" not in text, text
    said.clear()
    report([("before", found), ("after", found)], said.append)
    assert "**held**" in said[-1] and "same way in both" in said[-2]
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    changed.WANTED, plays = TOPICS, []
    for name in sys.argv[1:]:
        path = next((os.path.join(name, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(name, one))), None)
        if path is None:
            sys.exit(f"{os.path.basename(name.rstrip('/'))}: no cases.jsonl in it")
        bus = list(why_it_took_them.rows([name]))
        missing = [topic for topic in TOPICS if not any(row[1] == topic for row in bus)]
        cases = second_lines.cases_of(path)
        if missing or not cases or not all(part.get("words") for case in cases for part in case):
            sys.exit(f"{os.path.basename(name.rstrip('/'))}: nothing is counted, for want of {', '.join(missing) or 'the played words in cases.jsonl'}")
        plays.append((os.path.basename(name.rstrip("/")), judged(cases, bus)))
    report(plays)


if __name__ == "__main__":
    main()
