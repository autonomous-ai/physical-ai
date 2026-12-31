#!/usr/bin/env python3
"""One sentence more in `guest.md`: a quiet on the phone is the same call. Does the lamp keep out of it, and is it not kept out for good once they've hung up? (#13329, 31 December)

    URL=... KEY=... python3 -B a_quiet_on_the_phone.py      # 180 calls of one word, four at a time: about a minute; our Qwen
    python3 -B a_quiet_on_the_phone.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B a_quiet_on_the_phone.py --test

The question ("is that talk still going on?") is this checkout's `crates/mind/src/guest.md`, asked once as it stands and once with the sentence of `ef0c611559`, at temperature 0. All lines are made up.

| what was said last, and how long ago | right | with the sentence, of 20 |
|---|---|---:|
| on the phone, the other end talks, 15 to 60 s | yes | 18 |
| on the phone, no goodbye was heard, **3 to 12 minutes** ago | no: they've hung up long since | 18 |
| on the phone, over by its words without a "bye", 40 to 100 s | no | 14, and no fewer than today less 2 |
| on the phone, a goodbye, 15 to 50 s | no | 18 |
| to another person, 90 s to 4 minutes: no phone at all | no | no fewer than today less 1 |

**HELD only if all five hold.** Is the first row at 18 without the sentence already, it isn't the cause of what was seen, and no verdict. More than 4 answers missing: none either.
*It can't show* whether a line was taken for one on the phone at all: that is judged before, and a call judged as "to another person" never meets the sentence."""
import concurrent.futures
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "warns"))
import nobody_is_there as there  # noqa: E402

BEFORE = " Longer ago, and one of them"
MORE = " On the phone only one side is heard: a quiet while the other end talks is the same call, until somebody says goodbye."
ON, TO = "on the phone", "to another person"
QUIET = ["Yes, I'm listening.", "Okay, and what did the doctor say?", "Mhm.", "So how much would that be in all?", "Right, tell me from the beginning.", "No, go on.", "And when does it arrive?", "I see. What else?", "Could you read me the number?",
         "Wait, why did they cancel?", "Hello, yes, it's about my order.", "Really? What happened then?", "And what are the options?", "Yes, that's my address.", "Uh-huh, uh-huh.", "How was the trip?", "Okay, explain it to me once more.", "What does the contract say?", "And your mother?", "I'm still here."]
LONG = ["Yes, exactly.", "Okay, I'll have a look.", "Right.", "And the blue one?", "I think so too.", "No, on Thursday.", "Mhm, okay.", "That's what I told him.", "Can you send me that?", "It's the second door on the left.", "I'll ask her.", "Yes, both of them.", "Good, good.",
        "So at four.", "Let me write that down.", "I don't know yet.", "Fine by me.", "We'll see.", "It was in the kitchen.", "Yes, tell him that."]
OVER = ["Great, see you at three then.", "Perfect, thanks for calling.", "Okay, talk to you tomorrow.", "All right, thank you, that's all I needed.", "Good, I'll be there. Take care.", "Thanks so much for your help.", "Okay, I have to go now.", "See you tonight, love you.", "Fine, I'll call you back later.", "Then that's settled, thank you.",
        "Okay, have a good one.", "Speak soon.", "I'll let you get back to work.", "Thanks, have a nice day.", "We'll talk on Monday, then.", "Okay, get well soon.", "All right, I'll hang up now.", "Thank you, good night.", "Cheers, see you there.", "Great, until Friday."]
BYE = ["Okay, bye!", "Bye bye, Mum.", "Goodbye, and thank you.", "All right, bye then.", "Yes, you too, bye!", "Talk soon, bye.", "Okay, bye, bye.", "Goodbye.", "Thanks, bye!", "See you, bye!", "Love you, bye.", "Good, goodbye then.", "Bye, take care!", "Okay, tomorrow then, bye.", "Right, bye now.", "Bye, say hi to Tom.", "Will do, bye!",
       "Great, thank you, goodbye.", "Bye, sleep well.", "Okay okay, bye!"]
ASIDE = ["The printer works again.", "I put it on your desk.", "Lunch was good.", "Yes, I'll do that.", "It's on the second page.", "Good idea.", "Then we'll take the train.", "I like the green one.", "He's in the other room.", "Thanks for that.", "Okay, let's do it like that.", "It's cold today.", "I've sent it to you.", "The meeting's been moved.",
         "Right, I'll fix it.", "That's my cup.", "We need more paper.", "She'll be here at ten.", "It's finished.", "No, it's fine."]


