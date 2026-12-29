#!/usr/bin/env python3
"""An answer begun at a pause and begun anew, as the better reading asks something else: could the new one have begun sooner? No model, no word anybody said.

    python3 -B begun_anew.py --journal FILE... RUN        RUN and FILE as slow.py reads them; the journal is `pai-mind`'s
    python3 -B begun_anew.py --test

For each such line (`thrown away: other_words`): when the words it was answered by were first on the bus (`hearing/line`), and when the mind asked anew. That is the time in
its row "the same request" before the moment the journal says the old one is thrown away. Between the two nothing new was known: that much sooner it could have begun.
The bar, set on 29 December before the first run: 0.3 s or more in at least a quarter of them, and of ten at the least, or nothing is built.
(First run, 29 December, 8:02 to 12:36: 3 of 11, and wrong: twice the news was that the better reader found no words, which was left out here, and once
the journal's row was another, "other_words, 467 ms after it was begun", at a pause and at once. Rightly it is 0 of 10.) For those that could have, all that was told of the line stands below, in order: each set of words is a letter, never the words."""
import argparse
import gzip
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow
import waited_for

SOON_MS, FEW = 300, 10
# What the journal says of a line in kinds, times and numbers alone: only that is printed.
NO_WORDS = re.compile(r"quiet for \d+ ms|words so far|no new word|at a pause: no answer|: no answer |settled: |talk (?:was )?begun beside|thrown away|is asked no longer|: said ")
TOPICS = ("hearing/line", "call/pause", "call/verdict")
slow.WANTED = tuple({*slow.WANTED, *TOPICS})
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
            # That the better reader found no words is news as well: then it is asked anew without them.
            if (words or body.get("again") == "none") and said.get(line) != words:
                said[line], came[line] = words, (at, bool(body.get("final")), body.get("again"))
    return [(line, at, None if line not in came else at - ms - came[line][0], came.get(line), ms) for line, (at, ms) in sorted(thrown.items(), key=lambda one: one[1])]


def course(told, texts, line, thrown_at):
    """All that was told of `line` until its first answer was thrown away, a row each. Words are letters, A the first ones told, and what the journal has in quotes is left out."""
    rows, names = [], {}
    for at, topic, body in told:
        if body.get("line") != line or at > thrown_at + 50:
            continue
        if topic == "hearing/line":
            words = plain(body.get("words"))
            name = names.setdefault(words, chr(65 + len(names) % 26)) if words else "none"
            what = f"words {name} ({len(words.split())}), " + ("its end" if body.get("final") else "at a pause" if body.get("until_us") else "open, no pause")
            what += "".join(f", {key} {body[key]}" for key in ("again", "since_name", "another_voice") if body.get(key))
        elif topic == "call/pause":
            what = f"finished: {body.get('finished')}" + "".join(f", {key}" for key in ("to_others", "others_follow") if body.get(key))
        else:
            what = f"called {body['called'].get('open')} {body['called'].get('why') or ''}, settled {body.get('settled')}"
        rows.append((at, topic, what))
    its = re.compile(rf"{re.escape(line)}(?!\d)")
    for text in texts:
        if its.search(text) and NO_WORDS.search(text) and (at := waited_for.when(text)) is not None and at <= thrown_at + 50:
            rows.append((at, "the journal", re.sub(r'"[^"]*"', '"..."', its.sub("LINE", re.split(r"pai-(?:mind|call): ", text.rstrip("\n"), maxsplit=1)[-1]))[:150]))
    out = []
    for at, topic, what in sorted(rows, key=lambda one: one[0]):
        if not out or out[-1][1:] != (topic, what):
            out.append((at, topic, what))
    return out


def say(rows, told=(), texts=()):
    known = [one for one in rows if one[2] is not None]
    late = [one for one in known if one[2] >= SOON_MS]
    print(f"{len(rows)} answers begun anew for other words, {len(rows) - len(known)} of them not in the record\n")
    for line, at, gap, how, ms in known:
        print(f"  {slow.clock(at)}  its words there {gap:.0f} ms before it was asked anew, {'at its end' if how[1] else 'while it was open'}, reading: {how[2] or 'the first'}; the new talk's first words after {ms} ms   {line[-22:]}")
    for line, at, *_ in late:
        print(f"\n## {line[-22:]}, ms before its first answer was thrown away")
        for when, topic, what in course(told, texts, line, at):
            print(f"  {when - at:7.0f}  {topic}  {what}")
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
            texts += [text for text in file if "-line-" in text and ("pai-mind: " in text or "pai-call: " in text)]
    thrown = anew(texts)
    told = sorted(((at, topic, body) for at, topic, body in slow.rows(args.run) if topic in TOPICS and body.get("line") in thrown), key=lambda one: one[0])
    say(tell(told, thrown), told, texts)


def test():
    t = 1_798_000_000_000
    log = lambda at, text: f"{at / 1000:.3f} lamp pai-mind[1]: pai-mind: {text}\n"
    texts = [log(t + 2_700, "line a: the talk begun beside the question is thrown away: other_words"), log(t + 5_000, "waits for a: the talk begun 0 ms, the same request 700 ms, their answer 0 ms"),
             log(t + 9_000, "line b: the talk begun beside the question is thrown away: other_words"), log(t + 9_900, "waits for b: the talk begun 0 ms, the same request 600 ms, their answer 0 ms"),
             log(t + 9_940, "line d: the talk begun beside the question is thrown away: other_words, 467 ms after it was begun"), log(t + 9_945, "waits for d: the talk begun 0 ms, the same request 0 ms, their answer 0 ms"),
             log(t + 9_700, "line e: the talk begun beside the question is thrown away: other_words"), log(t + 9_990, "waits for e: the talk begun 0 ms, the same request 670 ms, their answer 0 ms"),
             log(t + 9_950, "line c: the talk begun beside the question is thrown away: said_on"), log(t + 9_960, "waits for c: the talk begun 0 ms, the same request 0 ms, their answer 0 ms")]
    line = lambda at, name, words, **more: (t + at, "hearing/line", {"line": name, "words": words, **more})
    told = [line(1_000, "a", "secret one"), line(1_500, "a", "secret one", final=True, again="coming"), line(1_980, "a", "Secret two.", final=True, again="better"),
            line(6_000, "b", "secret one"), line(7_400, "b", "secret two", again="better"), line(8_300, "b", "Secret two!", final=True), line(9_500, "b", "secret three", final=True),
            line(7_000, "e", "secret one"), line(9_010, "e", None, final=True, again="none")]
    rows = tell(told, anew(texts))
    assert [(one[0], round(one[2]), one[3][1:]) for one in rows] == [("a", 20, (True, "better")), ("b", 1_000, (False, "better")), ("e", 20, (True, "none"))], rows
    told.append((t + 7_500, "call/pause", {"line": "b", "finished": "yes"}))
    shown = course(sorted(told, key=lambda one: one[0]), [log(t + 7_600, 'line b: said "secret two" there'), log(t + 7_700, 'line b: secret two')], "b", t + 9_000)
    assert [what for _, _, what in shown] == ["words A (2), open, no pause", "words B (2), open, no pause, again better", "finished: yes", 'line LINE: said "..." there', "words B (2), its end"], shown
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
