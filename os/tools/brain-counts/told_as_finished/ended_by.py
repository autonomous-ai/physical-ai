#!/usr/bin/env python3
"""Which question ended a line behind a "not yet": the longer one as it's told, or the one asked afresh (651ccc1903)? And did they go on within two seconds? No model, no word printed.

    python3 -B ended_by.py --journal FILE [--journal …] BUS...      FILE: pai-mind's journal as finished.py; BUS as changed.py, of the same hours
    python3 -B ended_by.py --test

The journal has both asks with the time to their first word, and the mind's answer with its own time; the question whose word came at that time is the one that ended the line: the nearer one,
as the mind has a word within a millisecond of its coming in nine of ten (print 3797). Both within 2 ms of each other, or neither within 12 of it: not told apart. `behind a sound`: the ear had told an earlier pause of the line with the same words. `went on`: the same voice, or one nobody knows, begins its next line
with words within 2 s of the pause at which this one was ended. A line cut there and taken up later than that isn't seen.
Lines settled as for the lamp alone: in an office nearly all others are of a talk that goes on. `went on`, with a voice nobody knows on either side, stands apart.
Bars for the day on it (Quiet, #13122, 29 Dec): of the lines ended afresh at most one in ten goes on. `held back`: a later look whose own question had its word, "wait", over 1 s before the mind
said so, as the one asked afresh was still open. `occasions`: finished.py's, ten lines of one talk are one; under ten of them a row says nothing. A look that is slow by itself was so before: 85 over 2 s on 29 Dec, on a build without the second question."""
import argparse, collections, re
import changed, finished, ours_or_theirs

ASK = re.compile(r"pai-mind: an ask: whether they have finished(, afresh)?, .*?begun at (\d+) ms")
NEAR_MS, SAME_START_MS, SAME_WORD_MS, ALIKE_MS, GOES_ON_US = 2_500, 300, 12, 2, 2_000_000


def by_the_journal(told):
    """Of each line the yes that ended it: at which look, how long that took, and by which question."""
    asks, said, called = [], collections.defaultdict(list), set()
    for at, text in told:
        if found := ASK.search(text):
            asks.append((at, "afresh" if found[1] else "as told", int(found[2])))
        elif found := finished.SAID.search(text):
            said[found[1]].append((at, int(found[2]), found[3], int(found[4])))
        elif found := finished.CALLED.search(text):
            called.add(found[1])
    out, slow = {}, {"looks": 0, "slow": [], "held": []}
    for line, its in said.items():
        noes = 0
        for n, (at, quiet, word, took) in enumerate(its):
            if noes:
                slow["looks"] += 1
                slow["slow"] += [took] * (took > 2_000)
                # Those that went out as this look did: an ask's row is written once its answer is there.
                its_asks = [(kind, begun) for when, kind, begun in asks if abs((when - begun) - (at - took)) <= SAME_START_MS]
                own = [begun for kind, begun in its_asks if kind == "as told" and begun <= took]
                if word == "No" and own and any(kind == "afresh" for kind, _ in its_asks) and took - max(own) > 1_000:
                    slow["held"].append(took - max(own))
            if word == "Yes" and noes:
                near = {}
                for when, kind, begun in asks:
                    if abs(when - at) <= NEAR_MS and abs(begun - took) <= SAME_WORD_MS:
                        near[kind] = min(near.get(kind, SAME_WORD_MS), abs(begun - took))
                order = sorted(near, key=near.get)
                apart = len(order) == 1 or len(order) == 2 and near[order[1]] - near[order[0]] > ALIKE_MS
                out[line] = {"by": order[0] if apart else "not told apart", "noes": noes, "took": took, "at": at}
            elif word == "Yes":
                out[line] = {"by": "the first look", "noes": 0, "took": took, "at": at}
            noes += word == "No"
    return {line: one for line, one in out.items() if line in called}, slow


def with_the_bus(ended, told):
    told = sorted(told, key=lambda row: row[0])
    finals, sounds, last = {}, collections.Counter(), {}
    for at, topic, body in told:
        if topic != "hearing/line":
            continue
        if body.get("final"):
            finals.setdefault(body["line"], body)
        elif body.get("until_us") and not body.get("again"):
            letters = ours_or_theirs.letters(body.get("words"))
            before = last.get(body["line"])
            sounds[body["line"]] = sounds[body["line"]] + 1 if before and before[0] == letters and before[1] != body["until_us"] else 0 if not before or before[0] != letters else sounds[body["line"]]
            last[body["line"]] = (letters, body["until_us"])
    who = lambda body: (body.get("sound") or {}).get("voice")
    begun = sorted((body.get("start_us", 0), name) for name, body in finals.items() if body.get("words"))
    out = []
    for line, one in ended.items():
        if line not in finals or line not in last:
            continue
        until, mine = last[line][1], who(finals[line])
        after = next((name for start, name in begun if until < start <= until + GOES_ON_US and name != line and who(finals[name]) == mine), None)
        sure = after is not None and mine is not None
        out.append({**one, "sound": sounds[line] > 0, "went_on": sure, "somebody": after is not None and not sure or any(until < start <= until + GOES_ON_US and name != line and None in (mine, who(finals[name])) for start, name in begun)})
    return out


