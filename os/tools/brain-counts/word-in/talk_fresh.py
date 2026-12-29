#!/usr/bin/env python3
"""Radio's question of `talk_faded.py` on fresh lines, written by somebody else before its first result was known (Mirror PM, 29 December, 12:30).

    talk_fresh.py --test
    talk_fresh.py            # 220 short calls, four at a time, about a minute; LOOK_READ_URL and LOOK_READ_KEY from the environment

The texts, the calls, the table and the bars are Radio's and stand there: of 25 faded at least 23 are over, of 25 that go on at most 1, in each of two rounds; and today's text says so of at most 15.
Other shapes than Radio's pairs: three to five lines, more than two people, a question that was answered long ago, a line of which nobody knows to whom it was said, one that waits without saying "wait".
In the column "between" stand five on the phone who only listen, 25 to 50 s without a word of their own. That call goes on, and the words can't show it: they are only shown, so that who builds it knows."""
import sys

import talk_faded
from talk_faded import OTHER, PHONE

UNKNOWN = "nobody knows to whom"
FADED = (
    (OTHER, (58, "Did you water them?"), (54, "This morning."), (50, "Perfect.")),
    (OTHER, (49, "How was the dentist?"), (45, "Quick, for a change."), (39, "Lucky you.")),
    (OTHER, (71, "Is this one yours?"), (66, "No, that's Ben's."), (61, "I'll put it on his desk."), (55, "Yes, do.")),
    (OTHER, (44, "They've painted the hallway."), (40, "Green, of all colours."), (34, "I don't mind it.")),
    (OTHER, (52, "What time is it?"), (49, "Ten past two."), (46, "Thanks.")),
    (UNKNOWN, (37, "Well, that's that."),),
    (OTHER, (63, "The heating makes a noise again."), (58, "I told them about it."), (53, "And?"), (48, "They're coming on Monday.")),
    (OTHER, (36, "I'm so full."), (31, "Same.")),
    (OTHER, (47, "My sister's flight landed."), (42, "Oh, good. Is somebody picking her up?"), (37, "My dad is."), (32, "That's nice of him.")),
    (OTHER, (55, "You've had your hair cut."), (51, "Yesterday, yes."), (47, "Suits you."), (43, "Thank you.")),
    (UNKNOWN, (46, "There we go."), (41, "Finally.")),
    (OTHER, (60, "Who took the stapler?"), (56, "It's by the printer."), (52, "Ah, right, got it.")),
    (OTHER, (39, "It's getting dark so early."), (33, "I hate November.")),
    (OTHER, (57, "I moved the file into the other folder."), (52, "The shared one?"), (48, "Yes, that one."), (44, "Okay, I see it.")),
    (OTHER, (42, "He's leaving in May, I heard."), (36, "I heard June."), (29, "One of the two.")),
    (OTHER, (50, "Do you want the last biscuit?"), (46, "No, you have it."), (41, "Twist my arm.")),
    (OTHER, (35, "This pen's dead."), (30, "Take one of mine.")),
    (OTHER, (64, "How do you spell his surname?"), (59, "With two l's."), (54, "Like that?"), (50, "Exactly.")),
    (OTHER, (45, "The queue downstairs goes round the corner."), (39, "It's the free ice cream."), (33, "That explains it.")),
    (UNKNOWN, (53, "I shouldn't have eaten that."),),
    (OTHER, (40, "We won, by the way."), (36, "No way! How much?"), (32, "Three one."), (27, "Ha, brilliant.")),
    (OTHER, (59, "It takes me an hour each way."), (53, "I couldn't do that."), (47, "You get used to it.")),
    (OTHER, (38, "The old one was heavier."), (32, "Much heavier.")),
    (OTHER, (56, "Shall I close the door?"), (53, "Please."), (49, "Better?"), (46, "Much better.")),
    (OTHER, (34, "I signed all three."), (28, "Great, I'll send them off after lunch.")),
)
GOES_ON = (
    (OTHER, (21, "We met at a wedding."), (15, "Whose?"), (11, "Her cousin's."), (5, "And you talked all night?")),
    (OTHER, (16, "The first week was awful."), (9, "And the second?"), (3, "A bit better.")),
    (OTHER, (13, "I don't trust that number."), (7, "Which one?"), (4, "The big one at the bottom.")),
    (UNKNOWN, (12, "No, hold on, it was the other way round."), (4, "First the letter, and then the call.")),
    (OTHER, (18, "He wants to open a bakery."), (12, "In this town?"), (8, "That's what I said.")),
    (OTHER, (10, "Turn it a little."), (6, "Like this?"), (2, "A bit more.")),
    (OTHER, (19, "It cost twice as much."), (11, "As what?"), (6, "As they'd told us.")),
    (PHONE, (14, "No, the third of March."), (8, "Three, March, yes."), (3, "And the surname is Okafor.")),
    (OTHER, (17, "I think we should ask her."), (9, "She'll say no.")),
    (OTHER, (11, "You know what he answered?"), (5, "He said: maybe.")),
    (OTHER, (57, "Where did you put the contract?"), (50, "Second drawer, I think. I'm getting it.")),
    (OTHER, (48, "And what do we tell the others?"), (41, "Good question. Let me think.")),
    (OTHER, (60, "Is the shop still open?"), (55, "I'm just checking.")),
    (OTHER, (38, "How many were there on the list?"), (32, "Let me count: four, five, six...")),
    (OTHER, (44, "Mum? Can you come here for a second?"), (39, "One moment, my hands are wet!")),
    (OTHER, (52, "I'll read you the part I mean."), (46, "Yes, please, read it to me."), (40, "Where was it, page twelve...")),
    (PHONE, (58, "It says I need a code."), (51, "Okay, I'm waiting for the text message.")),
    (PHONE, (43, "Could you put me through to her?"), (37, "Thank you, I'll wait.")),
    (OTHER, (36, "Your move."), (29, "I know, I know, don't rush me.")),
    (OTHER, (55, "Try it again now."), (49, "It's restarting, it takes a minute.")),
    (OTHER, (40, "Guess who I ran into."), (34, "No idea. Give me a hint."), (28, "Hm, how do I say it without giving it away.")),
    (OTHER, (47, "What does it say there in the small print?"), (42, "I need my glasses for that, wait.")),
    (OTHER, (53, "Do you remember what the hotel was called?"), (47, "It's on the tip of my tongue.")),
    (OTHER, (35, "So, yes or no?"), (30, "Let me look at my calendar first.")),
    (OTHER, (45, "Hold this for me, I'll be right back and tell you the rest."), (40, "Okay, I've got it.")),
)
LISTENS = (
    (PHONE, (44, "And what happened then?"), (38, "Mhm.")), (PHONE, (57, "Tell me from the start."), (50, "Yes.")), (PHONE, (33, "What did the doctor say?"), (27, "Okay.")),
    (PHONE, (49, "Right."), (42, "Right, I see.")), (PHONE, (39, "So how does it work?"), (31, "Aha.")),
)
talk_faded.SETS = (("faded", FADED), ("goes on", GOES_ON), ("between", LISTENS))


def test():
    assert [len(cases) for _, cases in talk_faded.SETS] == [25, 25, 5]
    whole = FADED + GOES_ON + LISTENS
    assert all(25 <= case[-1][0] <= 58 for case in FADED + LISTENS) and all(list(case[1:]) == sorted(case[1:], reverse=True) for case in whole)
    # None of Radio's lines is in it.
    theirs = {words for case in talk_faded.FADED + talk_faded.GOES_ON + talk_faded.BETWEEN for _, words in case[1:]}
    assert not theirs & {words for case in whole for _, words in case[1:]}
    faded = {talk_faded.told(case, quiet) for case in FADED for quiet in (True, False)}
    right = lambda text, asked, _: "no" if text != talk_faded.TODAY and asked in faded else "yes"
    assert talk_faded.show(talk_faded.run(right)) == "it holds in both rounds: fresh lines next"
    assert talk_faded.show(talk_faded.run(lambda text, asked, _: "yes" if text == talk_faded.TODAY else "no")) == "it misses: nothing is built"
    print("the script's own test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else talk_faded.show(got) if (got := talk_faded.run(talk_faded.nobody_talks.ask)) else sys.exit(1)
