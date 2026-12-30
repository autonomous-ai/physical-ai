#!/usr/bin/env python3
"""The ear has told "read up to this pause, no word", and the sound goes on: does a word come after all, and how soon?

    python3 -B -I no_word_and_then_one.py [--from HH:MM] [--to HH:MM] RUN...      hearing/turn, hearing/line; no model, no word printed
    python3 -B -I no_word_and_then_one.py --test

A ready answer waits for a sound without a word: 12 waits over a second on 30 Dec, as a pause of 0.03 to 0.26 s was over before the reader had said that nothing was in it, and the ear then tells it no more (`Lines::wordless`;
Reviewer 4, #13196, 8223753404). The mend would tell it all the same. What it could cost: somebody begins with a cough and then speaks, and the answer starts over their first words.
That "no word" which is let go of is written nowhere. **So this looks at the nearest thing there is: pauses long enough that it WAS told, where the sound then went on.** A longer pause is more of an end than a short one, so for the short ones the share can be higher than here: a "held" is leave to
build and look, a "missed" ends it.
  told            lines in which `words: false` came at a pause before any word of theirs; a radio's (`goes_on`) aside
  went on         the sound went on in the same line behind it: only there would the mend say anything new
  a word          and after that the line had a word: told on hearing/turn, or in hearing/line's words, whichever came first
Set before any run: of the lines that went on, at most 1 in 20 had a word after all (Hear 2's and ten's bar). Fewer than 40 that went on: no verdict."""
import argparse, collections, datetime, importlib.util, os, statistics

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
TOPICS = ("hearing/turn", "hearing/line")
LEAST, ONE_IN = 40, 20


def lines_of(rows):
    """Of each line in which "no word" was told first: when, how long it had sounded until that pause, when it went on, and when it had a word."""
    lines = {}
    for at, topic, body in sorted((row for row in rows if row[1] in TOPICS), key=lambda row: row[0]):
        name = body.get("line")
        if not name:
            continue
        line = lines.setdefault(name, {"began": None, "none": None, "sounded": None, "on": None, "word": None, "aside": False})
        if topic == "hearing/line":
            if (body.get("words") or "").strip():
                line["word"] = line["word"] or at
            continue
        since, state = body["since_us"], body["state"]
        line["began"] = since if line["began"] is None else min(line["began"], since)
        line["aside"] |= state == "goes_on"
        if body.get("words"):
            line["word"] = line["word"] or at
        elif body.get("words") is False and state == "pausing" and line["none"] is None and line["word"] is None:
            line["none"], line["sounded"] = at, (since - line["began"]) / 1000
        elif state in ("resumed", "speaking") and line["none"] and line["on"] is None:
            line["on"] = at
    return [line for line in lines.values() if line["none"] and not line["aside"]]


def tell(lines):
    on = [line for line in lines if line["on"]]
    # A word that was read before the sound went on belongs to what had been said by then.
    worded = [line for line in on if line["word"] and line["word"] >= line["on"]]
    before = sum(bool(line["word"] and line["word"] < line["on"]) for line in on)
    print(f"told \"no word\" at a pause: {len(lines)} lines; the sound went on in {len(on)}, and a word came after all in {len(worded)}" + (f"; in {before} more it was read before the sound went on" if before else ""))
    print("\n| it had sounded before that pause | went on | a word after all |\n|---|---:|---:|")
    for low, high, name in ((0, 300, "up to 0.3 s"), (300, 1_000, "0.3 to 1 s"), (1_000, float("inf"), "longer")):
        some = [line for line in on if low <= line["sounded"] < high]
        print(f"| {name} | {len(some)} | {sum(line in worded for line in some)} |")
    print("\n| the pause lasted at least | went on | a word after all |\n|---|---:|---:|")
    for low, high, name in ((0, 300, "– *(told, and on within 0.3 s)*"), (300, 1_000, "0.3 s"), (1_000, float("inf"), "1 s")):
        some = [line for line in on if low <= line["on"] - line["none"] < high]
        print(f"| {name} | {len(some)} | {sum(line in worded for line in some)} |")
    if worded:
        late = sorted((line["word"] - line["on"]) / 1000 for line in worded)
        print(f"\nfrom the sound's going on to the word: {statistics.median(late):.1f} s in the middle, {late[0]:.1f} to {late[-1]:.1f}. So long an answer could have begun over them")
    says = f"NO VERDICT, fewer than {LEAST} went on" if len(on) < LEAST else "HELD" if (len(worded) + before) * ONE_IN <= len(on) else "MISSED"
    print(f"\n{says}: {len(worded) + before} of {len(on)}, bar 1 in {ONE_IN}")
    return says


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--test", action="store_true"), asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.runs:
        asks.error("which records?")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    every = []
    for run in args.runs:
        rows = [row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]
        seen = collections.Counter(topic for _, topic, _ in rows)
        if not all(seen[topic] for topic in TOPICS):
            print(f"{os.path.basename(run.rstrip('/'))}: left out, no {' and no '.join(topic for topic in TOPICS if not seen[topic])}")
            continue
        every += lines_of(rows)
    tell(every)


def test():
    base = 1_798_000_000_000
    turn = lambda name, ms, state, since, words=None: (base + ms, "hearing/turn", {"line": name, "state": state, "since_us": since * 1000, "words": words})
    line = lambda name, ms, words: (base + ms, "hearing/line", {"line": name, "words": words})

    def one(n, word=None, on=True, first=False, state="resumed"):
        """Sounds for 0.2 s, pauses; "no word" 0.3 s later, said again; the sound goes on 0.5 s after that, and perhaps has a word."""
        t, name = n * 20_000, f"l{n}"
        rows = [turn(name, t, "speaking", t), turn(name, t + 200, "pausing", t + 200, True if first else None)]
        rows += [turn(name, t + ms, "pausing", t + 200, False) for ms in (500, 600)]
        if on:
            rows += [turn(name, t + 1_000, state, t + 1_000)]
        if word:
            rows += [turn(name, t + word, "resumed", t + 1_000, True), line(name, t + word + 200, "secret")]
        return rows + [turn(name, t + 9_000, "ended", t + 9_000), line(name, t + 9_200, None)]
    got = lines_of([*one(0), *one(1, word=2_500), *one(2, on=False), *one(3, first=True), *one(4, state="goes_on"), *one(5, word=800)])
    # The fourth had a word before, the fifth is a radio's.
    assert len(got) == 4, got
    assert [bool(one["on"]) for one in got] == [True, True, False, True] and got[1]["word"] - got[1]["on"] == 1_500 and got[0]["sounded"] == 200, got
    some = lambda quiet, worded: lines_of([row for n in range(quiet + worded) for row in one(n, word=2_500 if n < worded else None)])
    assert tell(some(38, 2)) == "HELD" and tell(some(37, 3)) == "MISSED" and tell(some(39, 0)).startswith("NO VERDICT")
    # Read before the sound went on: against it as well.
    assert tell([*some(38, 2), *lines_of(one(90, word=800))]) == "MISSED"
    print("ok")


if __name__ == "__main__":
    main()