def tell(some, slow):
    out = ["| lines for the lamp, ended by | lines | occasions | the same voice went on within 2 s | somebody did, the voice not known |", "|---|---:|---:|---:|---:|"]
    for name, which in (("the first look", lambda one: one["by"] == "the first look"), ("a later look, the question as it's told", lambda one: one["by"] == "as told"),
                        ("**a later look, afresh, in one silence**", lambda one: one["by"] == "afresh" and not one["sound"]), ("**a later look, afresh, behind a sound**", lambda one: one["by"] == "afresh" and one["sound"]),
                        ("a later look, not told apart", lambda one: one["by"] == "not told apart")):
        its = [one for one in some if which(one)]
        on = sum(one["went_on"] for one in its)
        out.append(f"| {name} | {len(its)} | {finished.occasions([one['at'] for one in its], [one['at'] for one in some])} | {on} | {sum(one['somebody'] and not one['went_on'] for one in its)} |")
    return "\n".join(out + ["", f"later looks: {slow['looks']}, over 2 s {len(slow['slow'])}" + (f", {max(slow['slow'])} ms the longest" if slow["slow"] else "")
                             + f"; held back by the question asked afresh for over 1 s: {len(slow['held'])}" + (f", {max(slow['held'])} ms the longest" if slow["held"] else "")])


def test():
    base = 1_798_000_000_000
    ask = lambda ms, afresh, begun: (base + ms, f"x pai-mind: an ask: whether they have finished{', afresh' if afresh else ''}, told 9 bytes, functions 0, lines 3; 4 tokens; headers at 90 ms, begun at {begun} ms")
    said = lambda ms, line, quiet, word, took: (base + ms, f"x pai-call: line {line}, quiet for {quiet} ms, finished: {word} (asked, {took} ms), by the sound 96 of 100")
    journal = [ask(1000, False, 300), said(1001, "a", 400, "No", 301), ask(1400, False, 390), ask(1402, True, 331), said(1403, "a", 800, "Yes", 333),
               said(5000, "b", 400, "Yes", 300), said(9000, "c", 400, "No", 300), ask(9400, False, 300), ask(9400, True, 305), said(9402, "c", 800, "Yes", 303), said(12000, "d", 400, "No", 300), said(14600, "d", 3000, "No", 2500), ask(15352, False, 350), ask(17302, True, 2300), said(17310, "d", 5000, "No", 2310)]
    journal += [(base + 20_000, f"x pai-call: line {name} settled: called by Name after 3 ms (best hearing none)") for name in "abc"]
    ended, slow = by_the_journal(journal)
    assert {line: one["by"] for line, one in ended.items()} == {"a": "afresh", "b": "the first look", "c": "not told apart"} and slow == {"looks": 4, "slow": [2500, 2310], "held": [1960]}, (ended, slow)
    # Both words within 12 ms of the mind's: the nearer one ended it, where the other isn't as near.
    for told_, afresh, took, want in ((296, 305, 305, "afresh"), (305, 296, 305, "as told"), (300, 311, 301, "as told"), (304, 305, 305, "not told apart"), (280, 330, 305, "not told apart")):
        one, _ = by_the_journal([said(1000, "z", 400, "No", 300), ask(1500, False, told_), ask(1501, True, afresh), said(1502, "z", 900, "Yes", took), (base + 9_000, "x pai-call: line z settled: called by Name after 3 ms (best hearing none)")])
        assert one["z"]["by"] == want, (told_, afresh, took, one)
    line = lambda ms, name, words, until=None, start=0, **more: (base + ms, "hearing/line", {"line": name, "words": words, "start_us": start, **({"until_us": until} if until else {"final": True}), **more})
    bus = [line(900, "a", "Is it far?", 900_000), line(1200, "a", "Is it far?", 1_200_000), line(1500, "a", "Is it far?", sound={"voice": 4}), line(4600, "b", "From here", 4_600_000), line(5100, "b", "From here", sound={"voice": 4}),
           line(7000, "n", "to the sea.", start=6_000_000, sound={"voice": 4}), line(9100, "c", "Yes.", 8_600_000), line(9500, "c", "Yes.", sound={"voice": 4})]
    got = with_the_bus(ended, bus)
    assert [(one["by"], one["sound"], one["went_on"]) for one in got] == [("afresh", True, False), ("the first look", False, True), ("not told apart", False, False)], got
    text = tell(got, slow)
    assert "| **a later look, afresh, behind a sound** | 1 | 1 | 0 | 0 |" in text and "later looks: 4, over 2 s 2, 2500 ms the longest; held back by the question asked afresh for over 1 s: 1, 1960 ms" in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.journal or not args.runs:
        asks.error("a journal and the bus of the same hours")
    changed.WANTED = ("hearing/line",)
    ended, slow = by_the_journal(sorted(finished.rows(args.journal), key=lambda row: row[0]))
    some = with_the_bus(ended, [row for run in args.runs for row in changed.rows(run)])
    print(f"{len(ended)} lines the mind ended, {len(some)} of them on the bus of these hours\n")
    print(tell(some, slow))


if __name__ == "__main__":
    main()
