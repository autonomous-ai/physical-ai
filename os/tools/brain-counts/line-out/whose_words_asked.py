#!/usr/bin/env python3
"""Somebody called beside others, or it sounded so: with each word that comes our Qwen is asked anew whose words they are. 133 times in the hour of 9:45 (the PM, #13331, 8246635975), in four lines, and none of them was the lamp's. How many of these asks were
needed?

    python3 -B -I whose_words_asked.py JOURNAL...      `pai-mind`'s journal, plain, gzip or xz, or a folder of such; no model, no word, no id printed
    python3 -B -I whose_words_asked.py --test

By the journal's row "line …, N words in the line beside others: … (asked, … ms)". Of one line, one behind the other:
  the first             nothing was known yet
  as many words again   the ask had just as many words as the one before, whose answer was "they may go on": the same ask, most likely to the letter
  more words            the line had grown since
**Bar, set before any run:** as many words again in a quarter and more of all asks: then the answer that is there already is worth keeping, and it's a mend. In fewer: the lines grow, and what's to be mended is what is asked of a grown one."""
import collections, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed

ROW = re.compile(r"pai-call: line (\S+), (\d+) words in the line beside others: (.*?) \(asked, (\d+) ms\)")
OPEN = "they may go on"


def rows(lines):
    for text in lines:
        found = ROW.search(text)
        if found:
            yield found[1], int(found[2]), found[3], int(found[4])


def report(some, out=print):
    lines = collections.defaultdict(list)
    for line, words, said, ms in some:
        lines[line].append((words, said, ms))
    asked = sum(map(len, lines.values()))
    if not asked:
        return out("no such ask in it: NOT COUNTED")
    many = sorted(map(len, lines.values()), reverse=True)
    out(f"{asked} asks in {len(lines)} lines; in one line at most {many[0]}, and the four with the most have {sum(many[:4])}\n")
    kinds, said = collections.Counter(), collections.Counter()
    grown = []
    for asks in lines.values():
        for n, (words, answer, _) in enumerate(asks):
            said["no answer" if answer.startswith("no answer") else OPEN if answer == OPEN else "these are theirs"] += 1
            if n == 0:
                kinds["the first"] += 1
            elif words == asks[n - 1][0] and asks[n - 1][1] == OPEN:
                kinds["as many words again"] += 1
            else:
                kinds["more words"] += 1
                grown.append(words - asks[n - 1][0])
    out("| the ask was | of them | of 100 |\n|---|---:|---:|")
    for kind in ("the first", "as many words again", "more words"):
        out(f"| {kind} | {kinds[kind]} | {100 * kinds[kind] / asked:.0f} |")
    out("\nanswered: " + " · ".join(f"{name} {said[name]}" for name in (OPEN, "these are theirs", "no answer")) + (f"; grown by one word {sum(by == 1 for by in grown)}, by more {sum(by > 1 for by in grown)}, by none or fewer {sum(by < 1 for by in grown)}" if grown else ""))
    ended = sum(any(answer not in (OPEN,) and not answer.startswith("no answer") for _, answer, _ in asks) for asks in lines.values())
    out(f"lines in which it ever said whose they are: {ended} of {len(lines)}")
    out("\n**" + ("the answer that is there is worth keeping" if 4 * kinds["as many words again"] >= asked else "the lines grow: keeping an answer isn't enough") + "**")


def test():
    row = lambda line, words, said, ms=400: f"Dec 31 10:00:00 lamp pai-mind[7]: pai-call: line {line}, {words} words in the line beside others: {said} (asked, {ms} ms)\n"
    journal = [row("a", 4, OPEN)] * 11 + [row("b", 5, OPEN), row("b", 6, OPEN), row("b", 9, "4 are theirs"), row("b", 9, "no answer (cut)"), "pai-call: a secret\n"]
    some = list(rows(journal))
    assert len(some) == 15 and some[-1] == ("b", 9, "no answer (cut)", 400), some
    said = []
    report(some, said.append)
    text = "\n".join(said)
    assert "15 asks in 2 lines; in one line at most 11" in text and "| as many words again | 10 | 67 |" in text and "| more words | 3 | 20 |" in text and "worth keeping" in said[-1] and "secret" not in text, text
    assert "lines in which it ever said whose they are: 1 of 2" in text and "grown by one word 1, by more 1, by none or fewer 1" in text, text
    report([("b", n, OPEN, 300) for n in range(1, 20)], said.append)
    assert "the lines grow" in said[-1]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    every = []
    for name in (path for given in sys.argv[1:] for path in (sorted(os.path.join(given, one) for one in os.listdir(given)) if os.path.isdir(given) else [given])):
        with changed.opened(name) as file:
            every += rows(file)
    report(every)


if __name__ == "__main__":
    main()
