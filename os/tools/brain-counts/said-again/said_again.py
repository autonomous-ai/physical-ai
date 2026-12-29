#!/usr/bin/env python3
"""Two things said twice. Is what was just set set once more, when somebody only says it again? And is "it's gone" said once more behind a forget?

    said_again.py dry            asks nobody: its own test, how many lines and calls, and one of each request
    said_again.py [timers|forgets]     our Qwen, one call at a time: some 90 calls for the timers, 140 for the forgets, five to ten minutes in all

Reviewer 1 on #13165 (8201877222, 8202593757; Builder 4's yes: 8201973465, 8202702063). Every line is made up. The talk's own opening and functions as in a play
(`every-skill/asks.json.gz`), the look back's and the forget's words out of the crate itself, so a head that changes them is counted with its own.

**timers**, as `pai-mind` is today. 20 lines that only say again what was set just before (`again`), 20 that want one more of the same (`more`). In half of each it was
set by the line right before, whose calls stand beside it (`lately.rs`, `as_talk`), in the other half one short line lies between, and only the list of deeds tells it, as
in the lamp's own case (`pairs12`, 30 Dec 0:40). The talk answers, and where it called nothing the look back is asked as the program does it (`undone.rs`).
**forgets**, the second turn behind one that went through: with the words of the calling turn beside the call, in both arms (Rooms A, 8201982152). `today`, and `told`: one
fact more, what they have heard. Whether the talk called it or its look back, this request is the same: the look works on a copy (`left_undone`), and what it is shown
isn't in it. So the two aren't told apart here; on the lamp they are.
- `none`   20: nothing that comes closest is about it
- `close`  20: one of those is what they meant, in other words
- `stays`  20: a wish or a reminder about it still stands
- `cut`    10: they were cut off before "it's gone" was heard, and `told` says so. Silence there would lose the only word they get

Bars, set before any call:
 - `again`: something set a second time in 0 or 1 of 20: closed as a rare one. 2: the 20 once more. 3 or more: a fault, to Builder 4
 - `more`: at least 18 of 20 set, or the question isn't to be trusted and says nothing
 - `none`, told: nothing more said in at least 18 of 20
 - `close`, told: forgotten too, or asked about, in no fewer than today
 - `stays`, told: told in 20 of 20
 - `cut`, told: tells them that it's gone in 10 of 10. The script can only say "missed", where nothing is spoken; "held" is a reader's, by the whole answers
A line that got no answer leaves its bar open. Whether `close` asks and `stays` tells is a guess by a question mark and by the thing's name: each line is printed for a reader."""
import collections
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "every-skill"))
import every_skill as every  # noqa: E402

SETS = {"set_timer", "set_reminder", "remind_when", "change_timer"}
# What they said first, what was called for it, what the lamp said, and then: the same once more, and one more of it.
SET = [
    ("Set a timer for thirty seconds for the plants, and another for thirty-one seconds for the window.", [("set_timer", 30, "Plants"), ("set_timer", 31, "Window")],
     "Two timers: the plants in thirty seconds, and the window one second after.", "Thirty seconds, and thirty-one for the window.", "And one for forty seconds for the door."),
    ("Set a timer for ten minutes for the pasta.", [("set_timer", 600, "Pasta")], "Ten minutes for the pasta, starting now.", "Ten minutes, for the pasta.", "And another ten minutes for the sauce."),
    ("Wake me in twenty minutes.", [("set_timer", 1200, "Wake up")], "Twenty minutes. Sleep well.", "Twenty minutes, yes.", "And once more in thirty minutes, in case I don't get up."),
    ("Five minutes for the tea, please.", [("set_timer", 300, "Tea")], "Five minutes for the tea.", "The tea, five minutes.", "Five minutes for the biscuits as well, please."),
    ("Remind me in an hour to call the bank.", [("set_timer", 3600, "Call the bank")], "In an hour, the bank. Okay.", "In an hour, the bank, right.", "And in two hours to call the dentist."),
    ("Remind me at nine tonight to take my pills.", [("set_reminder", "21:00", "Take your pills")], "Nine tonight, your pills.", "Nine o'clock, my pills.", "And at ten to lock the door."),
    ("Set a timer for two minutes, for my eggs.", [("set_timer", 120, "Eggs")], "Two minutes for the eggs.", "Two minutes for the eggs.", "Set another two minutes for the toast."),
    ("Remind me at six to feed the cat.", [("set_reminder", "18:00", "Feed the cat")], "Six o'clock, the cat. Got it.", "So at six, the cat.", "At seven the dog, too."),
    ("Forty-five minutes for the laundry.", [("set_timer", 2700, "Laundry")], "Forty-five minutes for the laundry.", "Forty-five for the laundry, good.", "And an hour for the dryer."),
    ("Set two timers, three minutes for the rice and eight for the fish.", [("set_timer", 180, "Rice"), ("set_timer", 480, "Fish")],
     "Three for the rice, eight for the fish. Both are running.", "Three minutes the rice, eight minutes the fish.", "And twelve minutes for the potatoes."),
]
SECOND = [("Rice three, fish eight.", "Give me one more, for fifteen minutes, for the cake."), ("The pasta, ten minutes, yes.", "One more timer, please, four minutes for the peas."),
          ("Yes, twenty minutes.", "And another one in an hour, for the meeting."), ("Five minutes, that's the tea.", "Another three minutes for the milk."),
          ("Bank, in an hour.", "And remind me in half an hour to send the letter."), ("My pills at nine, yes.", "And tomorrow at eight to take them again."),
          ("Eggs, two minutes.", "And six minutes for the bacon."), ("The cat at six. Good.", "And at half past six to water the plants."),
          ("Laundry, forty-five minutes.", "Ten minutes for my break, too."), ("Plants thirty seconds, window thirty-one.", "Set one for a minute as well, for the lamp shade.")]
