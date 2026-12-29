#!/usr/bin/env python3
"""A list that plays one request in two halves, with a breath between: which lines ended in that breath, and what ended them? Counts and moments, no word.

    python3 -B -I cut_in_two.py --journal FILE... --bus BUS...      FILE as finished.py: pai-mind's journal of the list; BUS as changed.py: its folder
    python3 -B -I cut_in_two.py --test

A line is cut in two if another begins within 7 s behind its last word (`--within`), whoever says it. The reader's last word lies up to a second before their last
sound, and it notes a line's beginning late: a breath of 2.5 s showed as 3.1 to 3.9 s, and at 4 s the longest were left out (29 Dec, 21:04). What ended the first half, by the journal:
  the first look           the judge said "done" the first time it was asked
  a later look, as told    it had said "not yet" before, and the question as it always was said "done"
  a later look, afresh     the same, and the question asked once more from the start said it (`651ccc1903`)
  said for somebody else   no "done" at all: the line was held to be for somebody else, and ended by its silence
  no word of the judge's   it was never asked
Set for the twenty beginnings (29 Dec, 11:52): cut behind at least one "not yet" in at most 3, else `651ccc1903` comes out."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, ended_by, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WITHIN_S = 7.0
NAMES = {"the first look": "the first look", "as told": "a later look, as told", "afresh": "a later look, afresh", "not told apart": "a later look, not told apart"}


def judged(journal):
    """Of every line the judge was asked of: what ended it, and how many "not yet" stood before."""
    noes, seen = collections.Counter(), set()
    called = [f"x pai-call: line {found[1]} settled: called by Name after 0 ms" for _, text in journal if (found := finished.SAID.search(text))]
    ended, _ = ended_by.by_the_journal(journal + [(0, text) for text in called])
    for _, text in journal:
        if found := finished.SAID.search(text):
            seen.add(found[1])
            noes[found[1]] += found[3] == "No"
    for line in seen - ended.keys():
        ended[line] = {"by": "for somebody else", "noes": noes[line]}
    return ended


def lay_out(journal, bus, within_s=WITHIN_S):
    ended, finals, last, opened, sounded = judged(journal), {}, {}, set(), {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "call/verdict":
            if (body.get("called") or {}).get("open"):
                opened.add(name)
        elif body.get("final") and body.get("words"):
            finals.setdefault(name, (at, body))
        elif body.get("until_us") and body.get("words"):
            last[name] = body["until_us"]
            sounded[name] = (body.get("sound") or {}).get("finished", sounded.get(name))
    begun = sorted((body.get("start_us", 0), name) for name, (_, body) in finals.items())
    out = []
    for name, (at, body) in finals.items():
        if name not in last:
            continue
        after = next((start - last[name] for start, other in begun if last[name] < start <= last[name] + within_s * 1e6 and other != name), None)
        one = ended.get(name, {"by": "nobody", "noes": 0})
        out.append({"at": at, "by": one["by"], "noes": one["noes"], "gap": after, "sure": (body.get("sound") or {}).get("finished", sounded.get(name)), "called": name in opened})
    return out


def tell(some):
    cut = [one for one in some if one["gap"] is not None]
    behind = [one for one in cut if one["noes"] and one["by"] not in ("for somebody else", "nobody")]
    kinds = {**NAMES, "for somebody else": 'said for somebody else', "nobody": "no word of the judge's"}
    out = [f"{len(some)} lines, {len(cut)} with another close behind them; ended by a \"done\" behind at least one \"not yet\": {len(behind)}", "",
           "| what ended the first half | lines | cut in two | of them for the lamp | sounded finished, 50 and more |", "|---|---:|---:|---:|---:|"]
    for by, kind in kinds.items():
        its = [one for one in cut if one["by"] == by]
        out.append(f"| {kind} | {sum(one['by'] == by for one in some)} | {len(its)} | {sum(one['called'] for one in its)} | {sum((one['sure'] or 0) >= 50 for one in its)} |")
    out += ["", "| over at | the next begins behind its last word | what ended it | \"not yet\" before | by the sound | for the lamp |", "|---|---:|---|---:|---:|---|"]
    for one in cut:
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
        out.append(f"| {clock} | {one['gap'] / 1e6:.1f} s | {kinds[one['by']]} | {one['noes']} | {'-' if one['sure'] is None else one['sure']} | {'yes' if one['called'] else 'no'} |")
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    ask = lambda ms, afresh, begun: (base + ms, f"x pai-mind: an ask: whether they have finished{', afresh' if afresh else ''}, told 9 bytes, functions 0, lines 3; 4 tokens; headers at 100 ms, begun at {begun} ms")
    said = lambda ms, line, quiet, word, took: (base + ms, f"x pai-call: line {line}, quiet for {quiet} ms, finished: {word} (asked, {took} ms)")
    journal = [ask(300, False, 300), said(301, "a", 300, "No", 300), ask(700, True, 390), said(701, "a", 700, "Yes", 391),
               ask(5000, False, 300), said(5001, "c", 300, "Yes", 300), ask(9000, False, 300), said(9001, "e", 300, "No", 300), ask(15000, False, 300), said(15001, "g", 300, "Yes", 300)]
    line = lambda ms, name, start, until=None, **more: (base + ms, "hearing/line", {"line": name, "words": "secret", "start_us": start, **({"until_us": until} if until else {"final": True}), **more})
    bus = [line(1, "a", 1_000_000, 2_000_000), line(2, "a", 1_000_000, sound={"finished": 60}), line(3, "b", 4_500_000), (base + 4, "call/verdict", {"line": "a", "called": {"open": True}}),
           line(5, "c", 10_000_000, 11_000_000), line(6, "c", 10_000_000), line(7, "d", 13_500_000), line(8, "e", 20_000_000, 21_000_000), line(9, "e", 20_000_000), line(10, "f", 23_000_000),
           line(11, "g", 30_000_000, 31_000_000), line(12, "g", 30_000_000), line(13, "h", 35_500_000)]
    assert [one['gap'] for one in lay_out(journal, bus)][-1] == 4_500_000
    some = lay_out(journal, bus, 4)
    got = [(one["by"], one["noes"], one["gap"], one["called"]) for one in some]
    assert got == [("afresh", 1, 2_500_000, True), ("the first look", 0, 2_500_000, False), ("for somebody else", 1, 2_000_000, False), ("the first look", 0, None, False)], got
    text = tell(some)
    assert "4 lines, 3 with another" in text and '"not yet": 1' in text and "| a later look, afresh | 1 | 1 | 1 | 1 |" in text and "| the first look | 2 | 1 | 0 | 0 |" in text and "secret" not in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--journal", nargs="+", default=[])
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--within", type=float, default=WITHIN_S)
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.journal or not args.bus:
        asks.error("a journal and the bus of the same list")
    changed.WANTED = ("hearing/line", "call/verdict")
    print(tell(lay_out(sorted(finished.rows(args.journal), key=lambda row: row[0]), [row for run in args.bus for row in changed.rows(run)], args.within)))


if __name__ == "__main__":
    main()
