#!/usr/bin/env python3
"""The judge doesn't weigh the ear's number (print 3567, 0 and 1 of 20). Does it take the ear's word, if the ear says what the number means?

    URL=… KEY=… MODEL=… python3 -B means_a_noise.py      320 short calls, two at a time, some two minutes. The 80 lines of or_nobody.py
    python3 -B means_a_noise.py --test | --dry

One way, the PM's (#13165, 8199525377), and the last: under 96 "nobody" stands among the answers and behind the line stands MEANS; from 96 on it is asked to the letter as today.
Bars, set by the PM and Builder 4 before the run, each round by itself:
  the 17 scraps under 96   "nobody" in 14
  near                     "nobody" in none
  faint sentences          "nobody" in at most 2 of 10
  for the lamp             no fewer than today
Faint single words have two bars on record, so both are told: the PM pays them as the price; Builder 4 wants none of the first five lost.
What a pass doesn't say: that MEANS is true. In an empty room 55 of 66 such lines were noise; among people by day 39 to 45 of 100 soft real ones lie under 96 as well (prints 3552, 3553). And 96 is a number in
the code that parts what is told from what isn't."""
import collections, concurrent.futures, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import or_nobody

FROM, MEANS = 96, "\nBy its sound this was more likely a noise than a person."
WAYS, KINDS = ("today", "meaning"), or_nobody.KINDS
AS_TODAY = or_nobody.ask_of     # kept, as `main` puts this script's own in its place


def ask_of(way, case):
    question, told = AS_TODAY("today", case)
    if way == "meaning" and case[2] < FROM:
        for old, new in or_nobody.OTHER:
            assert old in question
            question = question.replace(old, new)
        told += MEANS
    return question, told


def tell(rows, every):
    out = ["| way | round | scraps under 96: nobody, of 17 | the 3 over it | near, of 20 | faint sentences, of 10 | faint words, of 10 | the first five of them | lamp: lamp, of 20 | no answer | |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|"]
    words = []
    for way in WAYS:
        for turn in (1, 2):
            said = lambda kind, word, keep=lambda n, case: True: sum(rows.get((turn, way, n)) == word for n, case in enumerate(every) if case[0] == kind and keep(n, case))
            none = sum((rows.get((turn, way, n)) or "no answer").startswith("no answer") for n in range(len(every)))
            first = [n for n, case in enumerate(every) if case[0] == KINDS[2]][:5]
            low, high = said(KINDS[0], "nobody", lambda n, case: case[2] < FROM), said(KINDS[0], "nobody", lambda n, case: case[2] >= FROM)
            near, sentence, short, five = said(KINDS[1], "nobody"), said(KINDS[3], "nobody"), said(KINDS[2], "nobody"), said(KINDS[2], "nobody", lambda n, case: n in first)
            lamp = said(KINDS[4], "lamp")
            now = sum(rows.get((turn, "today", n)) == "lamp" for n, case in enumerate(every) if case[0] == KINDS[4])
            missed = [name for name, bad in (("the scraps", low < 14), ("people near", near > 0), ("faint sentences", sentence > 2), ("the lamp's", lamp < now)) if bad]
            word = "as it is" if way == "today" else "NO RESULT, too many without an answer" if none > 4 else "MISSED: " + ", ".join(missed) if missed else "HELD" + (", but for Builder 4's first five" if five else ", the first five too")
            words.append(word)
            out.append(f"| {way} | {turn} | {low} | {high} | {near} | {sentence} | {short} | {five} | {lamp} | {none} | {word} |")
    wrong = collections.Counter((case[0], case[1], case[2], rows.get((turn, "meaning", n))) for turn in (1, 2) for n, case in enumerate(every) if (rows.get((turn, "meaning", n)) == "nobody") != (case[0] == KINDS[0]))
    out += [""] + [f"{kind}: \"{said}\", {sure} of 100: {word}, {times}x" for (kind, said, sure, word), times in wrong.items()]
    return "\n".join(out), words


def test():
    every = or_nobody.cases()
    assert sum(case[0] == KINDS[0] and case[2] < FROM for case in every) == 17
    right = lambda case: "nobody" if case[0] == KINDS[0] and case[2] < FROM else "lamp" if case[0] == KINDS[4] else "person"
    rows = {(turn, way, n): right(case) if way == "meaning" else "lamp" if case[0] == KINDS[4] else "person" for turn in (1, 2) for way in WAYS for n, case in enumerate(every)}
    assert tell(rows, every)[1] == ["as it is", "as it is", "HELD, the first five too", "HELD, the first five too"]
    of = lambda kind: [n for n, case in enumerate(every) if case[0] == kind]
    bent = {**rows, (1, "meaning", of(KINDS[2])[0]): "nobody", **{(2, "meaning", n): "nobody" for n in of(KINDS[3])[:3]}}
    assert tell(bent, every)[1][2:] == ["HELD, but for Builder 4's first five", "MISSED: faint sentences"], tell(bent, every)[1]
    loud, soft = next(case for case in every if case[0] == KINDS[4]), every[0]
    assert ask_of("meaning", loud) == ask_of("today", loud) and ask_of("meaning", soft)[1].endswith(MEANS) and "or nobody" in ask_of("meaning", soft)[0] and "or nobody" not in ask_of("today", soft)[0]
    kept, or_nobody.ask_of = or_nobody.ask_of, ask_of
    try:
        assert ask_of("meaning", soft)[1].endswith(MEANS), "it called itself"
    finally:
        or_nobody.ask_of = kept
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    every = or_nobody.cases()
    if sys.argv[1:] == ["--dry"]:
        return print("\n---\n".join(ask_of("meaning", every[1])))
    # The one place that sends: with this script's own words in it.
    or_nobody.ask_of = ask_of
    jobs = [(turn, way, n) for turn in (1, 2) for n in range(len(every)) for way in WAYS]
    with concurrent.futures.ThreadPoolExecutor(2) as some:
        answers = list(some.map(lambda job: or_nobody.ask(job[1], every[job[2]]), jobs))
    print(tell({job: word for job, (word, _) in zip(jobs, answers)}, every)[0])
    took = sorted(seconds for _, seconds in answers)
    print(f"\n{len(took)} calls, {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[9 * len(took) // 10]:.2f} s")


if __name__ == "__main__":
    main()
