#!/usr/bin/env python3
"""A call among others, on the lamp: does the better reader write anything of the others behind the caller, or is what it has from the name on the caller's part already?

    readers_part.py DAY...            each day's bus, sorted, or a folder with bus.jsonl[.gz]. No model
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... readers_part.py --asked DAY...     and each such part is asked "done or middle?", with two answers: a call for each question of the day, one word, no thinking
    readers_part.py --test

`own_part.py` found that whole requests are known as such in 40 of 40 once the caller's part is cut exactly, and Echo that no ear finds that edge in a room (#13080, 29 Dec). But Mood 2 saw that these lines, read once more at their
end, had 1 to 7 words where the room's reader had 21 to 121: the better reader hardly hears the others. Then nobody has to cut behind the caller.

Every time the ear asked whose the words of a line are (`since_name`), the words from the name on are held against the better reading of the whole line at its end, which is what was answered:

- `the same`        nothing was missing and nothing too much: the caller was done, or said no more
- `more came`       the last one has these words and more behind them: the caller went on
- `too many`        it has fewer: what is behind them here was somebody else's, or nobody's
- `other words`     neither begins as the other does

Bars, set before any run, over at least 20 lines: the last question of a line `too many` in at most 1 of 10. With --asked: `done` in 9 of 10 of `the same`, and in at most 1 of 10 of `more came`.
Held: the ear can give the mind that part with the fact that somebody speaks on whom it can't read, and the question of every pause does the rest. Missed: nothing is built.
Prints counts and times, no word."""
import collections, json, os, re, statistics, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import own_part as O
import slow as S

GREETS = ("hey", "hi", "hello", "ok", "okay")
KINDS = ("the same", "more came", "too many", "other words")


def bare(words):
    return [word for word in (re.sub(r"[^\w]", "", one.lower()) for one in words) if word]


def from_name(words, at):
    """(what was said before the call, the call and all behind it)"""
    if 0 < at < len(words) and bare([words[at - 1]])[:1] and bare([words[at - 1]])[0] in GREETS:
        at -= 1
    return words[:at], words[at:]


def against(part, whole):
    """How `part` stands beside `whole`, the caller's own words by the reading at the end, which may still have others' before the call."""
    part, whole = bare(part), bare(whole)
    head = part[:2] if len(part) > 1 else part
    starts = [n for n in range(len(whole)) if whole[n:n + len(head)] == head]
    if not part or not starts:
        return "other words"
    whole = whole[starts[-1]:]
    if part == whole:
        return "the same"
    if whole[:len(part)] == part:
        return "more came"
    return "too many" if part[:len(whole)] == whole else "other words"


def lines_of(run):
    """{line: ([(at, words, index of the name)], its better words at the end, when it was over)}"""
    lines = collections.defaultdict(lambda: ([], [None], [None]))
    for at, topic, body in S.rows(run):
        if topic != "hearing/line" or not body.get("line"):
            continue
        asked, better, over = lines[body["line"]]
        words = (body.get("words") or "").split()
        if body.get("since_name") and body.get("name_in_line") and words:
            asked.append((at, words, body["name_in_line"]["word"]))
        elif body.get("final"):
            over[0] = over[0] or at
            if body.get("again") == "better" and words:
                better[0] = words
    return {line: (asked, better[0], over[0]) for line, (asked, better, over) in lines.items() if asked}


def share(count, of):
    return f"{count} of {of}"