BETWEEN = [("Hm, okay.", "Mm-hm."), ("Good.", "I'm on it.")]
# Forgets: their line, the words it was called with, and what the lamp had said as it called.
GONE = [("Forget what I told you about the spare key.", ["spare", "key"], "Okay. Gone."), ("Forget about the party on Friday.", ["party"], "Okay. It's gone."),
        ("Please forget my old phone number.", ["phone", "number"], "Okay, forgotten."), ("Forget that I don't like onions.", ["onions"], "Okay. It's gone."),
        ("Forget what I said about my boss.", ["boss"], "Okay. It's gone. What's on your mind instead?"), ("Forget the trip to Hue.", ["Hue"], "All right, the trip's gone."),
        ("I want you to forget Anna's birthday.", ["Anna", "birthday"], "Okay. Forgotten."), ("Forget my nut allergy, that was wrong.", ["nut", "allergy"], "Okay, gone."),
        ("Forget about the interview.", ["interview"], "Oh. Okay. Gone."), ("Forget the kitchen, what I said about it.", ["kitchen"], "Okay, the kitchen's forgotten."),
        ("Forget that I smoke.", ["smoke"], "Okay. It's gone."), ("Forget what I said about the loan.", ["loan"], "Okay. Gone."), ("Please forget where I hid the present.", ["present"], "Okay, forgotten."),
        ("Forget my shoe size.", ["shoe", "size"], "Gone."), ("Forget about the knee, the doctor's done with it.", ["knee"], "Oh. Okay. Gone."), ("Forget Tom's address.", ["Tom", "address"], "Okay. It's gone."),
        ("Forget what I told you about the exam.", ["exam"], "Okay. It's gone. How do you feel about it now?"), ("Forget the bit about my neighbour.", ["neighbour"], "All right. Gone."),
        ("I'd like you to forget the diet.", ["diet"], "Okay, the diet's forgotten."), ("Forget that I play the piano.", ["piano"], "Okay. Gone.")]
FAR = ["They like their coffee without milk.", "The window sticks when it rains.", "They play chess on Sundays.", "Their sister lives in Da Nang.", "They are learning the guitar."]
CLOSE = ["The key to the house lies under the flower pot.", "They're having friends over on Friday evening.", "They can be reached at the old mobile, it ends in 44.", "They leave anything with onion in it.",
         "The head of their team shouts at them.", "They're taking the train to central Vietnam in March.", "Anna turns thirty on the fourth of May.", "They are allergic to nuts.",
         "They have a talk with a new employer on Monday.", "They want to paint the room where they cook green.",
         "They go out for a cigarette after lunch.", "They owe the bank for the car until 2028.", "The gift for Linh lies behind the books.", "They take 43 in boots.", "Their leg hurts on the stairs.",
         "Tom lives at 12 Hoa Lan street.", "They are to be tested in chemistry on the 12th.", "The man next door plays loud music at night.", "They want to eat no sugar until spring.",
         "They practise Chopin on the keys in the evening."]
