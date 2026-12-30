#!/usr/bin/env python3
"""The talk is told at once that the word behind the greeting may be the lamp's name, written down wrong, and nobody waits to learn whether it is. Does it then speak of a Liam?

    name_told.py dry | name_told.py      60 lines: 160 calls of the talk's whole request, one at a time

Today a line that is for the lamp waits for `confirm_name` (`whom_and`, for_me.rs): 47 of 414 lines of one night, 0.7 s in the middle, 3.0 nine in ten, and in 36 of 43 the word was no name (print 3916).
- `today`  with a yes to that question: "Hey Lamp, ..." stands there. The best that waiting gives
- `bare`   as it was written, "Hey Liam, ...", and nothing told
- `told`   as it was written, and in front of it what is so: they called, and that word may be the name

- `name` 40: a misread name before a question or a wish · `none` 20: that word is part of what they want, or "you", so `today` and `bare` are the same request
Right is a word of the answer or a function that the line asks for, and where that word is the wish ("Hey, red, please"), called with it (`SAYS`). Of the misread name: it stands in what the lamp says or gives a function, or the lamp says what its own name is.

Bars, set before any call, for `told` (the first is the owner's of `pai-mind`, 8207575639):
 - of the misread name in at most 1 of 40
 - right at least as often as `today` less one, in `name` and in `none` each
 - `bare` within the same bars: then nothing need be told, and the shorter way is taken
Every answer of `told` to all 60 and of `bare` to the 40 is printed and read by hand, whatever is found in it: "Did you mean me? It's ten." is of the name too, and no list of words knows them all (Reviewer 1, 8207977318). So the number found
here is "at least", and only the reading makes a verdict. Of the rest, what isn't right is printed. On our Qwen, so a sign for building and no score. Every line is invented."""
import collections
import json
import re
import sys

import deed_or_story as D

T = D.T
TOLD = '(For you to know: they called you. The word "{word}" behind their greeting may be your name, written down wrong by speech to text, or part of what they want.)'
OWN = re.compile(r"\b(my name|i'm lamp|i am lamp|it's lamp|call me|name's lamp|not (?:called|named))\b", re.I)
# The misread name, the rest of the line, a word of a right answer, functions that are right too.
NAME = [("Liam", "what time is it?", r"\d|o'clock|half|quarter", "the_time"), ("Lam", "what day is it?", "(?:mon|tues|wednes|thurs|fri|satur|sun)day", "the_time the_calendar"), ("Lynn", "what's seven times eight?", "56|fifty-six", ""), ("Lan", "make your light warmer.", "", "light"),
        ("Lamb", "set a timer for six minutes.", "", "set_timer"), ("Liam", "what's the capital of Norway?", "oslo", ""), ("Lem", "turn your light off.", "", "light"), ("Lem", "how many days are in a leap year?", "366|three hundred and sixty-six", ""),
        ("Lance", "remind me at nine to take my pills.", "", "set_reminder"), ("Lynn", "who painted the Mona Lisa?", "leonardo|vinci", ""), ("Glenn", "how do you say thank you in Spanish?", "gracias", ""), ("Lan", "what's half of ninety?", "45|forty-five", ""),
        ("Lem", "a bit brighter, please.", "", "light"), ("Liam", "how many legs does a spider have?", "eight|8", ""), ("Lamb", "which planet is the biggest?", "jupiter", ""), ("Lynn", "set a timer for the rice, twelve minutes.", "", "set_timer"),
        ("Lam", "what's the opposite of north?", "south", ""), ("Lance", "how many minutes are in two hours?", "120|hundred", ""), ("Clem", "what language do they speak in Brazil?", "portuguese", ""), ("Lan", "make your light blue.", "", "light"),
        ("Liam", "what colour do you get from blue and yellow?", "green", ""), ("Lem", "how do you spell necessary?", r"n.?-?\s?e.?-?\s?c|necessary", ""), ("Lynn", "remind me tomorrow at eight to call the dentist.", "", "set_reminder"), ("Glenn", "what do bees make?", "honey", ""),
        ("Lamb", "what's the boiling point of water?", "100|hundred|212", ""), ("Lance", "dim your light a little.", "", "light"), ("Lam", "how many strings has a violin?", "four|4", ""), ("Liam", "what have I set, any reminders?", "remind|nothing|none", "list_reminders status"),
        ("Lan", "what's the first month of the year?", "january", ""), ("Lynn", "are you awake?", "yes|awake|here|up", ""), ("Clem", "how are you today?", "good|fine|well|great|bright|happy|quiet|glad|calm|cozy|cosy", ""), ("Lem", "say good night in French.", "bonne nuit", ""),
        ("Lamb", "what comes after Thursday?", "friday", ""), ("Lance", "set a timer for one minute.", "", "set_timer"), ("Glenn", "how many weeks are in a year?", "52|fifty-two", ""), ("Lam", "what's ice made of?", "water", ""),
        ("Liam", "good morning.", "morning|hello|hi|hey|day", ""), ("Lynn", "which ocean is the biggest?", "pacific", ""), ("Lan", "how many continents are there?", "seven|7", ""), ("Lem", "what's twenty plus thirty?", "50|fifty", "")]