def main(asks, runs):
    every, left = [], collections.Counter()
    for run in runs:
        for line, (asked, better, over) in lines_of(run).items():
            if better is None or over is None:
                left["no better reading at the end" if over else "no end"] += 1
                continue
            for n, (at, words, name) in enumerate(asked):
                before, part = from_name(words, name)
                said = O.one(("", True, "", " ".join(before), " ".join(part)), O.TWO)[-2] if asks and part else None
                every.append(dict(line=line, last=n == len(asked) - 1, kind=against(part, better), words=len(part), waited=(over - at) / 1000, said=said))
    lines = len({one["line"] for one in every})
    print(f"{lines} calls among others, {len(every)} questions about them" + "".join(f"; {count} left out, {why}" for why, count in left.items()) + "\n")
    print("| from the name on, against the whole reading at the end | all questions | the last one of a line | words, the middle | until the line was over, the middle | it says done |\n|---|---:|---:|---:|---:|---:|")
    for kind in KINDS:
        of = [one for one in every if one["kind"] == kind]
        told = [one["said"] for one in of if one["said"] in ("done", "middle")]
        print(f"| {kind} | {len(of)} | {sum(one['last'] for one in of)} | " + (f"{statistics.median(one['words'] for one in of):g} | {statistics.median(one['waited'] for one in of):.1f} s" if of else "- | -")
              + f" | {share(told.count('done'), len(told)) if told else '-'} |")
    last = [one for one in every if one["last"]]
    bad = sum(one["kind"] == "too many" for one in last)
    print("\n- " + ("under 20 lines: says nothing yet" if lines < 20 else f"others' words behind the caller in {share(bad, len(last))}, bar 1 in 10: {'HELD' if bad * 10 <= len(last) else 'MISSED'}"))
    if asks:
        for kind, low in (("the same", True), ("more came", False)):
            told = [one["said"] for one in every if one["kind"] == kind and one["said"] in ("done", "middle")]
            done = told.count("done")
            held = done * 10 >= 9 * len(told) if low else done * 10 <= len(told)
            print(f"- done where it was {kind}: {share(done, len(told))}, bar {'9' if low else 'at most 1'} in 10: " + ("under 10, says nothing" if len(told) < 10 else "HELD" if held else "MISSED"))
        won = [one["waited"] for one in every if one["kind"] == "the same" and one["said"] == "done"]
        if won:
            print(f"- done and nothing followed, and the line stood open for {statistics.median(won):.1f} s more in the middle, {max(won):.1f} at the most")
        print(f"- without an answer: {sum(one['said'] not in ('done', 'middle', None) for one in every)}")


def test():
    said = "the printer was Hey Lamp, what time is it?".split()
    assert from_name(said, 4) == (said[:3], said[3:]) and from_name(["Lamp,", "stop."], 0) == ([], ["Lamp,", "stop."])
    whole = "Hey, Lamp. What time is it?".split()
    for part, why in (("Hey Lamp, what time is it?", "the same"), ("Hey Lamp, what", "more came"), ("Hey Lamp, what time is it? No, the red one", "too many"), ("Hey, champ", "other words"), ("Lamp", "more came")):
        assert against(part.split(), whole) == why, (part, against(part.split(), whole))
    assert against("Hey Lamp".split(), "so I said hey Lamp".split()) == "the same"
    row = lambda at, **body: json.dumps({"t": "hearing/line", "at": 1_798_000_000_000 + at, "b": body})
    rows = [row(1_000, line="a", since_name=True, words="the printer was Hey Lamp, what", name_in_line={"word": 4}), row(2_000, line="a", since_name=True, words="the printer was Hey Lamp, what time is it?", name_in_line={"word": 4}),
            row(9_000, line="a", final=True, words="x " * 40, again="coming"), row(10_000, line="a", final=True, words="Hey, Lamp. What time is it?", again="better"), row(11_000, line="b", since_name=True, words="Hey Lamp", name_in_line={"word": 1}), row(12_000, line="b", final=True, words="y")]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join(rows))
        import contextlib, io
        real, O.ask = O.ask, lambda user, question: ("done" if user.endswith('is it?"') else "middle", 0.1)
        try:
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                main(True, [folder])
        finally:
            O.ask = real
    told = told.getvalue()
    for part in ("1 calls among others, 2 questions about them; 1 left out, no better reading at the end", "| the same | 1 | 1 | 6 | 7.0 s | 1 of 1 |", "| more came | 1 | 0 | 3 | 8.0 s | 0 of 1 |", "under 20 lines"):
        assert part in told, (part, told)
    print("ok")


if __name__ == "__main__":
    args = [one for one in sys.argv[1:] if one != "--asked"]
    test() if args == ["--test"] else main("--asked" in sys.argv, args) if args else sys.exit(__doc__)
