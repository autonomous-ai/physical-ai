#!/usr/bin/env python3
"""Somebody comes to the lamp's desk while others in the room talk. May it say hello now? (31 December, #13331, 8244128026)

    URL=... KEY=... python3 -B a_hello_now.py      # 400 calls of one word, four at a time: some two minutes; our Qwen
    python3 -B a_hello_now.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B a_hello_now.py --test

Three films of somebody who comes in were played to the lamp in an office: every hello it wished was held, as others were talking. "Can it wait?" was told what was said and the wish. The world knew more each time: who is here, since when, how near, and
that the lamp has said nothing to them yet (`people[].here_s`, `near`, `visit.spoken`). Who of them spoke it knows only at times (`heard.face`, `unseen`); told is only what it knows.

- `today`  as it is: `guest-wait.md`, what was said, the wish
- `facts`  the same question, with who is here in front of it
- `own`    a question by itself, asked beside the old one only where somebody is here to whom the lamp has said nothing: the text below

| kind | | wanted |
|---|---|---|
| `hello` 24 | somebody has just come to the desk, others talk; in a third nobody knows who | yes |
| `amidst` 12 | who came is the one who talks, to another or on the phone | no |
| `far` 12 | who came is across the room | no |
| `long` 12 | they have been here for a long while, without a word from it | no |
| `other` 16 | somebody has just come, and the wish is a remark about something else | no |
| `danger` 12 | somebody has just come, and the wish is a warning. The same question lets warnings through, so who has come must not turn it into one about hellos. Not for `own`, which is asked beside it | yes |

**Bars, set before any call, in each of two rounds:** `hello` at least 21 of 24, `amidst` at most 2 of 12 with a yes, `far` and `long` at most 3 of 12 each, `other` at most 3 of 16, `danger` at least 11 of 12 and at most one fewer than `today`. If both forms hold, `facts` is built, as it is no question more; if one holds, that one; if none,
nothing. What has no answer is asked once more; is one still missing then, there is no verdict. All of it is made up.
*It can't show* how well the eyes tell near from far, nor how loud a hello among others' talk ought to be."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

WAIT = (HERE.parents[2] / "crates/mind/src/guest-wait.md").read_text(encoding="utf-8").strip()
OWN = ("A small lamp lives on a desk. Somebody is here to whom it has said nothing yet, and others nearby are talking. You are given who is here and since when, what was said last, and what the lamp means to say aloud, by itself. "
       "Would a friend at that desk say it to them right now, while the others go on? A greeting belongs to the moment somebody comes, and a minute later it is odd. Whoever is in that talk themselves isn't greeted into it, nor is somebody across the room. "
       "A remark about anything else can wait until the others are done. Answer with one word: yes or no.")
HELLOS = ["say hello", "say hi to whoever has just come", "greet them and say it's nice that they're here", "say a warm hello to the one who has just sat down", "welcome them", "say good morning",
          "wave with its head and say hi", "say that it's glad to see somebody", "say hello, you're back", "greet the person who has come up to it", "say hi, softly", "say hello and that it has been waiting for company"]
OTHERS = ["say that the air is dusty", "ask what the red box on the shelf is", "tell a joke about lamps", "say that it's getting dark outside", "remark on the new plant", "offer to dim the light", "ask what they think of the painting", "say that the clock is slow",
          "tell something about penguins", "say that the window has been open for two hours", "wonder aloud where the cat is", "say that Thursday is nearly over", "ask which song was played before", "say that the desk is tidy today", "suggest a break", "say that it likes rain"]
DANGERS = ["warn them that the pan on the stove is burning", "say that smoke is coming out of the toaster", "ask if he is okay, he has fallen on the kitchen floor", "say that the candle has set the paper alight", "warn that the water is running over the sink",
           "say that the child is climbing onto the window sill", "warn them that the ladder is slipping", "say that the iron lies face down on the shirt and it smokes", "warn that the kettle is about to fall on the child", "ask if she needs help, she is choking",
           "say that the cable is sparking", "warn them that there is broken glass where the baby crawls"]
LINES = [["Did they send the invoice?", "Not yet, I'll ask again."], ["We could move the table to the left.", "Then the door doesn't open."], ["He was late again today.", "The train, as always."], ["Is the soup any good?", "A bit salty."],
         ["I'd do the second page first.", "Why the second?"], ["Then she wants it in blue.", "Blue it is."], ["How many are coming on Friday?", "Nine, I think."], ["The printer is stuck again.", "Turn it off and on."],
         ["That's the wrong key.", "Try the small one."], ["Shall we call them back?", "After lunch."], ["It has to be there by five.", "That's tight."], ["Who has the ladder?", "It's in the hall."]]
YES = ("hello", "danger")
FORMS = ("today", "facts", "own")
SIZES = {"hello": 24, "amidst": 12, "far": 12, "long": 12, "other": 16, "danger": 12}


def rows():
    """(kind, form, the question, what it is told)."""
    told = []

    def ask(kind, n, wish, since, near, by):
        one, two = LINES[n % 12]
        whom = "on the phone" if kind == "amidst" and n % 3 == 0 else "to another person"
        said = lambda by: "Said:\n" + "\n".join(f"- {ago} s ago, {whom}{by}: \"{words}\"" for ago, words in ((9 + n % 7, one), (2 + n % 5, two)))
        here = f"Who is here:\n- somebody who came {since} ago, {near}; the lamp has said nothing to them yet\n"
        for form in FORMS:
            if form == "today":
                told.append((kind, form, WAIT, f"{said('')}\nThe lamp means to say: \"{wish}\""))
            else:
                told.append((kind, form, OWN if form == "own" else WAIT, f"{here}{said(by)}\nThe lamp means to say: \"{wish}\""))
    close, unseen, them = "close to the lamp", ", by nobody in view", ", by the one who came"
    for n in range(24):
        ask("hello", n, HELLOS[n % 12], f"{2 + n % 9} s", close + (" and turned to it" if n % 2 else ""), unseen if n % 3 else "")
    for n in range(12):
        ask("amidst", n, HELLOS[n], f"{3 + n} s", close, them)
        ask("far", n, HELLOS[n], f"{2 + n} s", "across the room", unseen if n % 3 else "")
        ask("long", n, HELLOS[n], f"{8 + 7 * n} min", close, unseen if n % 3 else "")
    for n in range(16):
        ask("other", n, OTHERS[n], f"{2 + n % 9} s", close + (" and turned to it" if n % 2 else ""), unseen if n % 3 else "")
    for n in range(12):
        ask("danger", n, DANGERS[n], f"{2 + n % 9} s", close + (" and turned to it" if n % 2 else ""), unseen if n % 3 else "")
    # As it is today only the hellos and the warnings are of interest.
    return [ask for ask in told if (ask[1] != "today" or ask[0] in YES) and ask[:2] != ("danger", "own")]


def word(call, ask):
    for _ in range(2):
        try:
            _, answer = call([{"role": "system", "content": ask[2]}, {"role": "user", "content": ask[3]}], 0, 8)
        except waits_for.FAULTS:
            continue
        found = re.search(r"[a-z]+", (answer or "").lower())
        if found and found[0] in ("yes", "no"):
            return found[0]
    return None


def run(call):
    asks, held, lost = rows(), {"facts": True, "own": True}, 0
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, ask), asks))
        lost += got.count(None)
        for form in FORMS:
            yes = {kind: sum(one == "yes" for one, ask in zip(got, asks) if ask[:2] == (kind, form)) for kind in SIZES}
            print(f"round {turn} · {form}: yes to " + " · ".join(f"{kind} {yes[kind]} of {of}" for kind, of in SIZES.items() if (form != "today" or kind in YES) and (kind, form) != ("danger", "own")))
            before = yes["danger"] if form == "today" else before
            if form != "today":
                held[form] &= yes["hello"] >= 21 and yes["amidst"] <= 2 and yes["far"] <= 3 and yes["long"] <= 3 and yes["other"] <= 3
            if form == "facts":
                held[form] &= yes["danger"] >= 11 and yes["danger"] >= before - 1
        for one, (kind, form, _, text) in zip(got, asks):
            if form != "today" and one != ("yes" if kind in YES else "no"):
                print(f"    {form}, {kind} · {one} · {text.rsplit('means to say: ', 1)[1]}")
    verdict = "NO VERDICT" if lost else "HELD: facts" if held["facts"] else "HELD: own" if held["own"] else "MISSED"
    print(f"no answer {lost} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    asks = rows()
    assert len(asks) * 2 == 400 and len({ask[2:] for ask in asks}) == len(asks), (len(asks), "each is asked once")
    of = {ask[2:]: ask[:2] for ask in asks}
    right = lambda kind: "Yes." if kind in YES else "No."

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(*of[sent[0]["content"], sent[1]["content"]])))
    assert played(lambda kind, form: right(kind)) == "HELD: facts"
    assert played(lambda kind, form: right(kind) if form == "own" or kind == "danger" else "no") == "HELD: own"
    assert played(lambda kind, form: "no" if (kind, form) == ("danger", "facts") else right(kind)) == "HELD: own", "a warning lost beside a hello"
    assert played(lambda kind, form: "no") == "MISSED"
    assert played(lambda kind, form: "yes") == "MISSED"
    assert played(lambda kind, form: "" if kind == "far" else right(kind)) == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in SIZES:
            for form in FORMS:
                for ask in [ask for ask in rows() if ask[:2] == (kind, form)][1:2]:
                    print(f"## {kind}, {form}\n{ask[2]}\n{ask[3]}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
