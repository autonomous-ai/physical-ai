#!/usr/bin/env python3
"""While somebody speaks on and nobody has called the lamp, `pai-mind` asks of their words so far whom they are for, so that the light can rise before they are through (since 26 December, 245a6c9c97).
One question at a time, each with the newest words, until one says "for the lamp". How many is that, and is any for nothing? (the PM on #13392, 8271262514, 3)

    python3 -B -I asked_as_words_come.py [--from HH:MM] [--to HH:MM] JOURNAL...      pai-mind's journal, plain or gzip; no model; numbers alone
    python3 -B -I asked_as_words_come.py --test

  the same words twice   a question with as many words as the one before it in that line: nothing new was asked. More than 1 in 20 is a fault, for it is meant never to be
  behind a "for others"  the one before had said that somebody else is spoken to. Later words changed that how often? That many, and no more, is what these questions win"""
import collections, gzip, re, sys

ROW = re.compile(r"(\d\d:\d\d):\d\d.*?pai-call: line (\S+), (\d+) words so far, seems for the lamp: (true|false|no answer[^,]*) \(asked, (\d+) ms\)(?:, said to: (.*))?")

OTHERS = ("Person", "Phone", "Themselves", "Pet", "Radio")          # `To::for_others` in for_me.rs


def asked(texts, since="00:00", until="99:99"):
    lines = collections.defaultdict(list)
    for text in texts:
        found = ROW.search(text)
        if found and since <= found[1] < until:
            to = "the lamp" if found[4] == "true" else "no answer" if found[4] != "false" else "others" if (found[6] or "").strip() in OTHERS else "nobody knows"
            lines[found[2]].append((int(found[3]), to, int(found[5])))
    return lines


def report(lines, out=print):
    every = [one for its in lines.values() for one in its]
    if not every:
        return out("no such question in it")
    many = collections.Counter(min(len(its), 5) for its in lines.values())
    out(f"{len(every)} questions of {len(lines)} lines; asked once {many[1]}, twice {many[2]}, three times {many[3]}, four {many[4]}, more {many[5]}")
    out("answers: " + " · ".join(f"{to} {n}" for to, n in collections.Counter(to for _, to, _ in every).most_common()))
    pairs = [(a, b) for its in lines.values() for a, b in zip(its, its[1:])]
    same = sum(a[0] == b[0] for a, b in pairs)
    behind = [b for a, b in pairs if a[1] == "others"]
    out(f"the same words twice: {same} of {len(every)}" + (": A FAULT" if same * 20 > len(every) else ""))
    out(f'behind a "for others": {len(behind)}, and of these then for the lamp: {sum(b[1] == "the lamp" for b in behind)}')


def test():
    row = lambda at, line, words, seems, to="": f"Jan 01 {at}:10 lamp pai-mind[1]: pai-call: line {line}, {words} words so far, seems for the lamp: {seems} (asked, 300 ms){to}"
    texts = [row("07:01", "a", 2, "false", ", said to: Nobody"), row("07:01", "a", 5, "false", ", said to: Person"), row("07:02", "a", 9, "true", ", said to: Lamp"), row("07:03", "b", 4, "no answer (late)"), row("07:03", "b", 4, "false", ", said to: Person"), row("09:00", "c", 1, "true"), "else"]
    told = []
    report(asked(texts, until="08:00"), told.append)
    assert told == ["5 questions of 2 lines; asked once 0, twice 1, three times 1, four 0, more 0", "answers: others 2 · nobody knows 1 · the lamp 1 · no answer 1", "the same words twice: 1 of 5: A FAULT", 'behind a "for others": 1, and of these then for the lamp: 1'], told
    print("all as it should be")


if __name__ == "__main__":
    args, since, until = sys.argv[1:], "00:00", "99:99"
    while args and args[0] in ("--from", "--to"):
        since, until = (args[1], until) if args[0] == "--from" else (since, args[1])
        args = args[2:]
    if args == ["--test"]:
        test()
    elif args:
        report(asked((text for path in args for text in (gzip.open(path, "rt", errors="replace") if path.endswith(".gz") else open(path, errors="replace"))), since, until))
    else:
        sys.exit(__doc__)
