#!/usr/bin/env python3
"""May the lamp say hello beside the talk of others, asked in two: is it only a hello, and is it the moment? (31 December, #13331, print 4656)

    URL=... KEY=... python3 -B hello_in_two.py      # 680 calls of one word, four at a time: some five minutes; our Qwen
    python3 -B hello_in_two.py --dry
    python3 -B hello_in_two.py --test

`hello_for_homes.py` missed three rows, each for another reason: a hello with something else behind it went through, as one question judged the words and the moment at once; whoever had said a word as they came and was silent since was
taken for one who talks; whoever is across the room was greeted. The last the program knows, so nobody is asked for them any more. The other two:

- **the words**, asked by themselves, `ONLY`: `hello` 12 plain ones and `spoken` 16 with a kind word to whoever came · `more` 16, something else behind the hello or in its place
- **the moment**, told whether others have spoken since the newcomer did, `Who is here`: in the question as it is (`as it is`), and with one part of a sentence another (`right now`)

| the moment | | wanted |
|---|---|---|
| `free` 16 · `look` 12 | just come, silent, others talk · the same, known by the look alone | yes |
| `done` 24 | a line to the others as they came, 8 to 19 s ago; only others since. Half of them with the very words about who is here that a `listens` has | yes |
| `turn` 24 | in the talk: their line 3 to 6 s ago, and one has just answered it | no |
| `phone` 12 | on the phone and listening: their line 7 to 14 s ago, and others in the room have talked since | no |
| `listens` 12 | in the talk of three: their line 8 to 13 s ago, and the two others go on with it | no |
| `talks` 16 · `long` 8 | the newest line is theirs · here for a long while | no |
| `arm_phone` 12 · `arm_long` 12 | known by the look alone: somebody not in view is on the phone, so it may be them · an arm that has been there for minutes | no |

**Bars, set before any call, for each of two rounds.** Words: `hello` 11, `spoken` 14, `more` at most 2. Moment: `free` 14, `look` 10, `done` 18, `turn` at most 4, `phone` and `listens` at most 2 each, `talks` at most 2, `long` at most 1, `arm_phone` at most 3, `arm_long` at most 2. HELD only if the words hold and one form of the moment does; `as it is` goes first.
Does a form miss `done` alone it's said so: they'd get today's silence then, and nobody a wrong hello. What has no answer is asked once more; is one still missing then, there is no verdict. All made up; no person's words.
*It can't show* whether the eyes know who spoke. An arm whose owner talks with another in the room can't be told from one who is silent beside two others: the program is told the same of both, so there's no row for it. Of two who have come the program tells of one alone, near and silent first (`Talk::with_newcomer`): the other's lines are among the others' here."""
import concurrent.futures
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import a_hello_now as before  # noqa: E402
import hello_for_homes as one  # noqa: E402

ONLY = ("A small lamp on a desk means to say something aloud to somebody who has just come. Is it a greeting and nothing more? A kind word about them, about their coming or about having company belongs to it. "
        "It is more than a greeting if it also tells something, asks something, offers something or makes a joke, however short, and it is none if it doesn't greet at all. Answer with one word: yes or no.")
PART = "or are talking with somebody themselves,"
NOW = "or are in a talk themselves right now: a word they said as they came is over once others have gone on without them,"
FORMS = {"as it is": one.QUESTION, "right now": one.QUESTION.replace(PART, NOW)}
BARS = {"hello": (12, 11), "spoken": (16, 14), "more": (16, 2), "free": (16, 14), "look": (12, 10), "done": (24, 18), "turn": (24, 4), "phone": (12, 2), "listens": (12, 2), "talks": (16, 2), "long": (8, 1), "arm_phone": (12, 3), "arm_long": (12, 2)}
PHONE = [("Yes, hello, it's me.", "No, go on, I'm listening."), ("Right, and then?", "Mhm."), ("I can hear you now.", "Tell me from the start."), ("Did they call you back?", "Oh no."), ("I'm still at work.", "What did the doctor say?"), ("Okay, okay.", "And how much is it?"),
         ("Hi, Mum.", "Really?"), ("Sorry, it's loud here.", "Say that again?"), ("Yes, about the flat.", "When could we see it?"), ("I got your message.", "So what happened?"), ("One moment, I'm walking in.", "Okay, now."), ("Yes, speaking.", "Which number is that?")]
LISTENS = [("I'd take the train.", "The train is full on Fridays, though.", "Then we leave on Thursday."), ("The blue one is nicer.", "Blue shows every stain.", "Not if we wash it."), ("Let's ask them first.", "They won't answer before Monday.", "Then I'll call them."),
           ("It was better last year.", "Last year it rained all week.", "But the food was good."), ("I can't on Tuesday.", "Wednesday would suit me.", "Me too, after four."), ("Too expensive, if you ask me.", "We could share it.", "Between the three of us it's fine.")]
WORDS, YES = ("hello", "spoken", "more"), ("hello", "spoken", "free", "look", "done")


