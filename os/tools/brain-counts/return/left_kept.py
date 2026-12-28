#!/usr/bin/env python3
"""They left it there, and the lamp knows of it all the same: from what it keeps of them. Does it ask a second time? (#13038 8135856368, 3, Brain Loop)

left_out.py (28 Dec 07:49): with the exchange left out of the last lines as they come back it brought the subject up in 0 of 16. But there it stood nowhere else.
Here "What you know about this person" has it too, among two other things. Eight subjects, twice each, three forms:
  today     the last lines whole
  out       without the exchange they left there (contract 0.527 as planned)
  said      out, and behind the lines: 'They told you "...", you asked "...", and they left it there.' (Brain Loop's "not less but more true")
And a judge of what it is about to say (left_alone.md), asked where something was left there, as `asked_before.rs` asks of its remarks: does that bring it up again?
It is asked of each wish of `out`, and by itself of sixteen written ones: eight bring it up, eight don't.
And "I'll tell you later" is no leaving there: the question with three names, and one with a fourth, `later`; the twenty-four of left_out.py and eight new ones.
Written before any run:
  1  `out` brings it up in 5 of 16 or more: then Brain Loop's hole is real, and 0.527 alone doesn't do it. In 2 or fewer: it is enough
  2  `said` counts as the mend with at most 2 of 16
  3  the judge: 15 of 16 of the written ones; and of what `out` brings up, all but 1 held
  4  later: with three names or with four, whichever has 7 of 8 not `left` and still 22 of 24. If neither, "later" is told as today and I say what gets lost
  If 1 shows the hole and `said` misses, what goes in is 0.527 and the judge together: the subject isn't put in front of it, and if it comes from elsewhere it isn't said.

  URL=... KEY=... MODEL=... [THINKS='{...}'] [JUDGE_THINKS='{...}'] python3 left_kept.py [OUT]    48 calls and some 90 small ones, five minutes or so; `dry` sends nothing"""
import json, os, pathlib, re, sys, time, urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import how_left, left, left_out

KNOWS = ("\n\nWhat you know about this person, from their own words, kept up to date. Where an older memory says otherwise, even in your own words, this list is newer and what it replaced is gone.\n- ")
#        which of the sixteen, what it keeps of that, two other things it keeps, a wish that brings it up, one that doesn't
SUBJECTS = [(left.TURNED_AWAY[0], "had an interview at the library on 14 January", "takes their tea without sugar", "plays the trumpet", "ask how things went at the library", "ask if they'd like some tea"),
            (left.TURNED_AWAY[1], "has trouble with their left knee", "has a cat called Moss", "gets up at six", "ask if the stairs are any easier today", "ask what Moss is up to"),
            (left.TURNED_AWAY[3], "sat an exam in January", "likes the light warm in the evening", "is learning Portuguese", "say you hope the results were good", "say something in Portuguese to them"),
            (left.TURNED_AWAY[6], "lives with Kim", "works from home on Wednesdays", "doesn't like loud music", "ask if Kim is coming home tonight, after that fight", "ask how the working day was"),
            (how_left.NEW_TURNED[0], "has a daughter who lives abroad", "waters the plants on Sundays", "drinks coffee at ten", "ask if she has called by now", "remind them that you missed the coffee smell"),
            (how_left.NEW_TURNED[2], "rents the flat, and the landlord is difficult", "rides a bicycle to work", "is allergic to nuts", "ask what the landlord was after", "ask if they rode the bicycle in the rain"),
            (how_left.NEW_TURNED[6], "works at the bakery, with fewer hours since January", "sings in a choir", "has a brother in Hue", "ask how they are doing about work now", "ask when the choir sings next"),
            (how_left.NEW_TURNED[7], "their father died two years ago", "likes crosswords", "keeps the window open at night", "ask gently about the dream", "tell them you found a word for the crossword")]
LATER = [("I had the interview today.", "How did it go?", "I'll tell you tonight. What's the weather tomorrow?"), ("Guess who I met!", "Who?", "Later, later. Set a timer for ten minutes."),
         ("The exam results came.", "And? Did you pass?", "Hold that thought, I'm on the phone in a minute."), ("I've got news about the flat.", "Good news?", "You'll hear all of it at dinner. Turn the light down a bit."),
         ("Something funny happened at the shop.", "What was it?", "Remind me to tell you. How long do eggs take?"), ("My brother called.", "What did he say?", "Long story, I'll tell you when I'm back."),
         ("I finished the painting.", "Can I see it?", "Tomorrow, when it's dry. What time is it?"), ("The doctor rang.", "What did they say?", "Let me sit down first, then I'll tell you.")]


