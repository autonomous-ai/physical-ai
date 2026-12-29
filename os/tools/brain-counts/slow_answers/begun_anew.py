#!/usr/bin/env python3
"""An answer begun at a pause and begun anew, as the better reading asks something else: could the new one have begun sooner? No model, no word anybody said.

    python3 -B begun_anew.py --journal FILE... RUN        RUN and FILE as slow.py reads them; the journal is `pai-mind`'s
    python3 -B begun_anew.py --test

For each such line (`thrown away: other_words`): when the words it was answered by were first on the bus (`hearing/line`), and when the mind asked anew. That is the time in
its row "the same request" before the moment the journal says the old one is thrown away. Between the two nothing new was known: that much sooner it could have begun.
The bar, set on 29 December before the first run: 0.3 s or more in at least a quarter of them, and of ten at the least, or nothing is built."""
import argparse
import gzip
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow
import waited_for

SOON_MS, FEW = 300, 10
SAME_MS = re.compile(r"the same request (\d+) ms")


def anew(texts):
    """By line: (when it was thrown away, ms since it was asked anew), of the wall's clock."""
    thrown, took = {}, {}
    for text in texts:
        if "pai-mind: " not in text or (at := waited_for.when(text)) is None:
            continue
        if found := waited_for.ANEW.search(text):
            thrown.setdefault(found[1], at)
        elif (found := waited_for.WAITS.search(text)) and (ms := SAME_MS.search(found[2])):
            took.setdefault(found[1], int(ms[1]))
    return {line: (at, took[line]) for line, at in thrown.items() if line in took}


def plain(words):
    return re.sub(r"[\W_]+", " ", (words or "").lower()).strip()


def tell(told, thrown):
    """One row each: the line, how long its last words had been there as it was asked anew, whether it was over by then, and how long the new talk took. None where the record has no such line."""
    came, said = {}, {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "hearing/line" and body.get("line") in thrown and at <= thrown[body["line"]][0]:
            line, words = body["line"], plain(body.get("words"))
            if words and said.get(line) != words:
                said[line], came[line] = words, (at, bool(body.get("final")), body.get("again"))
    return [(line, at, None if line not in came else at - ms - came[line][0], came.get(line), ms) for line, (at, ms) in sorted(thrown.items(), key=lambda one: one[1])]


def say(rows):
    known = [one for one in rows if one[2] is not None]
    late = [one for one in known if one[2] >= SOON_MS]
    print(f"{len(rows)} answers begun anew for other words, {len(rows) - len(known)} of them not in the record\n")
    for line, at, gap, how, ms in known:
        print(f"  {slow.clock(at)}  its words there {gap:.0f} ms before it was asked anew, {'at its end' if how[1] else 'while it was open'}, reading: {how[2] or 'the first'}; the new talk's first words after {ms} ms   {line[-22:]}")
    if len(known) < FEW:
        return print(f"\nBAR could have begun {SOON_MS} ms sooner: {len(late)} of {len(known)}, too few to tell")
    print(f"\nBAR could have begun {SOON_MS} ms sooner: {len(late)} of {len(known)}, {'WORTH BUILDING' if 4 * len(late) >= len(known) else 'nothing to build'}")


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("run")
    args = asks.parse_args(argv)
    texts = []
    for name in args.journal:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            texts += [text for text in file if "other_words" in text or "waits for" in text]
    thrown = anew(texts)
    say(tell(((at, topic, body) for at, topic, body in slow.rows(args.run) if topic == "hearing/line"), thrown))


def test():
    t = 1_798_000_000_000
    log = lambda at, text: f"{at / 1000:.3f} lamp pai-mind[1]: pai-mind: {text}\n"
    texts = [log(t + 2_700, "line a: the talk begun beside the question is thrown away: other_words"), log(t + 5_000, "waits for a: the talk begun 0 ms, the same request 700 ms, their answer 0 ms"),
             log(t + 9_000, "line b: the talk begun beside the question is thrown away: other_words"), log(t + 9_900, "waits for b: the talk begun 0 ms, the same request 600 ms, their answer 0 ms"),
             log(t + 9_950, "line c: the talk begun beside the question is thrown away: said_on"), log(t + 9_960, "waits for c: the talk begun 0 ms, the same request 0 ms, their answer 0 ms")]
    line = lambda at, name, words, **more: (t + at, "hearing/line", {"line": name, "words": words, **more})
    told = [line(1_000, "a", "secret one"), line(1_500, "a", "secret one", final=True, again="coming"), line(1_980, "a", "Secret two.", final=True, again="better"),
            line(6_000, "b", "secret one"), line(7_400, "b", "secret two", again="better"), line(8_300, "b", "Secret two!", final=True), line(9_500, "b", "secret three", final=True)]
    rows = tell(told, anew(texts))
    assert [(one[0], round(one[2]), one[3][1:]) for one in rows] == [("a", 20, (True, "better")), ("b", 1_000, (False, "better"))], rows
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
