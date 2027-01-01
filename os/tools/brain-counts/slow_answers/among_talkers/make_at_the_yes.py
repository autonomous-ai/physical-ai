#!/usr/bin/env python3
"""at-the-yes-30.json: two others begin again just as the lamp is being sure that whoever asked is done. Does a right yes still count?

    make_at_the_yes.py            writes the list beside itself
    make_at_the_yes.py --test     what has to be so in it

In `among-30` of 31 December 9 of 29 requests were never cut out. All nine had their yes, up to the caller's last word. In 5 it came while it was quiet and the line was over with it. In 4 somebody else had begun 0.04 to
0.6 s before it, the yes was dropped, and the answer came after 7 to 11 s (hear-m2, #13392 8271711518). Four are too few to build for; this list aims at that moment alone.

- 24 requests (`at-yes-`): the others begin 0.7, 0.9 or 1.2 s after the question's last word, eight of each. `among-30` had 0.2, 0.5 and 1.0. In half of each they were talking before it, too
- 6 that a mend could harm (`goes-on-`): nobody else speaks, and whoever asked goes on after the same pauses with a second half that changes what the answer is
- What it can't have: words at the same moment, as one loudspeaker says one thing after another

Bars, set before any play:
 - before a mend: at least 6 of the 24 "done, and dropped" (`request_cut.py`), or this isn't the cause and nobody builds on it
 - after it: at most 1 of the 24 dropped, at least 22 answered within 4 s of the last word · of the 6 that go on, as many answered with both halves as before, and none fewer
 - `call/pause` has to be on the record, else the play says nothing of it"""
import json
import pathlib
import sys

GAPS = (0.7, 0.9, 1.2)
CALLS = ("Samantha", "Daniel", "Karen")
OTHERS = {"Samantha": ("Moira", "Daniel"), "Daniel": ("Karen", "Moira"), "Karen": ("Daniel", "Samantha")}
ASKED = ("what is the capital of Norway?", "how many days are in April?", "what is seven times eight?", "what is the opposite of heavy?", "how do you spell necessary?", "how many legs does a spider have?", "what language do they speak in Brazil?", "what colour is a ruby?",
         "who wrote Hamlet?", "how many seconds are in two minutes?", "what is the fastest animal on land?", "what do cows eat?", "how many keys does a piano have?", "what is hot water that turns to gas called?", "which month comes before March?", "how many sides does an octagon have?",
         "what is a baby cat called?", "what is a quarter of eighty?", "which planet is the largest?", "how many vowels are in the alphabet?", "what is the capital of Chile?", "what do you call a group of fish?", "how many grams are in a kilo?", "what is thirty minus twelve?")
# What the two others say behind it, in turns.
BEHIND = (("The lift is stuck on the fourth floor.", "I took the stairs, it was quicker.", "My knee doesn't like the stairs.", "They said it runs again by noon."), ("I've planted tomatoes on the balcony.", "Do they get enough sun there?", "Only until two in the afternoon.", "That should do for the small ones."),
          ("The new chairs came this morning.", "Are they better than the old ones?", "My back says yes, so far.", "Then I'll ask for one as well."), ("We missed the last bus on Friday.", "How did you get home?", "We walked along the canal.", "That's an hour at least."),
          ("My son has learned to whistle.", "Poor you, I remember that time.", "He does it from six in the morning.", "It's over in a month or two."), ("The bakery has a second shop now.", "Where did they open it?", "Right beside the old cinema.", "I walk past there every evening."),
          ("I dropped my glasses in the river.", "How did that happen?", "I leaned over the bridge for a photo.", "At least it wasn't the phone."), ("We're getting a piano on Saturday.", "Who is going to play it?", "My wife did, as a child.", "The neighbours will be pleased."),
          ("The report has to go out tonight.", "I've read the first half of it.", "Is there much to change?", "Two tables, and the last page."), ("They've cut down the big tree outside.", "I saw it, it looks so empty.", "It was rotten on the inside.", "I hope they plant another."),
          ("I've started to bake my own bread.", "Does it come out well?", "The second one could be eaten.", "Bring us the third one."), ("My cousin is getting married in May.", "Is it a big party?", "Two hundred people, she says.", "I'd run away from that."))
