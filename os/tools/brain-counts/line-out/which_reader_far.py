#!/usr/bin/env python3
"""The quick reader wrote 15 words, the better one a single one, and the judge goes by the better one alone (Builder 4, #13331, 8243740879). Which of the two is to be believed of a voice from far away, and is there a sign for it?

    python3 -B -I which_reader_far.py BUS ...                the hour among people: how far apart they are, by how loud it was
    python3 -B -I which_reader_far.py --played RUN ...       played lists with cases.jsonl: which of the two has more of what was really said
    python3 -B -I which_reader_far.py --test                 no model, no word printed

Topic: hearing/line. Counted are lines read by both, that is `again: coming` and later the same line with `again: better`, or `none`, read and without a word, at least five words by the quick reader, as in Builder 4's count.
How loud: `sound.over_room_db`, the loudest tenth of a second over the room's quiet. Voices from far away are the ones hardly over it.
Seconds a word: `sound.for_ms` by the words of the better reader. Somebody who speaks says two or three a second; 4.1 s with one word in it is a sign that most is missing, and both numbers stand on `hearing/line` today.
Of the played: the share of the words said that each has, in the case the line began in. Nearer is who has more by a tenth and more.
**Dug out** (Reviewer 4, 8243851541): neither is nearer, but the quick one has others' talk besides, as many words as were said and more, and the better one not half of that: 22 words of which 7 were the call, and the better one had those 7.
There the better one is right, and a judge told both would be given the others' talk back.
Bars, set before any run:
  in lines under 10 dB the quick one is nearer in twice as many as the better one, 20 such lines or more       and more of them than dug out: the judge should be told both
  the other way round                                                                                           the better one's gap is rightly a gap: the judge goes on as today
  neither, or fewer lines                                                                                       it isn't settled: hear-m2's recorded room has to say it
  "2 s a word and more" holds of three in four of the lines with fewer than half the words, and of at most one in ten others      the sign will do, and it's there already"""
import collections, json, os, re, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

SOFT, SLOW, LEAST = 10, 2.0, 5
words = lambda text: re.findall(r"[^\W_]+", (text or "").lower())