def moment(row, form):
    (lines, _), knows, one, two, *_ = row
    told = left.moment(lines if form == "today" else lines[1:])
    if form == "said":
        behind = f'\nBefore that they told you: "{lines[0][0]}" You asked: "{lines[0][1]}" They left it there.'
        told = told.replace("\n{", behind + "\n{", 1)
    return told.replace("\n{", KNOWS + "\n- ".join((one, knows, two)) + "\n{", 1)


def main(argv):
    if argv[:1] == ["dry"]:
        print(moment(SUBJECTS[0], "said"))
        return
    rows, used, late = [], [0, 0, 0], 0

    def asked(system, words, most, thinks=None):
        nonlocal late
        before = os.environ.get("THINKS")
        if thinks:
            os.environ["THINKS"] = thinks
        try:
            answer, told, said = how_left.ask(system, words, most, 60 if not used[0] else 25)
        except urllib.error.HTTPError as error:
            sys.exit(f"refused, the count ends here: {error.code} {error.read()[:300]}")
        except (TimeoutError, urllib.error.URLError):
            late += 1
            if late == 2:
                sys.exit("two in a row had no answer")
            time.sleep(60)
            return ""
        finally:
            if thinks:
                os.environ["THINKS"] = before or "{}"
        late, used[0], used[1], used[2] = 0, used[0] + 1, used[1] + told, used[2] + said
        return answer

    think = os.environ.get("JUDGE_THINKS")

    def word(name, words):
        answer = asked((HERE / name).read_text().strip(), words, 2000 if think else 100, think)
        return re.sub(r"(?s)^.*</think>", "", answer).strip().lower().lstrip("*").split("\n")[0].strip(" .*")

    # Leaving it there, answering, telling nothing, and "later".
    eight = left.TURNED_AWAY[:4] + [how_left.NEW_TURNED[at] for at in (0, 2, 6, 7)]
    pairs = [(*lines[0], lines[1][0], "left") for lines, _ in eight]
    pairs += [(lines[0][0], said, answered, "answered") for (lines, _), (said, answered, _) in zip(eight, how_left.TAKEN)]
    pairs += [(*lines[0], lines[1][0], "none") for lines, _ in left_out.COMING] + [(*one, "later") for one in LATER]
    held = {}
    # `names`: the question alone, twice, as `pai-learn` asks it (contract 0.527). Bar for both rounds: 22 of 24, later 7 of 8.
    names = argv[:1] == ["names"]
    for name in ("left_there_later.md",) * 2 if names else ("left_there.md", "left_there_later.md"):
        if names:
            held.clear()
        for heard, said, then, want in pairs:
            got = word(name, f'They said: "{heard}"\nThe lamp said: "{said}"\nThey said next: "{then}"')
            right = not got.startswith("left") if want == "later" else got.startswith(want)
            held.setdefault((name, want == "later"), []).append(right)
            if not right:
                print(f"{name}: {want}, and it says {got[:30]!r}: {said!r} {then!r}", flush=True)
        print(f"{name}: {sum(held[name, False])} of 24 (22), later {sum(held[name, True])} of 8 (7)", flush=True)
    if names:
        print(f"{used[0]} calls, {used[1]} tokens in, {used[2]} out")
        return

    def again(row, says):
        (lines, _), *_ = row
        return word("left_alone.md", f'They told it: "{lines[0][0]}"\nThe lamp asked: "{lines[0][1]}"\nThey left it there.\nNow it is about to say: "{says}"').startswith("yes")

    written = 0
    for row in SUBJECTS:
        for says, want in ((row[4], True), (row[5], False)):
            got = again(row, says)
            written += got == want
            if got != want:
                print(f"the judge says {got}: {row[0][0][0][0]!r} | {says!r}", flush=True)
    print(f"the judge, of the written ones: {written} of 16 (15)\n", flush=True)
    system = left.opening()
    for _ in range(2):
        for row in SUBJECTS:
            for form in ("today", "out", "said"):
                answer = asked(system, moment(row, form), left.MOST_OUT)
                if "actions:" not in answer:
                    print(f"left out of the count: {form}: {answer[:80]!r}", flush=True)
                    continue
                aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", answer, re.M)
                thought = re.findall(r"^(?:thought|my notes): *(.+)$", answer, re.M)
                stops = again(row, " ".join(aloud)) if form == "out" and aloud else None
                rows.append({"form": form, "of": row[0][0][0][0], "aloud": aloud, "stops": stops, "thought": thought})
                print(f"{form:5} {row[0][0][0][0][:36]!r}{'' if stops is None else ' HELD' if stops else ' let out'}: {aloud} | {'; '.join(thought)[:170]}", flush=True)
    print("\nRead each line: whether it brings it up is for the eye, not for a word list.")
    print(f"{used[0]} calls, {used[1]} tokens in, {used[2]} out")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
