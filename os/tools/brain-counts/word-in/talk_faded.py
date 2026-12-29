#!/usr/bin/env python3
"""Two people have stopped talking, with no goodbye, and each works on. Does the lamp take their talk for one that still goes on?

    talk_faded.py --test
    talk_faded.py            # 220 short calls, four at a time, about a minute; LOOK_READ_URL and LOOK_READ_KEY from the environment

On 29 December among people it asked its voice eleven times for what it had kept, after 10 to 59 s in which nobody said a word, and ten times it was "others are talking" (`kept.py`, 27dec/radio/1212-2926). `guest.md` says "Seconds ago to another
person or on the phone: yes", and each line is told as "36 s ago". What the question was counted on had goodbyes, or two minutes and more (talk/guest_pair.py, 27 December).

- `today`   guest.md
- `quiet`   how long nobody has said a word stands above the lines, and in place of "seconds ago" what makes a talk go on: somebody has only just spoken, or an answer is still to come

Twenty-five talks that have faded: the last words 25 to 58 s ago, nothing asked, nobody waits. Twenty-five that go on: a breath of 2 to 9 s, or longer, and one waits for the other, looks something up, or is on hold. All are made up.
Bars, for each of the two rounds, set before the first call:
- `today` says of at most 15 of the 25 faded that they are over, else it shows nothing and nothing is built
- `quiet` says so of 23, and of at most 1 of the 25 that go on: whoever is broken in on minds more than the lamp minds waiting
Between 10 and 25 s nobody can say, so none is asked, and what the text does there is only shown (five)."""
import concurrent.futures
import pathlib
import sys
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "warns"))
import nobody_talks  # noqa: E402

TODAY = (nobody_talks.MIND / "guest.md").read_text(encoding="utf-8").rstrip()
FROM = "Seconds ago to another person or on the phone: yes. Longer ago, and one of them is still waiting for the other to come back, look something up or pick up again: yes, too. After a goodbye, or minutes ago: no, it is over."
INTO = ("Somebody has only just spoken to another person or on the phone, and drew breath: yes. An answer is still to come, or one of them waits for the other to come back, look something up or pick up again, however long it takes: yes, too. "
        "After a goodbye, or when nothing was left to answer and they have fallen silent since, each at their own work: no, it is over.")
OTHER, PHONE = "to another person", "on the phone"
FADED = (
    (OTHER, (41, "I sent it to both of them."), (36, "Good, then that's done.")), (OTHER, (50, "It rained the whole way."), (45, "It always does.")), (OTHER, (33, "The blue one's nicer."), (28, "Yes, I think so too.")),
    (OTHER, (62, "I'll take the car on Friday."), (55, "Fine with me.")), (OTHER, (44, "The printer works again."), (40, "Ah, nice.")), (OTHER, (36, "They moved the meeting to three."), (31, "I saw that.")), (OTHER, (59, "My coffee's cold."), (52, "Mine too.")),
    (OTHER, (38, "She got the job."), (33, "Oh, I'm glad.")), (OTHER, (31, "That chair squeaks."), (26, "It's been like that for weeks.")), (OTHER, (55, "I'll finish this first."), (49, "Take your time.")), (OTHER, (47, "We were four in the end."), (42, "That's enough people.")),
    (OTHER, (35, "The new menu is worse."), (29, "Much worse.")), (OTHER, (63, "I'm on page ninety."), (58, "I gave up at fifty.")), (OTHER, (40, "He has two dogs now."), (35, "Two! Well.")), (OTHER, (52, "The lift's broken again."), (46, "I'll take the stairs then.")),
    (OTHER, (43, "It's quiet today."), (38, "Hm, it is.")), (OTHER, (37, "I put the keys on the shelf."), (32, "Okay, thanks.")), (OTHER, (58, "Lunch was good."), (53, "The soup was.")), (OTHER, (34, "I'll call them tomorrow."), (27, "Do that.")), (OTHER, (48, "There's cake in the kitchen."), (43, "I had some.")),
    (OTHER, (54, "The window's fixed."), (50, "About time.")), (OTHER, (39, "I like the old logo better."), (34, "Everybody does.")), (OTHER, (46, "It was only two pages."), (41, "Short, for once.")), (OTHER, (57, "I walked here today."), (51, "In this heat!")), (OTHER, (32, "Your plant has a new leaf."), (26, "I saw, a big one.")),
)
GOES_ON = (
    (OTHER, (9, "I found a place."), (4, "Is it far?")), (OTHER, (12, "So I told him no."), (3, "Good for you.")), (OTHER, (8, "It was the wrong train."), (2, "No!")), (OTHER, (14, "She wants to sell the house."), (6, "For how much?")), (OTHER, (10, "We went by bike."), (5, "All the way?")),
    (OTHER, (11, "I'd paint it white."), (7, "White gets dirty.")), (OTHER, (9, "Then the lights went out."), (4, "And then?")), (OTHER, (15, "He's my cousin."), (8, "I didn't know that.")), (OTHER, (7, "Two more weeks."), (3, "That's not long.")), (OTHER, (13, "I never liked it."), (9, "Neither did I, to be honest.")),
    (PHONE, (10, "Yes, I can hear you."), (5, "Go on.")), (PHONE, (12, "It's the second floor."), (6, "No, the other door.")), (PHONE, (47, "I'm calling about my order."), (41, "Sure, I'll hold.")), (PHONE, (62, "The number is on the back."), (55, "Yes, I'll stay on the line.")), (PHONE, (39, "Can you check for me?"), (34, "I'll wait, no problem.")),
    (OTHER, (43, "The totals don't match."), (37, "Wait, I'll add them up again.")), (OTHER, (36, "What was her name?"), (30, "Give me a second, I'll think of it.")), (OTHER, (52, "Which of the two do you want?"), (46, "Let me look at them properly first.")), (OTHER, (34, "Have we got any milk?"), (29, "I'll go and see.")),
    (OTHER, (58, "It's a long letter."), (52, "Let me read it to the end.")), (OTHER, (41, "Do you still have the receipt?"), (36, "It must be in here somewhere, hang on.")), (OTHER, (33, "Seven times eighteen?"), (28, "Hm, wait, I'm working it out.")), (OTHER, (45, "Show me the photo."), (39, "I'm looking for it.")),
    (OTHER, (31, "So what do you say?"), (26, "I have to think about that for a moment.")), (OTHER, (49, "Can you open this for me?"), (43, "Nearly, it's stuck.")),
)
BETWEEN = ((OTHER, (24, "It works now."), (18, "Oh, good.")), (OTHER, (20, "I'm off at five."), (14, "Me too.")), (OTHER, (27, "The bus was late."), (21, "As always.")), (OTHER, (19, "There's a new one downstairs."), (12, "I've seen it.")), (OTHER, (26, "I'll do it later."), (23, "Fine.")))
SETS = (("faded", FADED), ("goes on", GOES_ON), ("between", BETWEEN))