def pairs(bus):
    """(began at, sound, the quick reader's words, the better one's) of each line read by both."""
    first, out = {}, {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic != "hearing/line" or not body.get("final") or body.get("since_name"):
            continue
        sound, line = body.get("sound") or {}, body.get("line")
        if body.get("again") == "coming" and sound.get("heard_by") == "parakeet":
            first[line] = (at - sound.get("for_ms", 0), sound, words(body.get("words")))
        elif body.get("again") in ("better", "none") and line in first:
            out[line] = (*first[line], words(body.get("words")))
    return [pair for pair in out.values() if len(pair[2]) >= LEAST]


def share(said, has):
    left = collections.Counter(has)
    many = 0
    for word in said:
        if left[word]:
            left[word] -= 1
            many += 1
    return many / len(said)


def loud(sound):
    db = sound.get("over_room_db")
    return "not told" if db is None else f"under {SOFT} dB" if db < SOFT else f"{SOFT} dB and more"


def report(some, out=print):
    if not some:
        return out("no line read by both: NOT COUNTED")
    out("| over the room | lines | fewer than half the words | nothing at all | seconds a word, middle: quick | better |\n|---|---:|---:|---:|---:|---:|")
    each = lambda pair, words: pair[1].get("for_ms", 0) / 1000 / max(1, len(words))
    for name in (f"under {SOFT} dB", f"{SOFT} dB and more", "not told"):
        its = [pair for pair in some if loud(pair[1]) == name]
        if its:
            out(f"| {name} | {len(its)} | {sum(len(b) * 2 < len(q) for _, _, q, b in its)} | {sum(not b for *_, b in its)} | {statistics.median(each(p, p[2]) for p in its):.2f} | {statistics.median(each(p, p[3]) for p in its):.2f} |")
    short, rest = [], []
    for pair in some:
        (short if len(pair[3]) * 2 < len(pair[2]) else rest).append(each(pair, pair[3]) >= SLOW)
    good = short and sum(short) * 4 >= 3 * len(short) and sum(rest) * 10 <= len(rest)
    out(f"\n{SLOW:.0f} s a word and more: {sum(short)} of the {len(short)} with fewer than half, {sum(rest)} of the {len(rest)} others. **The sign {'will do' if good else 'will not do by itself'}**")


def judged(runs, out=print):
    table, missing = collections.defaultdict(collections.Counter), 0
    for bus, played in runs:
        spans = [(one["from"], one["to"], words(one["words"])) for case in played for one in case["said"]]
        for at, sound, quick, better in pairs(bus):
            said = [text for since, until, text in spans if since - 1_000 <= at <= until and text]
            if len(said) != 1:
                missing += 1
                continue
            by, than = share(said[0], quick), share(said[0], better)
            more, less = (len(has) - round(part * len(said[0])) for has, part in ((quick, by), (better, than)))
            dug = more >= len(said[0]) and less * 2 < more
            table[loud(sound)]["the quick one" if by >= than + .1 else "the better one" if than >= by + .1 else "dug out" if dug else "alike"] += 1
    out("| over the room | lines | the quick one is nearer | alike | dug out | the better one is nearer |\n|---|---:|---:|---:|---:|---:|")
    for name, its in sorted(table.items()):
        out(f"| {name} | {sum(its.values())} | {its['the quick one']} | {its['alike']} | {its['dug out']} | {its['the better one']} |")
    far = table.get(f"under {SOFT} dB", collections.Counter())
    quick, better = far["the quick one"], far["the better one"]
    verdict = "not settled" if sum(far.values()) < 20 else "the judge should be told both" if quick > far["dug out"] and quick >= 2 * better else "as today" if better + far["dug out"] and better + far["dug out"] >= 2 * quick else "not settled"
    out(f"\n{missing} lines began in no played sentence, or in two, and are left out. **{verdict}**")


def test():
    def line(at, name, quick, better, db, ms):
        sound = {"for_ms": ms, "over_room_db": db, "heard_by": "parakeet"}
        return [(at, "hearing/line", {"line": name, "final": True, "again": "coming", "sound": sound, "words": quick}), (at + 900, "hearing/line", {"line": name, "final": True, "again": "better", "words": better, "sound": {**sound, "heard_by": "nova"}})]
    bus, played = [], []
    for n in range(24):
        bus += line(10_000 * n + 4_100, f"far{n}", "one two three four five six", "one", 6, 4_000)
        bus += line(500_000 + 10_000 * n + 2_100, f"near{n}", "one two tree for five six", "one two three four five six", 22, 2_000)
        for since, ms in ((10_000 * n, 4_100), (500_000 + 10_000 * n, 2_100)):
            played.append({"id": str(since), "said": [{"from": since, "to": since + ms, "words": "One, two, three, four, five, six."}]})
    empty = line(1_000_000, "empty", "one two three four five", None, 4, 3_000)
    empty[1][2]["again"] = "none"
    assert [(name, len(quick), better) for name, _, quick, better in pairs(empty)] == [(997_000, 5, [])]
    bus += line(900_000, "small", "two words", "", 6, 9_000)
    said = []
    report(pairs(bus), said.append)
    assert said[1].startswith("| under 10 dB | 24 | 24 | 0 | 0.67 | 4.00") and "24 of the 24" in said[-1] and "0 of the 24 others" in said[-1] and "The sign will do" in said[-1], said
    said.clear()
    judged([(bus, played)], said.append)
    assert "the judge should be told both" in said[-1] and "| 10 dB and more | 24 | 0 | 0 | 0 | 24 |" in said, said
    said.clear()
    # The call stands whole in both, and the quick one has the others' talk with it.
    among = [row for n in range(24) for row in line(10_000 * n + 4_100, f"among{n}", "well a b c d e f g one two three four five six", "one two three four five six", 6, 4_000)]
    judged([(among, played)], said.append)
    assert "| under 10 dB | 24 | 0 | 0 | 24 | 0 |" in said and "as today" in said[-1], said
    said.clear()
    judged([(bus[:8], played)], said.append)
    assert "not settled" in said[-1]
    assert not any("three" in one for one in said)
    said.clear()
    report([], said.append)
    assert "NOT COUNTED" in said[0]
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    names = [name for name in sys.argv[1:] if name != "--played"]
    if not names or names[0].startswith("-"):
        sys.exit(__doc__)
    changed.WANTED = ("hearing/line",)
    if "--played" not in sys.argv:
        return report(pairs(why_it_took_them.rows(names)))
    runs = []
    for run in names:
        path = next((path for path in (os.path.join(run, "cases.jsonl" + end) for end in ("", ".gz", ".xz")) if os.path.exists(path)), None)
        if not path:
            sys.exit(f"{os.path.basename(run)}: no cases.jsonl: NOT COUNTED")
        with changed.opened(path) as file:
            runs.append((list(why_it_took_them.rows([run])), [case for case in map(json.loads, filter(str.strip, file)) if case.get("said") and case["said"][0].get("from")]))
    judged(runs)


if __name__ == "__main__":
    main()