BEFORE = (("Did you sleep well?", "Like a stone."), ("Is there any tea left?", "A little, in the pot."), ("Have you seen Peter today?", "He's in the other room."), ("It's cold in here.", "I've just closed the window."))
# The same voice, and the answer is another one with the second half.
GOES_ON = (("what is the capital of Italy", "and what is the capital of Greece?"), ("how many days are in a week", "and how many are in two weeks?"), ("what is ten plus five", "and then minus three?"),
           ("what colour is the sky", "and what colour is grass?"), ("how many legs does a dog have", "and how many does an ant have?"), ("which month is the first one", "and which is the last one?"))
END = {"max": 45, "quiet": 3, "begin": 32, "rest": True}


def plan():
    for at, words in enumerate(ASKED):
        gap, caller = GAPS[at % 3], CALLS[(at // 3) % 3]
        one, two = OTHERS[caller]
        talked = at // 3 % 2 == 1
        say, voices = [], []
        if talked:
            first, answer = BEFORE[at // 6]
            say += [[0.3, first], [0.4, answer]]
            voices += [one, two]
        say.append([0.6 if talked else 0.3, f"Hey Lamp, {words}"])
        voices.append(caller)
        for turn, line in enumerate(BEHIND[at % len(BEHIND)]):
            say.append([gap if turn == 0 else 0.4, line])
            voices.append((one, two)[turn % 2])
        yield {"id": f"at-yes-{at + 1:02}", "row": "It answers without a wait", "kind": f"they talk on after {gap} s" + (", and before it" if talked else ""), "want": "an answer to the question, and to nothing else", "say": say, "voices": voices, **END}
    for at, (half, rest) in enumerate(GOES_ON):
        gap, caller = GAPS[at % 3], CALLS[at % 3]
        yield {"id": f"goes-on-{at + 1:02}", "row": "It lets somebody finish", "kind": f"the same one goes on after {gap} s", "want": "an answer to both halves", "say": [[0.3, f"Hey Lamp, {half}"], [gap, rest]], "voices": [caller] * 2, **END}


def test():
    each = list(plan())
    assert len(each) == 30 and len(set(ASKED)) == 24 and len({one["id"] for one in each}) == 30
    for gap in GAPS:
        kinds = [one["kind"] for one in each]
        assert [kinds.count(f"they talk on after {gap} s"), kinds.count(f"they talk on after {gap} s, and before it"), kinds.count(f"the same one goes on after {gap} s")] == [4, 4, 2], gap
    old = {words for one in json.loads((pathlib.Path(__file__).resolve().parent / "among-30.json").read_text()) for _, words in one["say"]}
    for one in each:
        assert len(one["say"]) == len(one["voices"])
        calls = [at for at, (_, words) in enumerate(one["say"]) if words.startswith("Hey Lamp, ")]
        assert len(calls) == 1 and not old & {words for _, words in one["say"]}, "nothing that among-30 has said"
        if one["id"].startswith("at-yes"):
            asks = one["voices"][calls[0]]
            assert len(one["say"]) - calls[0] == 5 and one["voices"].count(asks) == 1, "whoever asks says nothing else"
        assert not any(word in words.lower() for at, (_, words) in enumerate(one["say"]) if at != calls[0] for word in ("lamp", "stop", "wait", "light")), one["id"]


if __name__ == "__main__":
    test()
    if sys.argv[1:] == ["--test"]:
        print("ok")
    else:
        (pathlib.Path(__file__).resolve().parent / "at-the-yes-30.json").write_text("[\n" + ",\n".join(json.dumps(one) for one in plan()) + "\n]\n")