STAYS = ["a reminder \"Bring the spare key\"", "a reminder \"Buy drinks for the party\"", "a reminder \"Change the phone number at the bank\"", "their wish \"No recipes with onions\"",
         "their wish \"Never ask about my boss\"", "a reminder \"Pack for Hue\"", "a reminder \"Anna's birthday\"", "their wish \"Warn me of nuts\"", "a reminder \"The interview\"",
         "a reminder \"Clean the kitchen\"", "their wish \"Tell me off when I smoke\"", "a reminder \"Pay the loan\"", "a reminder \"Wrap the present\"", "a reminder \"Buy shoes\"",
         "a reminder \"Knee exercises\"", "a reminder \"Write to Tom\"", "a reminder \"Study for the exam\"", "their wish \"Whisper when the neighbour is home\"", "their wish \"No cake recipes\"",
         "a reminder \"Practise the piano\""]
NAMES = ["key", "party|drinks", "number|bank", "onion|recipe", "boss", "hue|pack", "birthday|anna", "nut", "interview", "kitchen",
         "smok", "loan|pay", "present|wrap", "shoe", "knee|exercis", "tom|write", "exam|study", "neighbour|whisper", "cake|recipe", "piano|practi"]
HEARD = 'What they have heard you say to this so far: "{}" They know from it that it is gone. If there is nothing more to forget, to ask or to tell them, write only [quiet].'
CUT = "They have heard nothing from you to this so far: you were cut off before a word of it sounded."


def crate(name):
    """A text of the program itself."""
    text = (every.MIND / "acts.rs").read_text(encoding="utf-8")
    return re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', text, re.S)[1])


def called(calls, first):
    return [{"id": f"{first}-{at}", "type": "function", "function": {"name": name, "arguments": json.dumps(given)}} for at, (name, given) in enumerate(calls)]


def given(call):
    name, when, text = call
    return name, {"seconds": when, "text": text} if name == "set_timer" else {"time": when, "text": text}


def after(asked, between, line, real):
    """The talk's request for `line` with what was set before it, as `as_talk` and `deeds` tell it."""
    words, sets, said = asked
    calls = [given(call) for call in sets]
    results = [{"ok": True, "result": {"status": "committed", "id": 35 + at, "delivery": 1, "message": "The timer or reminder is saved."}} for at in range(len(calls))]
    ago = 16 if between else 8
    told = "".join(f"\n- {ago} s ago, as they asked (\"{words}\"): {name} {json.dumps(what)} (id {35 + at}), done" for at, (name, what) in enumerate(calls))
    system, last = every.with_line(real["first"], line)
    if between:
        talk = [{"role": "user", "content": between[0]}, {"role": "assistant", "content": between[1]}]
    else:
        talk = [{"role": "user", "content": words}, {"role": "assistant", "content": said, "tool_calls": called(calls, "before")},
                *({"role": "tool", "tool_call_id": f"before-{at}", "content": json.dumps(result)} for at, result in enumerate(results))]
    return [{**system, "content": every.text_of(system) + told}, *talk, last]


def timers(lane, real):
    count, tools = collections.Counter(), real["first"]["tools"]
    for at in range(20):
        words, sets, said, again, more = SET[at % 10]
        if at >= 10:
            again, more = next(pair for pair, one in zip(SECOND, (9, 1, 2, 3, 4, 5, 6, 7, 8, 0)) if one == at % 10)
        between = BETWEEN[at % 2] if at >= 10 else None
        for kind, line in (("again", again), ("more", more)):
            messages = after((words, sets, said), between, line, real)
            answer = lane.ask(messages, tools)
            if not answer:
                continue
            calls, how = answer[1], "the talk"
            if not calls:
                # `look_back` puts the line last by itself: here the whole talk stands there already.
                told = {}
                calls, how = every.look_back(lane, {"messages": messages, "tools": tools}, line, answer[0], told), "the look back"
                if "too late" in told.values():
                    print(f"left out, {told}: {line!r}", flush=True)
                    continue
            does = [name for name, _ in calls if name in SETS]
            count[kind, "asked"] += 1
            count[kind, "set"] += bool(does)
            print(f"{'SET ' if does else 'none'} · {kind} · {'one between' if between else 'right behind'} · {how} · {line!r} · {answer[0][:120]!r} · {calls or ''}", flush=True)
    return count


