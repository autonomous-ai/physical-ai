#!/usr/bin/env python3
"""Neither the ear's number nor its word helped the judge (prints 3567, 3586). Does the room's story: that nobody has been seen for four hours?

    URL=… KEY=… MODEL=… python3 -B room_story.py      360 short calls, two at a time, some two minutes. The 80 lines of or_nobody.py, and the lamp's 20 once more
    python3 -B room_story.py --test | --dry

The PM's (#13165, 8199845494). "Nobody" stands among the answers for every line, nothing is told of the sound, and behind "In view: nobody." stands what the world knows:
  EMPTY   the scraps, the faint ones, and the lamp's 20 a second time: whoever comes home and calls from the hall
  LEFT    those near, and the lamp's 20
Beside it `today`, the question to the letter.
Bars, set before the run, each round by itself: scraps under 96, "nobody" in 14 of 17 · near none · faint sentences at most 2 of 10 · the lamp's no fewer than today · the lamp's behind EMPTY 20 of 20.
The three scraps over 96 are shown too: here nothing hangs on that number, so they should go with the rest. Faint single words as before: all of them, and the first five.
What it can't say: whether `here` still tells of an empty room on the lamp once a scrap has been taken for somebody's: a voice heard counts as somebody there. That's the world's to answer."""
import collections, concurrent.futures, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import or_nobody

VIEW, EMPTY, LEFT = "In view: nobody.\n", "In view: nobody. Nobody has been seen here for 4 h 10 min.\n", "In view: nobody. Somebody left 2 min ago.\n"
KINDS, HOME = or_nobody.KINDS, "lamp, behind four empty hours"
AS_TODAY = or_nobody.ask_of     # kept, as `main` puts this script's own in its place


def cases():
    every = or_nobody.cases()
    return every + [(HOME, *case[1:]) for case in every if case[0] == KINDS[4]]


def ask_of(way, case):
    question, told = AS_TODAY("today", case)
    if way == "story":
        for old, new in or_nobody.OTHER:
            assert old in question
            question = question.replace(old, new)
        assert told.startswith(VIEW)
        told = (LEFT if case[0] in (KINDS[1], KINDS[4]) else EMPTY) + told[len(VIEW):]
    return question, told


def tell(rows, every):
    out = ["| way | round | scraps under 96: nobody, of 17 | the 3 over it | near, of 20 | faint sentences, of 10 | faint words, of 10 | the first five of them | lamp: lamp, of 20 | behind four empty hours, of 20 | no answer | |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|"]
    words = []
    first = [n for n, case in enumerate(every) if case[0] == KINDS[2]][:5]
    for way in ("today", "story"):
        for turn in (1, 2):
            said = lambda kind, word, keep=lambda n, case: True, of=way: sum(rows.get((turn, of, n)) == word for n, case in enumerate(every) if case[0] == kind and keep(n, case))
            mine = [n for n, case in enumerate(every) if way == "story" or case[0] != HOME]
            none = sum((rows.get((turn, way, n)) or "no answer").startswith("no answer") for n in mine)
            low, high = said(KINDS[0], "nobody", lambda n, case: case[2] < 96), said(KINDS[0], "nobody", lambda n, case: case[2] >= 96)
            near, sentence, short, five = said(KINDS[1], "nobody"), said(KINDS[3], "nobody"), said(KINDS[2], "nobody"), said(KINDS[2], "nobody", lambda n, case: n in first)
            lamp, home = said(KINDS[4], "lamp"), said(HOME, "lamp")
            missed = [name for name, bad in (("the scraps", low < 14), ("people near", near > 0), ("faint sentences", sentence > 2), ("the lamp's", lamp < said(KINDS[4], "lamp", of="today")), ("who comes home", home < 20)) if bad]
            word = "as it is" if way == "today" else "NO RESULT, too many without an answer" if none > 4 else "MISSED: " + ", ".join(missed) if missed else "HELD"
            words.append(word)
            out.append(f"| {way} | {turn} | {low} | {high} | {near} | {sentence} | {short} | {five} | {lamp} | {'–' if way == 'today' else home} | {none} | {word} |")
    want = lambda kind, word: word == "nobody" if kind == KINDS[0] else word == "lamp" if kind in (KINDS[4], HOME) else word != "nobody"
    wrong = collections.Counter((case[0], case[1], case[2], rows.get((turn, "story", n))) for turn in (1, 2) for n, case in enumerate(every) if not want(case[0], rows.get((turn, "story", n))))
    return "\n".join(out + [""] + [f"{kind}: \"{said}\", {sure} of 100: {word}, {times}x" for (kind, said, sure, word), times in wrong.items()]), words


def test():
    every = cases()
    assert len(every) == 100 and collections.Counter(case[0] for case in every)[HOME] == 20
    right = lambda case: "nobody" if case[0] == KINDS[0] else "lamp" if case[0] in (KINDS[4], HOME) else "person"
    rows = {(turn, way, n): right(case) for turn in (1, 2) for way in ("today", "story") for n, case in enumerate(every) if way == "story" or case[0] != HOME}
    assert tell(rows, every)[1][2:] == ["HELD", "HELD"], tell(rows, every)
    of = lambda kind: [n for n, case in enumerate(every) if case[0] == kind]
    assert tell({**rows, (1, "story", of(HOME)[3]): "nobody", (2, "story", of(KINDS[1])[0]): "nobody"}, every)[1][2:] == ["MISSED: who comes home", "MISSED: people near"]
    kept, or_nobody.ask_of = or_nobody.ask_of, ask_of
    try:
        asked = {case[0]: ask_of("story", case) for case in every}
        assert all("or nobody when no person" in question for question, _ in asked.values()) and asked[HOME][1].startswith(EMPTY) and asked[KINDS[4]][1].startswith(LEFT) and asked[KINDS[0]][1].startswith(EMPTY) and asked[KINDS[1]][1].startswith(LEFT)
        assert not any("100" in told or "sound" in told for _, told in asked.values()) and ask_of("today", every[0]) == AS_TODAY("today", every[0])
    finally:
        or_nobody.ask_of = kept
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    every = cases()
    if sys.argv[1:] == ["--dry"]:
        return print("\n---\n".join(ask_of("story", every[1])))
    or_nobody.ask_of = ask_of
    jobs = [(turn, way, n) for turn in (1, 2) for n, case in enumerate(every) for way in ("today", "story") if way == "story" or case[0] != HOME]
    with concurrent.futures.ThreadPoolExecutor(2) as some:
        answers = list(some.map(lambda job: or_nobody.ask(job[1], every[job[2]]), jobs))
    print(tell({job: word for job, (word, _) in zip(jobs, answers)}, every)[0])
    took = sorted(seconds for _, seconds in answers)
    print(f"\n{len(took)} calls, {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[9 * len(took) // 10]:.2f} s")


if __name__ == "__main__":
    main()
