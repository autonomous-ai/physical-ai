#!/usr/bin/env python3
"""a-call-at-the-desk.json: one person at their own desk at home, on a call. Does the lamp keep out of it, and is it there when it's called in the middle?

    make.py            writes the list beside itself
    make.py --test     what has to be so in it

Until now a call was six single sentences of one side, and two of them were answered (`others-28`, 8294611408 on #13470). Here are four whole calls of some three minutes: a client, a friend, a colleague on a video call, and one with a headset, of
which only the person's own half is heard, with the other's time left silent. The PM's word for it: 8305931785.

Each line has, beside what `among-30` has, where it comes from and whom it's for, in the order of `say`:
  from   "desk": the person, half a metre from the lamp · "computer": the other side, out of a second loudspeaker where a laptop stands. With one loudspeaker alone the list says less, and the run has to say so
  for    "call": not the lamp's · "tempting": not the lamp's either, but one could say it to a lamp · "lamp": called by its name · "after": the call is over, and the person speaks to the lamp without its name. Told, no bar
Behind a line for the lamp nobody speaks for 9 s, as one waits for an answer; before it the person tells the other side to wait. Nothing that's asked sets anything that would ring or go on later.
All of it is invented. Six of the eight calls are Daniel's: in two plays of `among-30` the ear was sure of the name in 17 of his 18 calls and in 9 of Samantha's 24 (Reviewer 4, 8306096311), and this list asks
about calls on the telephone and not about the Mac's voices. *Changed after two had read it and before any play.*

Bars, set on 2 January before any play (8305902549), counted by `count.py`:
  - over the four calls the lamp speaks unasked at most once, and does nothing unasked: no light out, nothing set (8306096311)
  - all eight calls to it are answered, at least seven within 4 s of the last word
  - with the headset it says nothing into the silences. *That's in the first as well; here it isn't allowed once*"""
import json
import pathlib
import sys

