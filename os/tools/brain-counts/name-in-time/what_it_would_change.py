#!/usr/bin/env python3
"""The name's piece is read by the room's own reader in a talk as well (`ab3b2d99e7`, #13270). A line whose piece says "Lamp" and whose words don't is a call then, and no model is asked. For how many lines of a day could that change anything, and were they the lamp's or somebody else's (Hearing, 31 December)?

    python3 -B -I what_it_would_change.py [--from HH:MM --to HH:MM] BUS ...      no model, no word printed
    python3 -B -I what_it_would_change.py --test

Topics: hearing/line name/heard world/state call/verdict. Counted are the lines that `named_too_late.py` counts as opening with something like the name, its first sign within 0.5 s of their begin, as a talk was open, with no "lamp" in the words: only those get a piece that they hadn't, and only there it decides.
By the settled verdict: taken for the lamp's already, and nothing changes; or for somebody else's, and it would be a call *if* the piece says "Lamp". That is the most it can be: with no talk open the piece said so in 0 of 79 such lines of 30 December.
On a day of people the second kind is what it may cost, as next to all of those were rightly somebody else's; in lists played to the lamp it is what may be won.
Bar, set before any run: ten of them a day and fewer, and the cost is small whatever the made lines say. More, and it hangs on ten's count of names like it."""
import argparse, bisect, collections, datetime, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import named_too_late as near
from named_too_late import ZONE, changed, why_it_took_them

TOPICS = (*near.TOPICS, "call/verdict")


def judged(bus):
    """For each line that would get a piece: how sure the ear for the name was, and how the line was judged."""
    verdicts = {body["line"]: body for _, topic, body in bus if topic == "call/verdict" and body.get("line") and body.get("settled")}
    whose = collections.defaultdict(list)
    for row in bus:
        if row[1] == "hearing/line":
            whose[row[2]["line"]].append(row)
    beside = [row for row in bus if row[1] in ("name/heard", "world/state")]
    when, out = [row[0] for row in beside], []
    for name, its in whose.items():
        if name not in verdicts and not its[-1][2].get("final"):
            continue
        end, begin = its[-1][0], its[0][0]
        some = beside[bisect.bisect_left(when, begin - 20_000):bisect.bisect_right(when, end)]
        for line in near.lines(sorted(some + its, key=lambda row: row[0])):
            if line["talk"] and line["behind"] <= 0.5 and not line["lamp"]:
                verdict = verdicts.get(name)
                how = "no verdict" if verdict is None else "the lamp's already" if (verdict.get("called") or {}).get("open") else "somebody else's"
                out.append((line["sure"], how, line["named"] is not None))
    return out


def report(rows, out=print):
    kinds = ("the lamp's already", "somebody else's", "no verdict")
    out("| the ear for the name | lines | " + " | ".join(kinds) + " | had `named` as it was |\n|---|---:|---:|---:|---:|---:|")
    for name, sure in (("sure", True), ("not sure", False)):
        its = [row for row in rows if row[0] == sure]
        out(f"| {name} | {len(its)} | " + " | ".join(str(sum(row[1] == kind for row in its)) for kind in kinds) + f" | {sum(row[2] for row in its)} |")
    could = sum(row[1] == "somebody else's" for row in rows)
    out(f"\n**could become a call, at most: {could}: " + ("small whatever the made lines say" if could <= 10 else "it hangs on the count of names like it") + "**")


def test():
    bus = []
    for n, (words, opens, talk) in enumerate((("a secret", True, True), ("a secret", False, True), ("the lamp", False, True), ("a secret", False, False))):
        at, us, line = 100_000 * (n + 1), 1_000_000 * 100 * (n + 1), f"l{n}"
        bus += [(at, "world/state", {"conversation_open": talk}), (at + 10, "hearing/line", {"line": line, "start_us": us}), (at + 400, "name/heard", {"hearing": us + 300_000, "score": 0.7}), (at + 2_000, "hearing/line", {"line": line, "start_us": us, "words": words, "final": True}), (at + 2_100, "call/verdict", {"line": line, "settled": True, "called": {"open": opens}})]
    rows, said = judged(bus), []
    assert rows == [(False, "the lamp's already", False), (False, "somebody else's", False)], rows
    report(rows, said.append)
    assert said[2] == "| not sure | 2 | 1 | 1 | 0 | 0 |" and "at most: 1: small" in said[3] and "secret" not in "".join(said), said
    report(rows * 11, said.append)
    assert "at most: 11: it hangs" in said[-1]
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED = TOPICS
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    every = []
    for name in given.bus:
        every += judged(sorted((row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)), key=lambda row: row[0]))
    print(f"{len(given.bus)} records")
    report(every)


if __name__ == "__main__":
    main()