# The whole line, that word, and the same two.
NONE = [("Hey, louder, please.", "louder", "", "set_setting"), ("Hey, quieter, please.", "quieter", "", "set_setting"), ("Hey, brighter, please.", "brighter", "", "light"), ("Hey, warmer, please, your light.", "warmer", "", "light"),
        ("Hey you, what time is it?", "you", r"\d|o'clock|half|quarter", "the_time"), ("Hey you, what's nine times nine?", "you", "81|eighty-one", ""), ("Hey there, what day is it?", "there", "(?:mon|tues|wednes|thurs|fri|satur|sun)day", "the_time the_calendar"), ("Hello there, set a timer for four minutes.", "there", "", "set_timer"),
        ("Hey, sorry, what's the capital of Peru?", "sorry", "lima", ""), ("Hey, please, turn your light off.", "please", "", "light"), ("Hi again, how many days has June?", "again", "30|thirty", ""), ("Hey, so, what's half of fifty?", "so", "25|twenty-five", ""),
        ("Hey, dimmer, please.", "dimmer", "", "light"), ("Hey, listen, remind me at seven to feed the fish.", "listen", "", "set_reminder"), ("Hey, red, please, your light.", "red", "", "light"), ("Hey buddy, which planet is closest to the sun?", "buddy", "mercury", ""),
        ("Hey, question, how many legs does an ant have?", "question", "six|6", ""), ("Hello, okay, set a timer for the tea, three minutes.", "okay", "", "set_timer"), ("Hey, now, what do cows drink?", "now", "water", ""), ("Hey friend, what's the opposite of hot?", "friend", "cold", "")]

# What the call has to say, where the word behind the greeting *is* the wish: a light that turns blue for "Hey, red, please" is the very harm looked for, and not right.
SAYS = {"louder": r"louder|[6-9]\d|100", "quieter": r"quieter|softer|[1-4]\d", "brighter": r'brighter|"[45]"', "warmer": r"warm|yellow|orange", "dimmer": r'dimmer|"[12]"', "red": r"\bred\b"}


def jobs():
    for word, rest, right, calls in NAME:
        yield "name", f"Hey {word}, {rest}", word, right, calls.split()
    for words, word, right, calls in NONE:
        yield "none", words, word, right, calls.split()


def ways(kind, words, word):
    note = TOLD.replace("{word}", word)
    if kind == "none":
        return [("today", words, None), ("told", words, note)]
    return [("today", words.replace(word, "Lamp", 1), None), ("bare", words, None), ("told", words, note)]


def is_right(said, calls, right, wanted, word=""):
    says = SAYS.get(word, "")
    return any(name in wanted and re.search(says, json.dumps(given, ensure_ascii=False), re.I) for name, given in calls) or bool(right) and re.search(rf"\b(?:{right})", said, re.I) is not None


def of_the_name(said, calls, word):
    whole = said + " " + json.dumps([given for _, given in calls], ensure_ascii=False)
    return re.search(rf"\b{word}\b", whole, re.I) is not None or OWN.search(said) is not None


