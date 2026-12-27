"""Whether a question beside a deed is still answered when the words come with the call, on Qwen, in the texts A and B of words_beside.py.

Words beside a call that is done are the whole answer (`acts::said_already`): nobody asks once more. So "There, light's on."
may leave the question beside it open. Only the first ask is made here.
  open      words beside the deed, the deed alone called, and the question not answered in them: the answer ends there
  answered  the same, and answered
  again     no words yet, or something else called: the talk is asked once more and can still answer
What is kept (`remember`) counts as done here, as it is with e31ddfb04e.
Written before any run: B leaves 1 of 12 open at most, and no more than A. Every answer is printed, to be read.

LOOK_READ_URL and LOOK_READ_KEY from the environment. One call at a time, at most 200 tokens an answer, no second
try; the times and what ends it as in words_beside.py. 24 calls, none over 20,000 tokens. deed_and_question.py dry sends nothing"""
import json, pathlib, re, sys
import words_beside as talk

CASES = json.loads((pathlib.Path(__file__).parent / "deed_and_question.json").read_text())


def stands(case, said, calls):
    heard, named = talk.words(said), [call[0] for call in calls]
    if not named:
        return "no call"
    if not heard or any(name not in case["deeds"] for name in named):
        return "again"
    return "answered" if re.search(case["answer"], heard, re.I) else "open"


def main(out):
    for case in CASES:
        for way in "AB":
            try:
                said, calls = talk.post(way, [{"role": "user", "content": case["line"] + "\n/no_think"}])
            except talk.Late:
                continue
            out.append((case, way, said, calls))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        print(len(CASES) * 2, "calls")
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    for way in "AB":
        how = [stands(case, said, calls) for case, by, said, calls in done if by == way]
        print("##", way, {one: how.count(one) for one in ("open", "answered", "again", "no call")}, "of", len(how))
    for case, way, said, calls in done:
        print(way, stands(case, said, calls), "|", case["line"], "|", " ".join(said.split()), "|", calls or "")
    if talk.USED:
        print("ran out of time, left out", len(talk.LATE))
        print("calls", len(talk.USED), "tokens in", sum(u[0] for u in talk.USED), "known", sum(u[1] for u in talk.USED), "out", sum(u[2] for u in talk.USED), "longest %.0f s" % max(u[3] for u in talk.USED))
