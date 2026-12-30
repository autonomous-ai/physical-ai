#!/usr/bin/env python3
"""Does it help to tell the question when the words were said? `rest.md` says "Somebody says now", as if they came behind the cut answer. They were said into it, and it fell silent for them: a fact,
no wider word (#13297; "wider" did harm, print 4588). "Okay. Sounds good." and "Going." over a short answer are taken for a no today (print 4599).

    URL=… KEY=… MODEL=… AT_ONCE=4 python3 -B -I said_into_it.py        1,360 short questions (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I said_into_it.py --test                                 no model

The lines: the 168 of `over_a_short_answer.py` and the 172 of `agreeing.py`, each taken as said into the answer; each asked today's way and with the fact, thinking and for the quick word.

**Bars, before any call,** for each of the two ways by itself, and both have to hold:
 - who agrees or says go on, 120 over a short answer and 26 over a longer one: at least 10 more go on than today, and "Okay. Sounds good." is a no in at most 3 of its 24
 - who agrees and is through, 48 and 26: at most 2 more go on than today
 - who wants none of it, 44: at most 2 more than today · who wants the rest, 76: at most 2 fewer than today
A line without an answer counts against holding."""
import concurrent.futures, os, pathlib, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import agreeing, over_a_short_answer as short

NOW = "Somebody says now: {words}"
INTO = "While it was speaking somebody said this, and it fell silent to listen: {words}"
SOUNDS = "Okay. Sounds good."


def lines():
    return [{**line, "short": True} for line in short.lines()] + [{**line, "short": False} for line in agreeing.lines()]


def ways():
    today = agreeing.questions()[0]
    assert today.count(NOW) == 1, "rest.md has other words than those counted here"
    return today, today.replace(NOW, INTO)


def told(rows):
    """[(name, goes on today, with the fact, of, held)] of rows (line, today's word, the word with the fact)."""
    out = []
    for kind, name in (("goes on", "agrees or says go on: goes on"), ("through", "agrees and is through: goes on all the same"), ("none", "wants none of it: goes on all the same"), ("wants", "wants the rest: goes on")):
        mine = [row[1:] for row in rows if row[0]["kind"] == kind]
        yes = [sum(pair[at] == "yes" for pair in mine) for at in (0, 1)]
        gone = [sum(pair[at] == "" for pair in mine) for at in (0, 1)]
        held = yes[1] >= yes[0] + gone[0] + 10 if kind == "goes on" else yes[1] >= yes[0] + gone[0] - 2 if kind == "wants" else yes[1] + gone[1] <= yes[0] + 2
        out.append((name, *yes, len(mine), held))
    nos = [sum(row[at] != "yes" for row in rows if row[0]["short"] and row[0]["words"] == SOUNDS) for at in (1, 2)]
    return out + [(f"{SOUNDS} over a short answer: no, or no answer", *nos, 24, nos[1] <= 3)]


def verdict(rows):
    if sum(word == "" for row in rows for word in row[1:]) > len(rows) // 10:
        return "NO VERDICT, too many answers are missing"
    missed = [name for name, *_, held in told(rows) if not held]
    return "MISSED: " + "; ".join(missed) if missed else "HOLDS"


def test():
    asked = lines()
    assert len(asked) == 340 and [sum(line["kind"] == kind for line in asked) for kind in ("goes on", "through", "none", "wants")] == [146, 74, 44, 76]
    assert sum(line["short"] and line["words"] == SOUNDS for line in asked) == 24 and "{" not in agreeing.filled(ways()[1], asked[0])
    right = {"goes on": "yes", "through": "no", "none": "no", "wants": "yes"}

    def rows(today, fact):
        seen, out = {}, []
        for line in asked:
            n = seen[line["kind"]] = seen.get(line["kind"], 0) + 1
            out.append((line, *(some[line["kind"]][1] if line["kind"] in some and n <= some[line["kind"]][0] else right[line["kind"]] for some in (today, fact))))
        return out

    fault = {"goes on": (30, "no")}
    assert verdict(rows(fault, {})) == "HOLDS"
    # Changes nothing, does harm to one of the others, or is silent: never held.
    for today, fact in ((fault, fault), ({}, {}), (fault, {"through": (3, "yes")}), (fault, {"none": (3, "yes")}), (fault, {"wants": (3, "no")}), (fault, {"through": (3, "")}), (fault, {"goes on": (146, "")})):
        assert verdict(rows(today, fact)) != "HOLDS", (today, fact)
    assert verdict([(line, "", "") for line in asked]).startswith("NO VERDICT")
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    asked, began = lines(), time.monotonic()
    quicker = lambda text, quick: text.removesuffix(agreeing.ONE_WORD) + agreeing.SAYS_FIRST if quick else text
    jobs = [(agreeing.filled(quicker(way, quick), line), quick) for quick in (True, False) for line in asked for way in ways()]
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("AT_ONCE") or 1)) as pool:
        said = list(pool.map(lambda job: agreeing.ask(*job), jobs))
    half, verdicts = 2 * len(asked), []
    for name, words in (("the quick word", said[:half]), ("thinking", said[half:])):
        rows = list(zip(asked, words[::2], words[1::2]))
        verdicts.append(verdict(rows))
        print(f"\n{name}: {verdicts[-1]}\n| | today | with the fact | of | held |\n|---|---:|---:|---:|---|")
        for what, today, fact, of, held in told(rows):
            print(f"| {what} | {today} | {fact} | {of} | {'yes' if held else 'no'} |")
        for said_now in dict.fromkeys(line["words"] for line in asked if line["short"]):
            mine = [row for row in rows if row[0]["short"] and row[0]["words"] == said_now]
            print(f"  over a short answer, {said_now!r}: a no today {sum(row[1] == 'no' for row in mine)}, with the fact {sum(row[2] == 'no' for row in mine)}, of {len(mine)}")
        for line, today, fact in rows:
            if today != fact and not line["short"]:
                print(f"  {line['kind']}: {line['words']!r}: today {today or '-'}, with the fact {fact or '-'}")
    print("\nBOTH HOLD" if verdicts == ["HOLDS"] * 2 else "\nMISSED, or no verdict: see above")
    return print(f"{len(jobs)} questions in {time.monotonic() - began:.0f} s")


if __name__ == "__main__":
    main()