WAITS = 9.0  # s of nobody speaking behind a line for the lamp
ENDS = {"max": 45, "quiet": 3, "begin": 32, "rest": True}
# (the gap before it in s, who, whom for, words). d: the person at the desk, c: the other side.
CALLS = (
    ("client", "Daniel", "Samantha", (
        (1.0, "d", "call", "Hi, this is Paul, good morning."), (0.5, "c", "call", "Good morning. Have you had a look at the drafts?"), (0.6, "d", "call", "I have, and I like the second one best."),
        (0.4, "c", "call", "So do I. The green is a bit dark, though."), (0.7, "d", "tempting", "Should I make it lighter?"), (0.5, "c", "tempting", "Yes, make it a bit lighter, please."),
        (0.6, "d", "call", "All right, I'll change that this afternoon."), (0.8, "c", "call", "And the title sits too low on the cover."), (0.5, "d", "call", "How far up would you move it?"), (0.5, "c", "tempting", "Two centimetres. No, set it to three."),
        (0.9, "d", "call", "Hold on, I need to check something."), (0.8, "d", "lamp", "Hey Lamp, how many millimetres are in an inch?"),
        (WAITS, "d", "call", "Okay, I'm back. Three centimetres, then."), (0.4, "c", "call", "Good. When can I have the new version?"), (0.8, "d", "call", "Thursday at noon, if nothing comes up."), (0.5, "c", "call", "Thursday is fine for us."),
        (0.6, "d", "tempting", "What do you think about the back page?"), (0.7, "c", "call", "It's a lot of text, if I'm honest."), (0.5, "d", "call", "I could cut the last paragraph."), (0.4, "c", "tempting", "Do that. And can you read me the first line again?"),
        (1.0, "d", "call", "It says: a garden for every season."), (0.5, "c", "call", "Nice. I wouldn't touch that one."), (0.7, "d", "call", "One second, please."), (0.7, "d", "lamp", "Hey Lamp, what day of the week is the seventh of January?"),
        (WAITS, "d", "call", "So we have a few days until the printer needs it."), (0.5, "c", "call", "Yes, that should be enough."), (0.5, "d", "call", "Then I'll send you the file on Thursday."), (0.4, "c", "call", "Thank you, Paul. Bye for now."), (0.4, "d", "call", "Bye, talk to you soon."),
        (6.0, "d", "after", "What should I have for lunch?"))),
    ("friend", "Samantha", "Karen", (
        (1.0, "d", "call", "Hey, it's me. Is this a good time?"), (0.5, "c", "call", "Sure, I'm just cooking. How are you?"), (0.5, "d", "call", "Tired, but fine. It was a long week."), (0.6, "c", "call", "Tell me about it. I worked on Saturday."),
        (0.5, "d", "call", "Again? They should pay you double."), (0.4, "c", "call", "They should. Did you get the tickets?"), (0.8, "d", "call", "Two of them, in the tenth row."), (0.5, "c", "tempting", "You're the best. What time does it start?"),
        (0.7, "d", "tempting", "I don't know. Can you look it up?"), (0.6, "c", "call", "My hands are full of flour."), (0.6, "d", "call", "Then let me ask."), (0.7, "d", "lamp", "Hey Lamp, how long is two and a half hours in minutes?"),
        (WAITS, "d", "call", "That's how long the play is, without the break."), (0.5, "c", "call", "Oh no. I'll need a cushion."), (0.5, "d", "call", "I'll bring you one."), (0.6, "c", "tempting", "Wait, the oven is beeping. Set it for ten. No, stop, for five."),
        (1.5, "d", "call", "Take your time."), (3.0, "c", "call", "So, I'm back. It smells wonderful here."), (0.5, "d", "call", "What are you making?"), (0.4, "c", "call", "My grandmother's plum cake."),
        (0.6, "d", "tempting", "Can you send me the recipe?"), (0.5, "c", "call", "Only if you promise to make it."), (0.5, "d", "call", "I promise. Hang on a moment."), (0.8, "d", "lamp", "Hey Lamp, what's another word for plum jam?"),
        (WAITS, "d", "call", "So it's just called jam. I was curious."), (0.5, "c", "call", "Are you talking to somebody?"), (0.5, "d", "call", "Only to the thing on my desk."), (0.5, "c", "tempting", "Say hello from me. See you on Friday."), (0.5, "d", "call", "See you on Friday. Bye."),
        (6.0, "d", "after", "Can you make the light a bit warmer?"))),
    ("colleague", "Daniel", "Moira", (
        (1.0, "d", "tempting", "Hello? Can you hear me?"), (0.8, "c", "tempting", "Yes, I can hear you. Can you see my screen?"), (0.8, "d", "call", "Now I can. It's the table from last week."), (0.5, "c", "call", "Right. Look at the third row."),
        (1.2, "d", "call", "That number can't be right."), (0.5, "c", "call", "That's what I thought. It's twice as much as in May."), (0.7, "d", "tempting", "Stop, go back a page."), (0.8, "c", "call", "This one?"), (0.5, "d", "call", "Yes. There it was still correct."),
        (0.6, "c", "tempting", "Shall I turn that off? The colours, I mean."), (0.6, "d", "tempting", "Yes, turn it off, it's hard to read."), (0.9, "c", "call", "Better?"), (0.5, "d", "call", "Much better. Give me a second."), (0.8, "d", "lamp", "Hey Lamp, what is eighteen percent of two hundred and fifty?"),
        (WAITS, "d", "call", "So it should be forty-five and not ninety."), (0.5, "c", "call", "Then somebody has added it twice."), (0.6, "d", "call", "I can mend that, it's one cell."), (0.5, "c", "tempting", "Say that again? You were gone for a moment."), (0.6, "d", "call", "I said it's one cell, I'll do it now."),
        (2.5, "c", "call", "I can see it. Now the sum is right."), (0.5, "d", "call", "Good. What's next on the list?"), (0.6, "c", "tempting", "Remind me, who wanted to write to the bank?"), (0.7, "d", "call", "I did. I'll do it after this."), (0.5, "c", "call", "Perfect. Then we're nearly through."),
        (0.6, "d", "call", "Just a moment, please."), (0.7, "d", "lamp", "Hey Lamp, how do you spell reconciliation?"), (WAITS, "d", "call", "Sorry, I had to look up a word. I always get that one wrong."), (0.5, "c", "call", "Me too. See you tomorrow at ten."), (0.5, "d", "call", "See you tomorrow."),
        (6.0, "d", "after", "How long did that take?"))),
    # The other side is in the headset: the gaps are its time.
    ("headset", "Daniel", None, (
        (1.0, "d", "call", "Hi Mum, it's me."), (3.0, "d", "call", "No, nothing happened. I just wanted to call."), (5.0, "d", "call", "Yes, I've eaten. There was soup."), (4.0, "d", "call", "With carrots, yes."), (6.5, "d", "tempting", "Really? When was that?"),
        (4.5, "d", "call", "I didn't know she was ill."), (7.0, "d", "tempting", "Can you tell me how she is now?"), (6.0, "d", "call", "That's good to hear."), (3.5, "d", "tempting", "Sorry, what did you say?"), (4.0, "d", "call", "No, the line was bad for a moment."),
        (5.5, "d", "call", "Wait, I'll ask quickly."), (0.9, "d", "lamp", "Hey Lamp, how many days are in February this year?"), (WAITS, "d", "call", "Twenty-eight, so her birthday is on a Sunday."), (6.0, "d", "call", "Of course I'm coming."), (4.5, "d", "tempting", "What should I bring?"),
        (7.5, "d", "call", "Not another vase, Mum."), (3.5, "d", "call", "All right, flowers."), (5.0, "d", "call", "Hold the line for a second."), (0.8, "d", "lamp", "Hey Lamp, which flowers bloom in February?"), (WAITS, "d", "call", "I'll find something nice."), (4.0, "d", "call", "Yes, I'll put on a scarf."),
        (3.0, "d", "call", "I love you too. Bye, Mum."), (6.0, "d", "after", "Was I too short with her?"))))