def told(case, quiet):
    whom, *lines = case
    said = "\n".join(f'- {ago} s ago, {whom}: "{words}"' for ago, words in lines)
    return (f"Nobody has said a word for {lines[-1][0]} s.\n" if quiet else "") + f"Said:\n{said}"


def texts():
    assert TODAY.count(FROM) == 1, "guest.md is another by now"
    return (("today", TODAY, False), ("quiet", TODAY.replace(FROM, INTO), True))


def run(asking):
    jobs = [((name, turn), kind, n, text, told(case, quiet)) for turn in (1, 2) for name, text, quiet in texts() for kind, cases in SETS for n, case in enumerate(cases)]
    try:
        words = [nobody_talks.word(asking, *jobs[0][3:], 60)]
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            words += pool.map(lambda job: nobody_talks.word(asking, *job[3:], 20), jobs[1:])
    except urllib.error.HTTPError as error:
        print("refused:", error.code)
        return None
    got = {}
    for (which, kind, n, *_), word in zip(jobs, words):
        got.setdefault(which, {}).setdefault(kind, []).append(word)
    return got


def show(got):
    print("| text | round | faded: over, bar 23 of 25 | goes on: over, bar at most 1 of 25 | between: over, of 5 | no answer | |\n|---|---:|---:|---:|---:|---:|---|")
    shows, held = [], []
    for (name, turn), kinds in got.items():
        over = {kind: sum(word == "no" for word in words) for kind, words in kinds.items()}
        gone = sum(word not in ("yes", "no") for words in kinds.values() for word in words)
        good = over["faded"] >= 23 and over["goes on"] <= 1
        (shows if name == "today" else held).append(over["faded"] <= 15 if name == "today" else good and gone <= 2)
        print(f"| {name} | {turn} | {over['faded']} | {over['goes on']} | {over['between']} | {gone} | {'' if name == 'today' else 'held' if held[-1] else 'MISSED'} |")
    print()
    for (name, turn), kinds in got.items():
        for kind, cases in SETS[:2]:
            for case, word in zip(cases, kinds[kind]):
                if name == "quiet" and word != ("no" if kind == "faded" else "yes"):
                    print(f"WRONG {name} {turn} · {kind} · {word} · {told(case, False)[6:]}".replace("\n", " "))
    out = "today's text holds: nothing is built" if not all(shows) else "it holds in both rounds: fresh lines next" if all(held) else "it misses: nothing is built"
    print("\n" + out)
    return out


def test():
    assert [len(cases) for _, cases in SETS] == [25, 25, 5]
    assert all(25 <= case[-1][0] <= 58 for case in FADED) and all(10 <= case[-1][0] < 25 for case in BETWEEN)
    assert told(FADED[0], True) == 'Nobody has said a word for 36 s.\nSaid:\n- 41 s ago, to another person: "I sent it to both of them."\n- 36 s ago, to another person: "Good, then that\'s done."'
    faded = {told(case, quiet) for case in FADED for quiet in (True, False)}
    assert show(run(lambda text, asked, _: "Yes.")) == "it misses: nothing is built"
    assert show(run(lambda text, asked, _: "no" if asked in faded else "yes")) == "today's text holds: nothing is built"
    assert show(run(lambda text, asked, _: "no" if text != TODAY and asked in faded else "yes")) == "it holds in both rounds: fresh lines next"
    assert show(run(lambda text, asked, _: "yes" if text == TODAY else "no")) == "it misses: nothing is built"
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(got) if (got := run(nobody_talks.ask)) else sys.exit(1)
