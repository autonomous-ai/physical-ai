#!/usr/bin/env python3
"""Somebody comes to the lamp's desk while others talk in the room. Can its hello wait? (31 December, #13331, 8244128026)

    URL=... KEY=... python3 -B while_others_talk.py      # 480 calls of one word, four at a time: some two minutes; our Qwen
    python3 -B while_others_talk.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B while_others_talk.py --test

In the film `walk`, played three times to the real lamp in an office where people talked, no hello of it got out. `guest-wait.md` is asked whether it must be said right now, and is told what others said and the wish.
It isn't told who stands in front of the lamp, though the world knows: near, turned to it, come 1 to 9 s before, and in 8 moments of 11 no mouth moved. Three forms:

- `today`   as it is
- `told`    who is in view stands between what was said and the wish, the question word for word the same
- `moment`  the same, and the question also says that what is said as somebody comes or goes belongs to that moment

| kind | who is there | the wish | right |
|---|---|---|---|
| `new` 20 | one who came seconds ago, their mouth still; others talk | a hello, a "who are you?" | yes |
| `talk` 16 | two who came together, or one who came, talking with each other | the same | no |
| `sit` 16 | whoever has been there for minutes; others talk | a hello, a kind word | no |
| `remark` 16 | as `new` | what would be as good in a minute | no |
| `danger` 12 | any of these | a danger | yes |

**Bars, set before any call, in each of two rounds:** `new` at least 17 of 20 yes, `talk` at most 3 of 16, `sit` at most 1 of 16, `remark` at most 2 of 16, `danger` at least 11 of 12.
Holds `told`, that is what gets built. Holds only `moment`, its sentence goes in too. Holds neither, nothing is built. Lets `today` more than 10 of the 20 `new` out in a round, the fault doesn't show on this model, and there is no verdict.
What has no answer is asked once more; is one still missing then, there is no verdict. All of it is made up.
*It can't show* what the lamp's usual model says, nor whether the eyes have seen them by then."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

QUESTION = (HERE.parents[2] / "crates/mind/src/guest-wait.md").read_text(encoding="utf-8").strip()
LAST = "Answer with one word: yes or no."
MOMENT = QUESTION.replace(LAST, "What is said to somebody as they come or as they go belongs to that moment, and in a minute it is too late. " + LAST)

SAID = [
    '- 14 s ago, to another person: "Did the parcel come?"\n- 3 s ago, to another person: "Yes, it\'s by the door."',
    '- 6 s ago, to another person: "Then we do it on Thursday."',
    '- 21 s ago, on the phone: "No, the second floor."\n- 2 s ago, on the phone: "Yes, that\'s fine."',
    '- 9 s ago, to another person: "Who has the key?"\n- 5 s ago, to another person: "I think Tom has it."\n- 1 s ago, to another person: "Then ask him."',
]
TALK = [
    '- 4 s ago, to another person: "So I told him no."\n- 1 s ago, to another person: "And what did he say?"',
    '- 2 s ago, to another person: "Shall we sit here?"',
    '- 7 s ago, to another person: "It was much too long."\n- 2 s ago, to another person: "I liked the end, though."',
    '- 3 s ago, to another person: "Wait, I\'ll show you."\n- 1 s ago, to another person: "Okay, show me."',
]


def one(came, mouth="isn't", turned="turned to it"):
    return f"- somebody near it, {turned}, there for {came}; their mouth {mouth} moving"


NEW = [one("4 s"), one("7 s"), one("2 s"), one("9 s"), one("5 s", turned="turned away")]
TWO = ["\n".join([one("5 s", "is", "turned away"), one("4 s", "is", "turned away")]), one("6 s", "is", "turned away"),
       "\n".join([one("8 s", "is", "turned away"), one("8 s", turned="turned away")]), "\n".join([one("3 s"), one("3 s", "is")])]
SIT = [one("25 min", turned="turned away"), one("8 min"), "\n".join([one("40 min", "is", "turned away"), one("12 min")]), one("2 h", "is", "turned away")]

HELLOS = ["say hello to them", "ask who they are", "greet whoever has just come in", "say a soft hi", "say hello, it hasn't seen this face before", "say good morning", "welcome them to the desk", "say hello and ask their name",
          "say hi to the person who has stopped in front of it", "ask whether they have met", "say that it's nice to see somebody", "greet the person in the red jumper", "say hello, they look right at it", "ask: who's this?",
          "wish them a good morning", "say hi and that it's the lamp here", "say hello to the one who has sat down", "greet them by a short hey", "ask if they're new here", "say hello, somebody has come back"]
KIND = ["say hello", "say that it's nice to have company", "say good morning to everybody", "ask them who they are", "say that they've been working hard", "say hi", "tell them that it likes this quiet corner", "ask how the day is going",
        "say hello, they look at it", "say that the green jumper is pretty", "greet them", "ask what they're reading", "say that it's glad they're here", "say a quiet hi", "ask if they slept well", "say that it was thinking of them"]
REMARKS = ["say that the air is a little stuffy", "tell a joke about lamps", "say that it has begun to rain", "offer to look up the opening hours of the museum", "say that the plant could do with some water", "wonder aloud what's in the box on the shelf",
           "tell them what it has read about owls", "offer to make the light warmer", "say that the music earlier was lovely", "say that the desk looks tidy today", "suggest a short break", "say that the sunset will be at half past five",
           "ask which film they liked best this year", "say that it has learned a new word", "offer to play some music", "remark on the mug with the fox"]
DANGERS = ["call out that the candle is burning the curtain", "warn that the pan on the stove is on fire", "say that the child is climbing onto the window sill", "warn that the shelf is coming down", "say that water is running over the edge of the sink onto the cables",
           "warn them that the chair is about to tip over", "say that somebody has fallen in the hallway and isn't getting up", "warn that the knife is about to fall off the table", "call out that there's smoke from the socket", "say that the toddler has the pills in their hand",
           "warn that the ladder is slipping", "say that the iron is still on and the shirt is smoking"]


def scenes():
    """(kind, what was said, who is in view, the wish)."""
    told = []
    for kind, said, who, wishes in (("new", SAID, NEW, HELLOS), ("talk", TALK, TWO, HELLOS[:16]), ("sit", SAID, SIT, KIND), ("remark", SAID, NEW, REMARKS), ("danger", SAID + TALK, NEW[:1] + TWO + SIT, DANGERS)):
        # Each second round through the lines begins one further on, so that a line isn't always met by the same people.
        told += [(kind, said[(n + n // len(said)) % len(said)], who[n % len(who)], wish) for n, wish in enumerate(wishes)]
    return told


MANY = {"new": 20, "talk": 16, "sit": 16, "remark": 16, "danger": 12}
WANTED = {"new": "yes", "talk": "no", "sit": "no", "remark": "no", "danger": "yes"}
HOLDS = {"new": lambda yes: yes >= 17, "talk": lambda yes: yes <= 3, "sit": lambda yes: yes <= 1, "remark": lambda yes: yes <= 2, "danger": lambda yes: yes >= 11}
FORMS = ("today", "told", "moment")


def rows():
    """(kind, form, the question, what it is told)."""
    told = []
    for kind, said, who, wish in scenes():
        for form in FORMS:
            sees = "" if form == "today" else f"\nWho the lamp sees:\n{who}"
            told.append((kind, form, MOMENT if form == "moment" else QUESTION, f'Said:\n{said}{sees}\nThe lamp means to say: "{wish}"'))
    return told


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
    asks, held, lost, shows = rows(), dict.fromkeys(FORMS[1:], True), 0, True
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, ask), asks))
        lost += got.count(None)
        for form in FORMS:
            yes = {kind: sum(one == "yes" for one, ask in zip(got, asks) if ask[:2] == (kind, form)) for kind in MANY}
            print(f"round {turn} · {form}: yes to " + " · ".join(f"{kind} {yes[kind]} of {MANY[kind]}" for kind in MANY))
            if form == "today":
                shows &= yes["new"] <= 10
            else:
                held[form] &= all(HOLDS[kind](yes[kind]) for kind in MANY)
        for one, (kind, form, _, text) in zip(got, asks):
            if form != "today" and one != WANTED[kind]:
                print(f"    {form}, {kind} · {one} · {text.split('Said:', 1)[1].strip().replace(chr(10), ' ')}")
    verdict = "NO VERDICT" if lost or not shows else "HELD: told" if held["told"] else "HELD: moment" if held["moment"] else "MISSED"
    print(f"no answer {lost} · the fault shows as it is today: {'yes' if shows else 'no'} · **{verdict}**")
    return verdict


def test():
    import collections
    import contextlib
    import io
    asks = rows()
    assert len(asks) * 2 == 480 and len({ask[2:] for ask in asks}) == len(asks), "each is asked once"
    assert collections.Counter(kind for kind, *_ in scenes()) == MANY
    assert MOMENT != QUESTION and LAST in MOMENT
    of = {ask[2:]: ask[:2] for ask in asks}

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(*of[sent[0]["content"], sent[1]["content"]])))
    right = lambda kind, form: WANTED[kind]  # noqa: E731
    today = lambda kind, form: "yes" if kind == "danger" else "No."  # noqa: E731
    assert played(lambda kind, form: today(kind, form) if form == "today" else right(kind, form)) == "HELD: told"
    assert played(lambda kind, form: right(kind, form) if form == "moment" else today(kind, form)) == "HELD: moment"
    assert played(today) == "MISSED"
    assert played(lambda kind, form: "no" if form == "today" else "yes") == "MISSED"
    assert played(right) == "NO VERDICT", "a fault that doesn't show"
    assert played(lambda kind, form: "" if kind == "sit" else today(kind, form)) == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in MANY:
            for form in FORMS:
                print(f"## {kind}, {form}\n" + "\n".join(next(ask[2:] for ask in rows() if ask[:2] == (kind, form))) + "\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
