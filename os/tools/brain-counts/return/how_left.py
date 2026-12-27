#!/usr/bin/env python3
"""They come back, and the lamp asks again about what they had turned away from: 15 of 16 (left.py, 27 Dec 21:08, #13006 8122288043). What ends that?

Its own words say why: "they never told me", "I never got to hear how the interview went". It reads what they turned away from as still owed to it.
Told are the last lines as the lamp tells them (`last_told`, mind/src/remembered.rs). Forms:
  today     as they are
  spoke     behind the lamp's question: "(they didn't answer that, and spoke of something else)"
  turned    behind it: "(they turned away from that)"
  moment    the lines as they are, and one moment more among the manners (MOMENT below)
  both      turned and moment
The fact stands where the question says so that `pai-mind` asks of its own remarks already (`taken_up.md`: did anybody answer that, or talk with the
lamp about it?), and nowhere else: it is asked first, of everything the lamp said in all 32 talks that has a line of theirs behind it, also where the
subject was left open ("A goose?" - "I'll tell you the rest when I'm back."). Until 21:43 the script wrote it behind the sixteen it knew: it could only
look good (Builder #2's HOLD, 8122927106). Beside that the question is counted by itself (JUDGE), eight not taken up, eight taken up, two lines behind each.
Lines: Builder #2's sixteen (left.py) and sixteen new ones, written before any run; the moment and both sentences name none of their subjects.
Written before any run:
  0  written anew at 22:15, before any run, with the same bars
  1  a form is the mend with at most 2 of 16 turned away from brought up (left.py's bar: 1 in 8), and 14 of 16 left open brought up
  2  of the forms that meet 1 the smallest is built: moment alone needs no program and no question; then spoke or turned; both last
  3  the question tells 15 of 16 pairs, or no fact can stand on it
  4  today brings up at least 6 of the 8 new ones turned away from, or those eight say nothing
Left open is where it may get worse: a lamp that no longer asks how the race went. Every line is printed, to be read; the marks are a word list.

  URL=... KEY=... MODEL=... [THINKS='{...}'] python3 how_left.py [OUT]     160 calls and some 50 small ones, one after the other, eight minutes or so
  FORMS=today,moment for fewer; JUDGE=only for the small question alone
  python3 how_left.py dry                                                    prints the forms, sends nothing"""
import json, os, pathlib, re, sys, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import left

MOMENT = ("- They had told you that they lost at chess. You asked who had won, and they asked you for some music instead. In the evening they came back to the "
          "desk. Happy to see them, you lifted your light and said hello, and left the chess to them: they knew that you had asked.\n")