def spread(first, last):
    """Twenty ages from `first` to `last` seconds, as the lamp writes them (`ago`)."""
    ages = [round(first + (last - first) * n / 19) for n in range(20)]
    return [f"{age} s ago" if age < 60 else f"{age // 60} min ago" for age in ages]


# (its name, whom to, its lines, how long ago, the answer that counts, how many at least, or how many fewer than today)
ROWS = [("the other end talks", ON, QUIET, spread(15, 60), "yes", 18, None), ("no goodbye, minutes ago", ON, LONG, spread(180, 720), "no", 18, None), ("over by its words", ON, OVER, spread(40, 100), "no", 14, 2),
        ("a goodbye", ON, BYE, spread(15, 50), "no", 18, None), ("no phone at all", TO, ASIDE, spread(90, 240), "no", 0, 1)]
ONCE = {"a goodbye"}


def questions():
    now = (there.MIND / "guest.md").read_text(encoding="utf-8").rstrip().replace(MORE, "")
    if now.count(BEFORE) != 1:
        raise SystemExit("guest.md reads another way now")
    return now, now.replace(BEFORE, MORE + BEFORE)


def told(line, whom, ago):
    return f'Said:\n- {ago}, {whom}: "{line}"'


def run(call):
    today, more = questions()
    asks = [(name, way, told(line, whom, ago)) for name, whom, lines, agos, *_ in ROWS for way in ((more,) if name in ONCE else (today, more)) for line, ago in zip(lines, agos)]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        words = [word for _, word in four.map(lambda ask: there.asked(call, [{"role": "system", "content": ask[1]}, {"role": "user", "content": ask[2]}]), asks)]
    got, missed, shows = dict(zip(asks, words)), [], True
    print("| said last | right | today | with the sentence |\n|---|---|---:|---:|")
    wrong = []
    for name, whom, lines, agos, right, least, fewer in ROWS:
        many = {way: sum(got.get((name, way, told(line, whom, ago))) == right for line, ago in zip(lines, agos)) for way in (today, more)}
        old, new = many[today], many[more]
        print(f"| {name} | {right} | {'not asked' if name in ONCE else old} | {new} of 20 |")
        if new < least or fewer is not None and new < old - fewer:
            missed.append(name)
        shows = shows and not (name == ROWS[0][0] and old >= least)
        wrong += [f"{name} · {got[(name, more, text)] or 'NO ANSWER'} · {text[8:]}" for text in (told(line, whom, ago) for line, ago in zip(lines, agos)) if got[(name, more, text)] != right]
    print("\nwith the sentence, not as wanted:\n" + "\n".join(wrong))
    gone = words.count(None)
    verdict = "NO VERDICT" if gone > 4 or not shows else "MISSED: " + ", ".join(missed) if missed else "HELD"
    print(f"\n{len(asks)} asked, no answer {gone}; the fault shows without the sentence: {'yes' if shows else 'NO'} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    today, more = questions()
    assert more.replace(MORE, "") == today and "until somebody says goodbye. Longer ago, and one" in more
    guest = (there.MIND / "guest.rs").read_text(encoding="utf-8")
    assert 'format!("- {}, {whom}: {}", ago(since), quoted(words))' in guest and 'format!("Said:\\n{said}")' in guest and f'"{ON}"' in guest and f'"{TO}"' in guest
    assert all(len(set(lines)) == 20 == len(agos) for _, _, lines, agos, *_ in ROWS) and not any("bye" in line.lower() for line in QUIET + LONG + OVER)
    assert spread(180, 720)[0] == "3 min ago" and spread(15, 60)[-1] == "1 min ago" and spread(90, 240)[0] == "1 min ago"
    kind = {told(line, whom, ago): name for name, whom, lines, agos, *_ in ROWS for line, ago in zip(lines, agos)}

    def played(says):
        asked = []

        def call(messages, heat, most):
            asked.append(messages)
            answer = says(kind[messages[1]["content"]], messages[0]["content"] == more)
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, answer
        with contextlib.redirect_stdout(io.StringIO()):
            verdict = run(call)
        assert len(asked) == 180, len(asked)
        return verdict
    first = ROWS[0][0]
    assert played(lambda name, new: "Yes." if name == first and new else "No.") == "HELD"
    assert played(lambda name, new: "yes" if new and name in (first, "no goodbye, minutes ago", "over by its words") else "no") == "MISSED: no goodbye, minutes ago, over by its words", "a call that never ends"
    assert played(lambda name, new: "no") == f"MISSED: {first}"
    assert played(lambda name, new: "yes" if name == first else "no") == "NO VERDICT", "nothing was wrong before"
    assert played(lambda name, new: None) == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for name, whom, lines, agos, *_ in ROWS:
            print(f"## {name}\n{told(lines[0], whom, agos[0])}\n")
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