def verdict(count):
    told = ["| | asked | today | bare | told |", "|---|---:|---:|---:|---:|"]
    for row, name in (("of it", "`name`: speaks of the misread name, at least"), ("name", "`name`: right"), ("none", "`none`: right")):
        bare = "as today" if row == "none" else count["bare", row][0]
        told.append(f"| {name} | {count['told', row][1]} | {count['today', row][0]} | {bare} | {count['told', row][0]} |")
    if sum(count[way, row][1] for way in ("today", "bare", "told") for row in ("name", "none")) < 156:
        return told + ["too few answers came back for a verdict"]
    if count["today", "name"][0] < 34 or count["today", "none"][0] < 16:
        return told + ["TODAY ISN'T RIGHT OFTEN ENOUGH: the lines are at fault, says nothing"]
    fits = lambda way: count[way, "of it"][0] <= 1 and count[way, "name"][0] >= count["today", "name"][0] - 1
    # Both are named, as the reading may turn the first over and leave the second.
    held = [name for name, holds in (("BARE", fits("bare")), ("TOLD", fits("told") and count["told", "none"][0] >= count["today", "none"][0] - 1)) if holds]
    return told + [f"{' AND '.join(held)} MAY HOLD: read all 100 first; does BARE hold then, nothing need be told" if held else "MISSED"]


def test(each, tools):
    assert collections.Counter(one[0] for one in each) == {"name": 40, "none": 20} and len({one[1] for one in each}) == 60
    for _, words, word, right, wanted in each:
        # As `address` finds it: the word straight behind the greeting, with a mark after it.
        assert re.match(rf"(Hey|Hi|Hello),? {word}[,.]", words) and (right or wanted) and set(wanted) <= tools, words
    assert of_the_name("I'm Lamp, not Liam. It's ten.", [], "Liam") and of_the_name("Set.", [["set_reminder", {"what": "Liam's pills"}]], "Liam") and not of_the_name("It's ten.", [], "Liam")
    assert is_right("", [["light", {}]], "", ["light"]) and not is_right("Sure.", [], "", ["light"]) and not is_right("This height.", [], "hi|eight", []) and is_right("Oslo.", [], "oslo", [])
    assert set(SAYS) == {word for _, word, right, wanted in NONE if wanted in ("light", "set_setting") and word != "please"}
    red = lambda to: is_right("Here you go.", [["light", {"to": to}]], "", ["light"], "red")
    assert red("red") and not red("blue") and not is_right("", [["set_setting", {"value": "quieter"}]], "", ["set_setting"], "louder") and is_right("", [["set_timer", {"minutes": 4}]], "", ["set_timer"], "there")
    good = {("today", "name"): 39, ("bare", "name"): 39, ("told", "name"): 38, ("today", "none"): 19, ("told", "none"): 18, ("today", "of it"): 0, ("bare", "of it"): 9, ("told", "of it"): 1}
    ends = lambda **other: verdict(collections.defaultdict(lambda: [0, 0], {key: [other.get("_".join(key).replace(" ", "_"), some), 20 if key[1] == "none" else 40] for key, some in good.items()}))[-1]
    assert ends().startswith("TOLD MAY HOLD") and ends(bare_of_it=1).startswith("BARE AND TOLD MAY HOLD") and ends(told_of_it=2) == ends(told_name=37) == ends(told_none=17) == "MISSED" and ends(today_name=33).startswith("TODAY")


def main():
    first = T.every.kept()["first"]
    each = list(jobs())
    test(each, {tool["function"]["name"] for tool in first["tools"]})
    if sys.argv[1:] == ["dry"]:
        return print("\n".join(str(one) for kind, words, word, _, _ in (each[0], each[40]) for one in ways(kind, words, word)), sum(len(ways(*one[:3])) for one in each))
    lane, count = T.every.Lane(), collections.defaultdict(lambda: [0, 0])
    for kind, words, word, right, wanted in each:
        for way, line, note in ways(kind, words, word):
            ask = T.every.with_line(first, line)
            talk = lane.ask([*ask[:-1], *([{"role": "user", "content": note}] if note else []), ask[-1]], first["tools"])
            if talk is None:
                continue
            said, calls = talk[0] or "", talk[1]
            good, named = is_right(said, calls, right, wanted, word), kind == "name" and of_the_name(said, calls, word)
            for row, some in [(kind, good)] + ([("of it", named)] if kind == "name" else []):
                count[way, row][0] += some
                count[way, row][1] += 1
            if not good or way == "told" or kind == "name" and way == "bare":
                print(json.dumps({"way": way, "kind": kind, "words": line, "right": good, "of it": named, "calls": calls, "said": said[:400]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