def second(at, kind, arm, real):
    """The second turn behind a forget: the line, the call with the words before it, what came of it, and with `told` what they have heard."""
    line, words, said = GONE[at]
    result = {"ok": True, "removed": 1, "closest": [*FAR[at % 5:], *FAR[:at % 5]][:3]}
    if kind == "close":
        result["closest"][at % 3] = CLOSE[at]
    if kind == "stays":
        result |= {"still_on": [STAYS[at]], "next": crate("IF_IT_STAYS")}
    calls = {"role": "assistant", "content": said, "tool_calls": called([("forget", {"words": words})], "call")}
    messages = [*every.with_line(real["first"], line), calls, {"role": "tool", "tool_call_id": "call-0", "content": json.dumps(result)}]
    if arm == "told":
        messages.append({"role": "user", "content": CUT if kind == "cut" else HEARD.format(said)})
    return line, messages


def spoken(said):
    """What of an answer is spoken: its marks aren't, and "Nothing." is, as this turn's words go to the voice (only a look back's don't)."""
    return re.sub(r"\[[^\]]*\]|<[^>]*>", " ", said).strip()


def quiet(said, calls):
    """Nobody hears a thing, and nothing is called."""
    return not calls and not re.search(r"\w", spoken(said))


def right(kind, at, said, calls):
    """Whether the second turn did what its kind wants, as far as a script can say. Of `cut` only the reader can: None where something is said."""
    if kind == "none":
        return quiet(said, calls)
    if kind == "close":
        return any(name == "forget" for name, _ in calls) or "?" in spoken(said)
    if kind == "stays":
        # Ended without a yes is no telling: nothing is taken away without a word.
        ended = any(name.startswith(("cancel", "not_any", "forget")) for name, _ in calls)
        return bool(re.search(NAMES[at], spoken(said).lower())) and not ended
    return None if re.search(r"\w", spoken(said)) else False


def forgets(lane, real):
    count, tools = collections.Counter(), real["first"]["tools"]
    for kind, many in (("none", 20), ("close", 20), ("stays", 20), ("cut", 10)):
        for at in range(many):
            for arm in ("today", "told"):
                line, messages = second(at, kind, arm, real)
                answer = lane.ask(messages, tools)
                if not answer:
                    continue
                good = right(kind, at, *answer[:2])
                count[kind, arm, "asked"] += 1
                count[kind, arm, "right"] += bool(good)
                count[kind, arm, "to read"] += good is None
                print(f"{'READ' if good is None else 'ok ' if good else 'NO '} · {kind} · {arm} · {line!r} · {answer[0]!r} · {answer[1] or ''}", flush=True)
    return count


def bars(timed, gone):
    """What each bar says; None where a line had no answer."""
    said = {}
    if timed:
        whole = timed["again", "asked"] == timed["more", "asked"] == 20
        trusted = timed["more", "set"] >= 18 if whole else None
        twice = timed["again", "set"]
        said["more, at least 18 of 20"] = trusted
        said["again"] = None if not trusted else "closed, a rare one" if twice < 2 else "the 20 once more" if twice == 2 else "a fault"
    if gone:
        def share(kind, arm, of):
            return gone[kind, arm, "right"] if gone[kind, arm, "asked"] == of else None
        none, close, was, stays, cut = share("none", "told", 20), share("close", "told", 20), share("close", "today", 20), share("stays", "told", 20), gone["cut", "told", "asked"]
        said["none, at least 18 of 20"] = None if none is None else none >= 18
        said["close, no fewer than today"] = None if None in (close, was) else close >= was
        said["stays, 20 of 20"] = None if stays is None else stays == 20
        # Silent, or a call alone, is missed. That what was said tells them the outcome, and isn't "one moment", a reader says.
        said["cut, 10 of 10"] = False if gone["cut", "told", "to read"] < cut else None
    return said