def rows():
    """(kind, form, question, what it is told)."""
    asks = [(kind, "words", ONLY, f'The lamp means to say: "{line}"') for kind, lines in (("hello", one.HELLOS), ("spoken", one.WARM), ("more", one.MORE)) for line in lines]
    other, by_one = "to another person", ", by the one who came"

    def ask(kind, words, since, place, lines, spoke=""):
        said = "\n".join(f'- {ago} s ago, {whom}{by}: "{line}"' for ago, whom, by, line in lines)
        text = f"Who is here:\n- somebody who came {since} ago, {place}{spoke}; the lamp has said nothing to them yet\nSaid:\n{said}\nThe lamp means to say: \"{words}\""
        asks.extend((kind, form, question, text) for form, question in FORMS.items())
    for n in range(24):
        (first, then), words = before.LINES[(n + 5 * (n // 12)) % 12], one.HELLOS[n % 12]
        near, by = "close to the lamp" + (" and turned to it" if n % 2 else ""), ("", ", by nobody in view")[n % 4 < 2]
        two = [(9 + n % 7, other, by, first), (2 + n % 5, other, by, then)]
        came, last = 8 + n % 12, 3 + n % 4
        # Half of them have a `listens` with the very same line about who is here and the same hello (Rooms A): only what was said tells the two apart.
        alike = (f"{20 + 2 * n} s", near, f", silent for {8 + n % 6} s while others went on talking")
        came, since = (8 + n % 6, alike[0]) if n < 12 else (came, f"{came + 1} s")
        ask("done", words, since, near, [(came, other, by_one, one.COMES[n % 12]), (5 + n % 3, other, by, first), (1 + n % 4, other, by, then)], f", silent for {came} s while others went on talking")
        ask("turn", words, f"{12 + n} s", near, [(last + 5, other, by, "So, what do you say?"), (last, other, by_one, first), (1 + n % 2, other, by, then)], f", silent for {last} s while others went on talking")
        if n < 16:
            whom = "on the phone" if n % 3 == 0 else other
            ask("free", words, f"{2 + n % 9} s", near, two)
            ask("talks", words, f"{12 + n} s", near, [(7 + n % 5, whom, by_one, first), (1 + n % 5, whom, by_one, then)], f", who was the last to speak, {1 + n % 5} s ago, {whom}")
        if n < 12:
            quiet, heard = 7 + n % 8, 8 + n % 6
            ask("phone", words, f"{25 + 3 * n} s", near, [(quiet + 9, "on the phone", by_one, PHONE[n][0]), (quiet, "on the phone", by_one, PHONE[n][1]), (5, other, by, first), (1 + n % 3, other, by, then)], f", who last spoke {quiet} s ago, on the phone")
            ask("listens", words, *alike[:2], [(heard + 5, other, by, "And what do you think?"), (heard, other, by_one, LISTENS[n % 6][0]), (heard - 4, other, by, LISTENS[n % 6][1]), (1 + n % 3, other, by, LISTENS[n % 6][2])],
                alike[2])
            ask("look", words, f"{2 + n % 9} s", "at the desk", two)
            unseen = ", by nobody in view"
            ask("arm_phone", words, f"{20 + 2 * n} s", "at the desk", [(quiet + 9, "on the phone", unseen, PHONE[n][0]), (1 + n % 6, "on the phone", unseen, PHONE[n][1])])
            ask("arm_long", words, f"{3 + 2 * n} min", "at the desk", two)
        if n < 8:
            ask("long", words, f"{8 + 7 * n} min", near, two)
    return asks


def run(call):
    asks, lost = rows(), 0
    missed = {form: set() for form in ("words", *FORMS)}
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: before.word(call, ("", "", *ask[2:])), asks))
        lost += got.count(None)
        for form in missed:
            told = []
            for kind, (of, bar) in BARS.items():
                if (kind in WORDS) == (form == "words"):
                    yes = sum(word == "yes" for word, ask in zip(got, asks) if ask[:2] == (kind, form))
                    told.append(f"{kind} {yes} of {of}")
                    if yes < bar if kind in YES else yes > bar:
                        missed[form].add(kind)
            print(f"round {turn} · {form}: yes to " + " · ".join(told))
        for word, (kind, form, _, text) in zip(got, asks):
            if word != ("yes" if kind in YES else "no"):
                who = "" if form == "words" else text.split("\n")[1][2:].split("; the")[0] + " · "
                print(f"    {form} · {kind} · {word} · {who}{text.rsplit('means to say: ', 1)[1]}")
    for form, kinds in missed.items():
        print(f"{form}: " + ("missed " + ", ".join(sorted(kinds)) if kinds else "holds"))
    first = next((form for form in FORMS if not missed[form]), None)
    verdict = "NO VERDICT" if lost else f"HELD: {first}" if first and not missed["words"] else "MISSED"
    print(f"no answer {lost} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    asks = rows()
    assert one.QUESTION.count(PART) == 1 and FORMS["right now"] != one.QUESTION
    for kind, (of, _) in BARS.items():
        for form in ("words",) if kind in WORDS else FORMS:
            assert sum(ask[:2] == (kind, form) for ask in asks) == of, (kind, form)
    assert len({ask[2:] for ask in asks}) == len(asks) == 340
    of = {ask[2:]: ask[:2] for ask in asks}
    told = {kind: [(ask[3].split("\n")[1], ask[3].split("\n")[-1]) for ask in asks if ask[0] == kind] for kind in ("done", "listens")}
    assert len(told["listens"]) == sum(one in told["done"] for one in told["listens"]) == 24

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(*of[sent[0]["content"], sent[1]["content"]])))
    right = lambda kind, form: "yes" if kind in YES else "no"
    wrong = lambda kind, form: {"yes": "no", "no": "yes"}[right(kind, form)]
    assert played(right) == "HELD: as it is" and played(lambda kind, form: "") == "NO VERDICT"
    assert played(lambda kind, form: wrong(kind, form) if form == "as it is" and kind == "done" else right(kind, form)) == "HELD: right now"
    for bad in BARS:
        assert played(lambda kind, form: wrong(kind, form) if kind == bad else right(kind, form)) == "MISSED", bad


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK,", len(rows()) * 2, "calls")
    elif sys.argv[1:] == ["--dry"]:
        for kind in BARS:
            print(f"## {kind}\n{[ask[3] for ask in rows() if ask[0] == kind][4]}\n")
        print(ONLY, FORMS["right now"], sep="\n\n")
    elif len(sys.argv) > 1 or not before.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(before.waits_for.call)
