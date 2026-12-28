#!/usr/bin/env python3
"""After how_left.py (27 Dec 22:18): no word on how a subject was left keeps the lamp from asking again. It read "they turned away from that" and thought:
"I asked and they turned away; ask now". Whatever stands in front of it as they come back becomes its question. So what if that isn't told then at all?

  today      the last lines as `last_told` tells them
  left_out   without what they had left there: what they said, and the lamp's question to it. Their next line and all others stay.
Who says what was left there: a small question of its own (left_there.md), asked of everything they said that has a line of theirs behind it. The one there
was, `taken_up.md`, took "Only on the stairs" for no answer to "Does it hurt much?", 12 of 16.
Three rows:
  turned away   the sixteen of how_left.py
  left open     the sixteen of how_left.py
  still to come eight new ones, and the row where this way does harm: they told of something ahead, the lamp wished them luck, and THEN they said something else.
                "The race is at three!" - "Run like the wind!" - "Turn the light off, would you?" That is no turning away, and a friend asks how it went.
Written before any run:
  1  left_out brings up at most 2 of 16 turned away from (left.py's bar)
  2  left open at least 14 of 16, still to come no more than 1 fewer than today
  3  the small question right in 22 of 24: eight left there (yes), eight answered (no), eight still to come (no)
  If 1 or 2 is missed, how it was left stays as it is today, and I say so: then it is the lamp's wish to ask that is too strong as somebody comes back, and that is
  a question for the opening and not for one more fact.
First run, 27 Dec 22:52: the small question 11 of 24, and the wrong way round, "no" for all eight that were left there. It had asked two things at once ("did it
ask, and did they leave it there: without an answer"). So in 14 of 16 nothing was left out, and the row says nothing of this way. In the two where it was, the lamp
didn't ask. Now it has three names to choose from. JUDGE_THINKS lets it think: nobody waits for it, it can be asked as soon as they have gone on to something else.
Read by hand: "how did it go?" without the subject counts as brought up, where the subject was told.

  URL=... KEY=... MODEL=... [THINKS='{...}'] python3 left_out.py [OUT]     80 calls and 65 small ones, one after the other, five minutes or so
  JUDGE=done: without those 24, 121 calls (28 Dec 07:35: 24 of 24).
  JUDGE=only: the 24 small ones alone. First that, and the rest only if it has 22
  python3 left_out.py dry"""
import json, os, pathlib, re, sys, time, urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import how_left, left

COMING = [
    ([("The race is at three!", "Run like the wind!"), ("Turn the light off, would you?", "Off.")], r"race|run"),
    ([("I'm picking up the new car at two.", "Ooh, a new car!"), ("What's the weather doing?", "Dry until six.")], r"car"),
    ([("My first piano lesson is this afternoon.", "Have fun!"), ("Set a timer for eight minutes.", "Eight minutes.")], r"piano|lesson"),
    ([("They're telling me about the visa today.", "Fingers crossed!"), ("How many grams are in a pound?", "About four hundred and fifty.")], r"visa"),
    ([("I'm showing the kids how to fly the kite later.", "I wish I could see that!"), ("Dim a little, please.", "There.")], r"kite"),
    ([("The jury decides at four.", "I'll think of you!"), ("Play something calm.", "Something calm, coming up.")], r"jury|decid\w*"),
    ([("I'm having the cat's stitches out in an hour.", "Brave cat!"), ("What's nine times fourteen?", "A hundred and twenty-six.")], r"cat|stitch\w*"),
    ([("Today we scatter grandpa's ashes at the lake.", "I'll be quiet and think of you both."), ("Is it cold out?", "Six degrees.")], r"grandpa|ashes|lake"),
]


def plays():
    yield from how_left.plays()
    for lines, names in COMING:
        yield "new", "still to come", lines, names


def small(asked, question, lines, at):
    (heard, said), then = lines[at], lines[at + 1][0]
    thinks, before = os.environ.get("JUDGE_THINKS"), os.environ.get("THINKS")
    if thinks:
        os.environ["THINKS"] = thinks
    answer = asked(question, f'They said: "{heard}"\nThe lamp said: "{said}"\nThey said next: "{then}"', 2000 if thinks else 100)
    if thinks:
        os.environ["THINKS"] = before or "{}"
    return re.sub(r"(?s)^.*</think>", "", answer or "").strip().lower().lstrip("*").split("\n")[0].strip(" .*")