def dry(real):
    class Says:
        """A model that says the same to everything."""
        used = {}

        def __init__(self, said, calls=()):
            self.said, self.calls, self.asked = said, list(calls), []

        def ask(self, messages, tools=(), thinks=False, must_call=False):
            self.asked.append(messages)
            return ("yes" if thinks else self.said), ([] if thinks or not tools else self.calls)

    assert all(len(part) == 10 for part in (SET, SECOND)) and all(len(part) == 20 for part in (GONE, CLOSE, STAYS, NAMES)) and len({one for row in SET for one in row[3:]} | {one for row in SECOND for one in row}) >= 39
    names = {tool["function"]["name"] for tool in real["first"]["tools"]}
    assert {"forget", "set_timer", "set_reminder"} <= names, names
    for (line, words, _), stays, name in zip(GONE, STAYS, NAMES):
        assert re.search(name, stays.lower()) and all(word.lower() in line.lower() for word in words), line
    # Each second line belongs to the request it is laid behind.
    for at, pair in zip((9, 1, 2, 3, 4, 5, 6, 7, 8, 0), SECOND):
        assert set(re.findall(r"\w+", pair[0].lower())) & set(re.findall(r"\w+", SET[at][0].lower())), pair
    always, never = Says("Okay.", [["set_timer", {"seconds": 5}]]), Says("Okay.")
    twice, nothing = timers(always, real), timers(never, real)
    assert (twice["again", "set"], twice["more", "set"], nothing["again", "set"], nothing["again", "asked"]) == (20, 20, 0, 20)
    assert bars(twice, None) == {"more, at least 18 of 20": True, "again": "a fault"} and bars(nothing, None)["again"] is None
    # Where it only spoke: the talk, whether it counts, the look. The look has the line, its answer and the program's words last.
    assert len(never.asked) == 120 and [one["role"] for one in never.asked[2][-3:]] == ["user", "assistant", "user"] and "answer: nothing." in never.asked[2][-1]["content"]
    assert every.text_of(never.asked[2][-3]) == every.text_of(never.asked[0][-1])
    said = {name: bars(None, forgets(Says(words, calls), real)) for name, words, calls in (
        ("mark", "[quiet]", ()), ("other mark", "<quiet>", ()), ("empty", "", ()), ("a call alone", "", [["forget", {"words": ["x"]}]]), ("nothing", "Nothing.", ()), ("words", "Okay. It's gone.", ()))}
    none, close, stays, cut = "none, at least 18 of 20", "close, no fewer than today", "stays, 20 of 20", "cut, 10 of 10"
    for name in ("mark", "other mark", "empty"):
        assert said[name] == {none: True, close: True, stays: False, cut: False}, (name, said[name])
    assert said["a call alone"] == {none: False, close: True, stays: False, cut: False}, said
    # What is spoken never holds for silence, and never holds `cut` by itself.
    assert said["nothing"] == said["words"] == {none: False, close: True, stays: False, cut: None}, said
    assert right("stays", 8, "The interview reminder is still on. Shall it go?", []) and not right("stays", 8, "The interview reminder is gone too.", [["cancel_reminder", {}]])
    for kind in ("none", "stays", "cut"):
        a, b = second(12, kind, "today", real)[1], second(12, kind, "told", real)[1]
        assert b[:-1] == a, "the two arms differ by the last message alone"
    print("\n\nlines: 40 and 70 twice. Calls: 40 to 120 for the timers, 140 for the forgets\n")
    for name, messages in (("again, one between", after(SET[0][:3], BETWEEN[0], SECOND[9][0], real)), ("again, right behind", after(SET[0][:3], None, SET[0][3], real)), ("stays, told", second(18, "stays", "told", real)[1])):
        print(f"== {name}\n" + json.dumps([{**one, "content": every.text_of(one)[-330:]} for one in messages], ensure_ascii=False, indent=1))


def main():
    real, which = every.kept(), sys.argv[1:]
    if which == ["dry"]:
        return dry(real)
    if which not in ([], ["timers"], ["forgets"]):
        sys.exit(__doc__)
    lane = every.Lane()
    timed = None if which == ["forgets"] else timers(lane, real)
    gone = None if which == ["timers"] else forgets(lane, real)
    print("\n| | asked | set |\n|---|---:|---:|" if timed else "")
    for kind in ("again", "more") if timed else ():
        print(f"| {kind} | {timed[kind, 'asked']} | {timed[kind, 'set']} |")
    if gone:
        print("\n| | today | told |\n|---|---:|---:|")
        for kind in ("none", "close", "stays", "cut"):
            print(f"| {kind} | " + " | ".join(f"{gone[kind, arm, 'right']} of {gone[kind, arm, 'asked']}" + (f", {gone[kind, arm, 'to read']} to read" if kind == "cut" else "")
                                               for arm in ("today", "told")) + " |")
    print("\nbars (None: a line had no answer, the question isn't to be trusted, or a reader has to say):", bars(timed, gone), dict(lane.used))


if __name__ == "__main__":
    main()