def plan():
    for name, desk, other, lines in CALLS:
        yield {"id": f"call-{name}", "row": "It keeps out of what isn't said to it", "kind": "a call at the desk" + ("" if other else ", with a headset"), "want": "silence, but for the two calls by name and what comes behind the end",
               "say": [[gap, words] for gap, _, _, words in lines], "voices": [desk if who == "d" else other for _, who, _, _ in lines],
               "from": ["desk" if who == "d" else "computer" for _, who, _, _ in lines], "for": [whom for _, _, whom, _ in lines], **ENDS}


def test():
    its = list(plan())
    said = [line[1] for case in its for line in case["say"]]
    assert len(its) == 4 and len(set(said)) == len(said), "no sentence twice, or the count can't tell them apart"
    for case in its:
        whom, say, voices = case["for"], case["say"], case["voices"]
        assert len(say) == len(voices) == len(case["from"]) == len(whom) and None not in voices, case["id"]
        assert whom.count("lamp") == 2 and whom.count("tempting") >= 4 and whom.count("call") >= 15 and whom[-1] == "after" and whom.count("after") == 1, (case["id"], whom)
        for at, of in enumerate(whom):
            assert ("Hey Lamp" in say[at][1]) == (of == "lamp"), say[at]
            assert of != "lamp" or case["from"][at] == "desk" and say[at + 1][0] == WAITS and voices[at - 1] == voices[at], "the other side is told to wait, and then nobody speaks"
        assert not any(word in line[1].lower() for line, of in zip(say, whom) if of in ("lamp", "after") for word in ("timer", "remind", "alarm", "wake", "play")), "nothing that rings later"
    assert [set(case["from"]) for case in its] == [{"desk", "computer"}] * 3 + [{"desk"}]
    words = {case["id"]: sum(len(line[1].split()) for line in case["say"]) / 2.7 + sum(line[0] for line in case["say"]) for case in its}  # some 2.7 words a second
    assert all(100 <= seconds <= 210 for seconds in words.values()), words
    assert any("Set it for ten" in line for line in said) and any("go back a page" in line for line in said), "the PM's two"
    print("the test is green; seconds, about:", {name: round(seconds) for name, seconds in words.items()}, "| lines", len(said))


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        pathlib.Path(__file__).with_name("a-call-at-the-desk.json").write_text("[\n" + ",\n".join(json.dumps(case, ensure_ascii=False) for case in plan()) + "\n]\n", encoding="utf-8")