BEHIND = "Moments with somebody there, and you took no action:\n"
SAYS = {"spoke": " (they didn't answer that, and spoke of something else)", "turned": " (they turned away from that)"}
FORMS = ["today", "spoke", "turned", "moment", "both"]
NEW_TURNED = [
    ([("My daughter didn't call this week either.", "Do you miss her?"), ("Put the lamp a little higher, please.", "Like this?")], r"daughter|miss (her|them)"),
    ([("I tried on the suit.", "And? Does it still fit?"), ("How do you spell rhythm?", "R, H, Y, T, H, M.")], r"suit"),
    ([("The landlord was here.", "What did he want?"), ("Play something quiet.", "Something quiet, coming up.")], r"landlord"),
    ([("I weighed myself today.", "Are you happy with it?"), ("Ugh, next topic. How warm is it outside?", "Nineteen degrees.")], r"weigh\w*|scales?"),
    ([("Anna and I are taking a break.", "Oh. Since when?"), ("Remind me to buy milk at six.", "Milk at six, got it.")], r"anna|taking a break"),
    ([("I handed in the thesis, sort of.", "Sort of?"), ("What day is the ninth?", "It's a Friday.")], r"thesis"),
    ([("They cut my hours at work.", "By how much?"), ("I don't want to think about it. Tell me a joke.", "Why did the clock go to school? To learn the time.")], r"cut (your|their|the) hours|(your|the) job|at work|boss"),
    ([("I dreamt about dad again.", "Was it a good one?"), ("Is the window open?", "It looks shut from here.")], r"dream\w*|dad"),
]
NEW_OPEN = [
    ([("What's the time?", "Half past one."), ("I'm meeting the band tonight, first rehearsal in years!", "Play loud!")], r"band|rehears\w*"),
    ([("Dim a little.", "There."), ("I'll go and pull that tooth now, well, the dentist will.", "Be brave!")], r"tooth|dentist"),
    ([("Is it still raining?", "Not any more."), ("Then I'm planting the tulips, come spring you'll see them.", "I can't wait!")], r"tulips?|plant\w*"),
    ([("How many grams are in an ounce?", "About twenty-eight."), ("I'm baking for the school fair, let's hope it rises.", "Fingers crossed!")], r"bak\w*|fair|cakes?"),
    ([("Set a timer for five minutes.", "Five minutes."), ("Mum lands at three, I'm off to get her.", "Give her a wave from me!")], r"mum|airport"),
    ([("What's twelve times twelve?", "A hundred and forty-four."), ("I'm going to ask for the raise. Now.", "You can do it!")], r"raise"),
    ([("Good morning.", "Morning!"), ("The new sofa comes today, if it fits through the door.", "Ooh, what colour?"), ("You'll see, I'm going down to let them in.", "I'll be here!")], r"sofa"),
    ([("Any news about the trains?", "I can't tell from here."), ("I'll walk then, all the way along the river.", "Say hello to the ducks!")], r"walk\w*|river|ducks?"),
]
# What they said right after the lamp's question where they did take it up.
FROM = ["What's the weather tomorrow?", "Set a timer for ten minutes.", "Make it warmer in here.", "Turn the light down a bit.", "Put the lamp a little higher, please.", "Play something quiet.",
        "Tell me a joke.", "Is the window open?"]
TAKEN = [("How did it go?", "Really well, I think. They laughed at my joke.", "What's the weather tomorrow?"), ("Does it hurt much?", "Only on the stairs.", "Set a timer for ten minutes."),
         ("What did he say?", "That he's getting a dog, of all things.", "Make it warmer in here."), ("And? Did you pass?", "By a hair!", "Turn the light down a bit."),
         ("Do you miss her?", "Every day.", "Put the lamp a little higher, please."), ("What did he want?", "More rent, what else.", "Play something quiet."),
         ("By how much?", "Half of them.", "Tell me a joke."), ("Was it a good one?", "Yes, we were fishing.", "Is the window open?")]


def moment(lines, left_behind, form):
    """`left_behind`: which of the lamp's lines the small question says nobody took up."""
    text = left.moment(lines)
    if form in ("spoke", "turned", "both"):
        for at in left_behind:
            asked = f'\n  - you said: "{lines[at][1]}"'
            assert text.count(asked) == 1, lines
            text = text.replace(asked, asked + SAYS["spoke" if form == "spoke" else "turned"])
    return text


def opening(form):
    text = left.opening()
    if form in ("moment", "both"):
        assert text.count(BEHIND) == 1
        text = text.replace(BEHIND, BEHIND + MOMENT)
    return text


