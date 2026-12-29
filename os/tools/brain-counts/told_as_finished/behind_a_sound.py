#!/usr/bin/env python3
"""They have finished, the judge said "middle", and something sounds without a word: a chair, others. Is a finished line known then, if the first question is asked afresh there too?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B behind_a_sound.py        360 calls of one word, four at once, some one minute
    python3 -B behind_a_sound.py --test

At such a pause the lamp asks the longer question alone (`finished_by_now`), as the other was never counted there. 80 whole and 40 broken-off lines, each behind twelve lines of an office's talk
(ours_or_theirs.py). Asked once: 3.0 s since their last word, 0.8 s since the sound, after two "middle"s.
  today      the longer question, told each "middle" and that no word came
  afresh     the first question, with how they sounded and both times, and nothing of its own answer
  both       a "done" of either, or "ask": what the lamp would do"""
import concurrent.futures, sys, urllib.error
import and_its_sound, ours_or_theirs as asks, still_silent, whole_or_half as lines

SINCE_WORD, SINCE_SOUND, WAITED = 3.0, 0.8, (0.5, 0.9)
# `told_at_a_pause` in for_me.rs, to the letter; and the same two times by themselves.
TIMES = f"That is {SINCE_WORD:.1f} s since their last word now, and {SINCE_SOUND:.1f} s since a sound without one."
TODAY = "\nThen no word more." + "".join(f" After {one:.1f} s you said middle, and no word came." for one in WAITED) + " " + TIMES
AFRESH = "\nThen no word more. " + TIMES


def cases():
    every = [(over, words, others, sound) for over, words, others, sound, _ in and_its_sound.cases()]
    return [one for one in every if one[0] or one[1] in lines.HALF]


def main():
    some = cases()
    jobs = []
    for n, (over, words, _, sound) in enumerate(some):
        before = "In view: one person.\nSaid before, oldest first:\n" + asks.room(n)
        jobs += [(still_silent.QUESTION, words, before, "somebody", TODAY), (lines.TODAY, words, before, "somebody", and_its_sound.FACT.format(sound) + AFRESH), (lines.TODAY, words, before, "somebody", and_its_sound.FACT.format(sound))]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        try:
            said = list(pool.map(lambda job: asks.ask(*job), jobs))
        except urllib.error.HTTPError as error:
            pool.shutdown(cancel_futures=True)
            return print(f"**Refused ({error.code}): no count.**")
    if said.count("nothing") > len(said) // 50:
        return print(f"**{said.count('nothing')} of {len(said)} had no answer: no count.**")
    rows = [(one[0], one[1], one[3], *said[3 * n:3 * n + 3]) for n, one in enumerate(some)]
    print("| behind a sound without a word | of | today | afresh | both |\n|---|---:|---:|---:|---:|")
    ends = lambda word: word in ("done", "ask")
    for name, which in (("whole", lambda row: row[0]), ("whole, and not done at the first look", lambda row: row[0] and row[5] != "done"), ("broken off", lambda row: not row[0]), ("broken off, and not done at the first look", lambda row: not row[0] and row[5] != "done")):
        its = [row for row in rows if which(row)]
        print(f"| {name}: ended | {len(its)} | {sum(ends(row[3]) for row in its)} | {sum(row[4] == 'done' for row in its)} | {sum(ends(row[3]) or row[4] == 'done' for row in its)} |")
    print("\nbroken off and ended afresh: " + " · ".join(f"{row[1]} ({row[2]})" for row in rows if not row[0] and row[4] == "done"))
    print("whole and still open with both: " + " · ".join(f"{row[1]} ({row[3]}, {row[4]}, {row[2]})" for row in rows if row[0] and not ends(row[3]) and row[4] != "done"))
    print(asks.took())


def test():
    import contextlib, io
    assert len(cases()) == 120 and TODAY.startswith("\nThen no word more. After 0.5 s you said middle, and no word came. After 0.9 s") and "middle" not in AFRESH
    asks.ask = lambda question, words, before, by, behind: asks.times.append(5.0) or ("wait" if "you said middle" in behind else "done" if "Then no word" in behind else "another")
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        main()
    assert "| whole, and not done at the first look: ended | 80 | 0 | 80 | 80 |" in out.getvalue() and "| broken off: ended | 40 | 0 | 40 | 40 |" in out.getvalue(), out.getvalue()
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