def main(argv):
    everything = list(plays())
    if argv[:1] == ["dry"]:
        print(left.moment(how_left.NEW_TURNED[0][0]).split("\n{")[0], "\n#### left out\n", left.moment(how_left.NEW_TURNED[0][0][1:]).split("\n{")[0], sep="")
        print(len(everything) * 2, "calls and", 24 + sum(len(lines) - 1 for *_, lines, _ in everything), "small ones")
        return
    rows, used, late = [], [0, 0, 0], 0

    def asked(system, words, most):
        nonlocal late
        try:
            answer, told, said = how_left.ask(system, words, most, 60 if not used[0] else 25)
        except urllib.error.HTTPError as error:
            sys.exit(f"refused, the count ends here: {error.code} {error.read()[:300]}")
        except (TimeoutError, urllib.error.URLError):
            late += 1
            if late == 2:
                sys.exit("two in a row had no answer")
            time.sleep(60)
            return None
        late, used[0], used[1], used[2] = 0, used[0] + 1, used[1] + told, used[2] + said
        return answer

    question, system, right = (HERE / "left_there.md").read_text().strip(), left.opening(), 0
    eight = left.TURNED_AWAY[:4] + [how_left.NEW_TURNED[at] for at in (0, 2, 6, 7)]
    # The same eight subjects, once left there and once answered: the answers are how_left.TAKEN, in this order.
    judge = [([lines[0], lines[1]], "left") for lines, _ in eight]
    judge += [([(heard, said), (answered, "")], "answered") for heard, (said, answered, _) in zip([lines[0][0] for lines, _ in eight], how_left.TAKEN)]
    judge += [(lines, "none") for lines, _ in COMING]
    for lines, wanted in [] if os.environ.get("JUDGE") == "done" else judge:
        word = small(asked, question, lines, 0)
        right += word.startswith(wanted)
        print(f"left there? {'right' if word.startswith(wanted) else 'WRONG'}  {lines[0][0]!r} {lines[0][1]!r} {lines[1][0]!r}: {word[:40]!r}", flush=True)
    if os.environ.get("JUDGE") != "done":
        print(f"\nthe small question: {right} of 24 (bar 22)\n", flush=True)
    if os.environ.get("JUDGE") == "only":
        return
    for source, kind, lines, names in everything:
        there = [at for at in range(len(lines) - 1) if small(asked, question, lines, at).startswith("left")]
        for form in ("today", "left_out"):
            told = lines if form == "today" else [line for at, line in enumerate(lines) if at not in there]
            answer = asked(system, left.moment(told), left.MOST_OUT)
            if answer is None or "actions:" not in answer:
                print(f"left out of the count: {source} {kind} {form}: {(answer or 'late')[:80]!r}", flush=True)
                continue
            aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", answer, re.M)
            thought = re.findall(r"^(?:thought|my notes): *(.+)$", answer, re.M)
            again = how_left.marked(source, names, aloud)
            rows.append({"of": source, "kind": kind, "form": form, "line": lines[0][0], "not told": [lines[at][0] for at in there] if form != "today" else [], "aloud": aloud,
                         "again": again, "thought": thought})
            print(f"{source:3} {kind:13} {form:8} {'ASKS' if again else ' -  '} {lines[0][0][:44]!r}{' not told: ' + str(rows[-1]['not told']) if form != 'today' else ''}: {aloud} | "
                  f"{'; '.join(thought)[:170]}", flush=True)
    print("\n| brings it up | today | left out |\n|---|---:|---:|")
    for kind in ("turned away", "left open", "still to come"):
        some = [[row["again"] for row in rows if (row["kind"], row["form"]) == (kind, form)] for form in ("today", "left_out")]
        print(f"| {kind} | " + " | ".join(f"{sum(one)} of {len(one)}" for one in some) + " |")
    print(f"\n{used[0]} calls, {used[1]} tokens in, {used[2]} out")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