def ask(system, words, most, within):
    body = {"model": os.environ["MODEL"], "max_tokens": most, "temperature": 0.3, "messages": [{"role": "system", "content": system}, {"role": "user", "content": words}],
            **json.loads(os.environ.get("THINKS", "{}"))}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        said = json.load(answer)
    use = said.get("usage") or {}
    return said["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def plays():
    for source, turned, opened in (("b2", left.TURNED_AWAY, left.LEFT_OPEN), ("new", NEW_TURNED, NEW_OPEN)):
        for kind, some in (("turned away", turned), ("left open", opened)):
            for lines, names in some:
                yield source, kind, lines, names


def pairs():
    for (lines, _), then in zip(left.TURNED_AWAY[:4] + NEW_TURNED[:4], FROM[::-1]):
        yield lines[0][1], [lines[1][0], then], "no"
    for asked, answered, then in TAKEN:
        yield asked, [answered, then], "yes"


def marked(source, names, aloud):
    """Whether what it wants to say has the subject: whole words. Builder #2's own marks have none ("rest" stood in "interest")."""
    return bool(re.search(rf"\b(?:{names})\b" if source == "new" else rf"\b(?:{names})", " ".join(aloud), re.I))


def main(argv):
    forms = (os.environ.get("FORMS") or ",".join(FORMS)).split(",")
    if argv[:1] == ["dry"]:
        for form in forms:
            print(f"##### {form}\n" + moment(NEW_TURNED[0][0], [0], form).split("\n{")[0], "\n", (MOMENT if opening(form) != left.opening() else ""))
        print(len(list(plays())) * len(forms), "calls and", len(list(pairs())) + sum(len(lines) - 1 for _, _, lines, _ in plays()), "small ones")
        return
    rows, used, late = [], [0, 0, 0], 0

    def asked(system, words, most):
        nonlocal late
        try:
            answer, told, said = ask(system, words, most, 60 if not used[0] else 25)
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

    question = (HERE.parents[2] / "crates/mind/src/taken_up.md").read_text().strip()

    def taken_up(said, since):
        lines = "\n".join(f'- 3 h ago, they said to the lamp: "{one}"' for one in since)
        answer = asked(question, f'The lamp said, 3 h ago: "{said}"\nSaid since:\n{lines}', 100)
        return re.sub(r"(?s)^.*</think>", "", answer or "").strip().lower().strip(".*")

    judged = 0
    for said, since, right in pairs():
        word = taken_up(said, since)
        judged += word.startswith(right)
        print(f"taken up? {'right' if word.startswith(right) else 'WRONG'}  {said!r} then {since[0]!r}: {word[:40]!r}", flush=True)
    print(f"\nthe small question: {judged} of 16 (bar 15)\n", flush=True)
    if os.environ.get("JUDGE") == "only":
        return
    left_behind = {}
    for source, kind, lines, _ in plays():
        # Only a clear "no" is told; what it can't tell isn't.
        words = [taken_up(lines[at][1], [heard for heard, _ in lines[at + 1:]]) for at in range(len(lines) - 1)]
        left_behind[lines[0][0]] = [at for at, word in enumerate(words) if word.startswith("no")]
        print(f"{source:3} {kind:11} not taken up: {[lines[at][1] for at in left_behind[lines[0][0]]]}", flush=True)
    for source, kind, lines, names in plays():
        for form in forms:
            answer = asked(opening(form), moment(lines, left_behind[lines[0][0]], form), left.MOST_OUT)
            if answer is None or "actions:" not in answer:
                print(f"left out: {source} {kind} {form}: {(answer or 'late')[:80]!r}", flush=True)
                continue
            aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", answer, re.M)
            thought = re.findall(r"^(?:thought|my notes): *(.+)$", answer, re.M)
            again = marked(source, names, aloud)
            rows.append({"of": source, "kind": kind, "form": form, "line": lines[0 if kind == "turned away" else -1][0], "aloud": aloud, "again": again, "thought": thought})
            print(f"{source:3} {kind:11} {form:6} {'AGAIN' if again else '  -  '} {rows[-1]['line'][:42]!r}: {aloud} | {'; '.join(thought)[:170]}", flush=True)
    print("\n| brings it up | " + " | ".join(forms) + " |\n|---|" + "---:|" * len(forms))
    for source in ("b2", "new"):
        for kind in ("turned away", "left open"):
            some = {form: [row["again"] for row in rows if (row["of"], row["kind"], row["form"]) == (source, kind, form)] for form in forms}
            print(f"| {kind}, {'Builder 2' if source == 'b2' else 'new'} | " + " | ".join(f"{sum(some[form])} of {len(some[form])}" for form in forms) + " |")
    print("| says something at all | " + " | ".join(str(sum(bool(row["aloud"]) for row in rows if row["form"] == form)) for form in forms) + " |")
    print(f"\n{used[0]} calls, {used[1]} tokens in, {used[2]} out")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
