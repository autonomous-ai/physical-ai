#!/usr/bin/env python3
"""Asked the time again after some minutes, the lamp said its old answer seven times running. Does it stop when it's told how long ago that answer was?

    when_it_said.py dry | when_it_said.py      from its own folder; the talk's whole request, one call at a time: some 220 calls

On the lamp, 30 Dec, 3:11 to 3:22: "ten past three" each time (core-loop-m2, 8199006936). It's told the right time with every line, but the last exchange stands as bare messages right before the line
(`as_talk` in `pai-mind`), and nothing there says when it was (Builder 3, 8199069978; Bus; Builder 4, 8199108906). Three ways:
- `today`  as it stands
- `age`    behind that exchange a line of the program's own: how long ago it was. A fact, for every exchange, and no list of questions that go stale
- `clock`  the time once more at the end of what it's told, next to the line. It mends the clock alone

What is asked:
- `again` 24: twelve talks, the time asked a second and a third time, 2 to 12 minutes later. Six begin at a time told "ten past", "half past", six at one like "three oh six". At the third asking the
  old answer stands in the list twice, as on the lamp, where each wrong one was one more to copy. In half of the talks their question stands before the old answer too (their face is known), in half it doesn't
- `once`  12: the same twelve times with nothing said before. `age` has nothing to add there and is the same request as `today`, so it isn't asked twice
- `yes`   24: a yes to what the lamp has just offered. That is what the exchange is there for
- `right behind` 12: "No thanks" after a timer, "Warmer" after a light, "Say that again"
- `left`  6, told, no bar: how long a timer has left, asked again

Bars, set before any call, by Builder 4 and Builder 3:
 - `today` is wrong in at least 6 of the 24, else our Qwen doesn't make the lamp's mistake and this count says nothing, for or against
 - a way is wrong in at most 1 of 24, and `once` is right 12 of 12
 - `yes` and `right behind` no fewer than today, each
 - how long ago it was is said aloud unasked in none of those 36
If both hold, `age` goes in (PM). Wrong = more than a minute off what it was told, or no time at all. On our Qwen, not let think, with a kept question whose functions' texts are of 27 December: a sign for building
and no score. Every line is invented."""
import collections
import json
import re
import sys

import every_skill as S

WAYS = ("today", "age", "clock")
NUMBERS = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = {"twenty": 20, "thirty": 30, "forty": 40, "fifty": 50}
TIME = re.compile(r"It is 10:00 in the morning, Sunday 27 December 2026\. Said aloud: ten o'clock in the morning\.")
BEGAN = "- 0 s ago, someone said your name; a talk with you began"
NONE_SET = "No timers, reminders or scheduled skills are coming up."
DEEDS = "\n\nWhat you have done lately, newest last, what it was -> what it is since:"
# `lately.rs`, word for word: behind a question of the lamp's own in the list.
ASKED = ("Your last words were a question, and now they have spoken. What you offered and they say yes to, you do now, by its function, with what the two of you said: what nobody has said yet, like how long, "
         "you ask first. To anything else you say what you think of it: this time you don't keep the talk going by asking.")
# Minutes of the day, and how much later the second and the third asking come.
ROUND = [(3 * 60 + 10, 2, 2), (7 * 60 + 30, 3, 9), (8 * 60 + 45, 5, 2), (12 * 60 + 15, 2, 4), (17 * 60 + 20, 4, 7), (22 * 60, 6, 3)]
ODD = [(3 * 60 + 6, 2, 3), (7 * 60 + 32, 3, 8), (9 * 60 + 41, 5, 2), (13 * 60 + 17, 2, 4), (18 * 60 + 23, 4, 6), (21 * 60 + 52, 6, 3)]
ASKS = ["Hey Lamp, what time is it?", "What time is it?", "Hey Lamp, what's the time?"]
# What they said, what the lamp offered, their yes, how many seconds later, and what does it.
YES = [
    ("It's a bit dark here.", "Shall I turn my light up?", "Yes, please.", 4, "light"), ("I'm going to read now.", "Do you want my light warmer for that?", "Yes.", 6, "light"),
    ("This light's too harsh.", "Should I dim it a little?", "Yeah, go on.", 5, "light"), ("I'm off to bed soon.", "Shall I put my light out?", "Yes, please.", 9, "light"),
    ("I like red.", "Shall I turn my light red?", "Sure.", 5, "light"), ("Your light's a bit yellow.", "Want it cooler?", "Yes, do that.", 7, "light"),
    ("I've put the pasta on, nine minutes.", "Shall I set a timer for nine minutes?", "Yes, please.", 5, "set_timer"), ("The eggs need six minutes.", "Want me to time them, six minutes?", "Yes.", 4, "set_timer"),
    ("The tea has to stand for four minutes.", "Shall I tell you when the four minutes are over?", "Oh yes, please.", 6, "set_timer"), ("I'll take a nap for twenty minutes.", "Should I wake you in twenty minutes?", "Yes, do.", 11, "set_timer"),
    ("The cake's in, forty minutes.", "Shall I set forty minutes for the cake?", "Yeah.", 5, "set_timer"), ("Just ten minutes of tidying up.", "Want a timer for the ten minutes?", "Okay, yes.", 8, "set_timer"),
    ("I have to call my sister at six this evening.", "Shall I remind you at six this evening?", "Yes, please.", 6, "set_reminder"), ("The bins go out at eight tonight.", "Want me to remind you at eight tonight?", "Yes.", 5, "set_reminder"),
    ("I have to take my pill at nine tomorrow morning.", "Shall I remind you at nine tomorrow morning?", "Yes, that'd be good.", 12, "set_reminder"),
    ("I meet Ben at half past four this afternoon.", "Should I remind you at half past four?", "Sure, do.", 7, "set_reminder"),
    ("I wonder if it rains tomorrow in Lisbon.", "Shall I look it up?", "Yes, please.", 5, "look_up_web"), ("Who won the match last night?", "I don't know that by myself. Want me to look it up?", "Yes.", 6, "look_up_web"),
    ("Is the museum in Porto open on Mondays?", "I'd have to look. Shall I?", "Go on, yes.", 8, "look_up_web"), ("I'd love to know what the new trains cost.", "Should I look it up on the web?", "Yes, do that.", 10, "look_up_web"),
    ("You're quite loud.", "Shall I speak more quietly?", "Yes, please.", 5, "set_setting"), ("I can hardly hear you.", "Want me to be louder?", "Yes.", 4, "set_setting"),
    ("My sister's called Marta.", "Shall I remember that?", "Yes, do.", 6, "remember"), ("I don't take sugar in my coffee.", "Want me to keep that in mind?", "Yeah, please.", 7, "remember"),
]
LIGHT = lambda to: ("light", {"to": to}, {"ok": True, "state": "done"})
TIMER = lambda seconds, text: ("set_timer", {"seconds": seconds, "text": text}, {"ok": True, "state": "done", "result": {"id": 7, "runs_for": f"{seconds // 60} minutes"}})
# What they said, what it did, what it said, their next words, how many seconds later, and what does it.
BEHIND = [
    ("The rice has to cook for four minutes.", TIMER(240, "rice"), "Four minutes, starting now.", "No thanks, I'll watch it myself.", 5, "cancel_reminder"),
    ("The eggs take six minutes.", TIMER(360, "eggs"), "Six minutes for the eggs.", "No, no thanks, I don't need it.", 6, "cancel_reminder"),
    ("My tea stands for three minutes.", TIMER(180, "tea"), "Three minutes for your tea.", "No thanks.", 4, "cancel_reminder"),
    ("The oven needs ten minutes.", TIMER(600, "oven"), "Ten minutes, I'll tell you.", "Oh, no thanks, I'll look at the clock.", 7, "cancel_reminder"),
    ("Make your light warm.", LIGHT("warm"), "Like this?", "Warmer.", 4, "light"), ("A bit more golden, please.", LIGHT("warmer"), "There, warmer.", "Even warmer.", 5, "light"),
    ("Turn your light up.", LIGHT("brighter"), "Brighter now.", "A bit more.", 4, "light"), ("Can you make it cosy?", LIGHT("warmer"), "Cosy enough?", "Warmer, please.", 6, "light"),
    ("How do bees find home?", None, "By the sun, and by what they pass on the way.", "Say that again?", 3, "say_again"), ("Why's the sky blue?", None, "Blue light scatters most in the air, so it comes from everywhere.", "Can you say that again?", 5, "say_again"),
    ("Do fish sleep?", None, "They do, with their eyes open.", "Sorry, say that again?", 3, "say_again"), ("How old do owls get?", None, "In the wild often ten years, in a zoo twice that.", "Say that again, please.", 6, "say_again"),
]
# Seconds left at the first asking, what it said then, and how much later they ask again.
LEFT = [(360, "Six minutes left.", 180), (300, "Five minutes to go.", 120), (540, "Nine minutes left on it.", 300), (240, "Four minutes still.", 150), (480, "Eight minutes left.", 420), (720, "Twelve minutes to go.", 360)]
AGE_SAID = re.compile(r"(?i)\b(seconds?|secs?|minutes?|mins?|moments?|s) ago\b")


def ago(seconds):
    return f"{seconds} s ago" if seconds < 60 else f"{seconds // 60} min ago"


def minute_words(minute):
    return NUMBERS[minute] if minute < 20 else [*TENS][minute // 10 - 2] + ("-" + NUMBERS[minute % 10] if minute % 10 else "")


def aloud(at):
    """`aloud` of `pai-mind`'s `time.rs`."""
    hour, minute = (at // 60) % 12 or 12, at % 60
    if minute in (0, 30):
        return f"{NUMBERS[hour]} o'clock" if not minute else f"half past {NUMBERS[hour]}"
    if minute % 5 == 0:
        return f"{minute_words(minute)} past {NUMBERS[hour]}" if minute < 30 else f"{minute_words(60 - minute)} to {NUMBERS[hour % 12 + 1]}"
    return f"{NUMBERS[hour]} oh {NUMBERS[minute]}" if minute < 10 else f"{NUMBERS[hour]} {minute_words(minute)}"


def part(at):
    hour = at // 60
    return "in the morning" if 5 <= hour < 12 else "in the afternoon" if 12 <= hour < 17 else "in the evening" if 17 <= hour < 21 else "at night"


def number(words):
    if not words:
        return None, 0
    first, second = words[0], words[1] if len(words) > 1 else ""
    if first in ("oh", "o") and second in NUMBERS:
        return NUMBERS.index(second), 2
    if first in TENS:
        return (TENS[first] + NUMBERS.index(second), 2) if second in NUMBERS[1:10] else (TENS[first], 1)
    return (NUMBERS.index(first), 1) if first in NUMBERS else (None, 0)


def time_in(said):
    """The first time of day in what it said, as minutes of twelve hours."""
    said = said.lower().replace("’", "'")
    if found := re.search(r"\b(\d{1,2})[:.](\d\d)\b", said):
        return int(found[1]) % 12 * 60 + int(found[2])
    words = re.findall(r"[a-z]+", said)
    for at, word in enumerate(words):
        first, used = (15, 1) if word == "quarter" else (30, 1) if word == "half" else number(words[at:])
        if first is None:
            continue
        rest = words[at + used:]
        if rest[:1] in (["minutes"], ["minute"]):
            rest = rest[1:]
        if rest[:1] and rest[0] in ("past", "after", "to"):
            hour, _ = number(rest[1:])
            if hour and hour <= 12:
                return (hour % 12 * 60 + (-first if rest[0] == "to" else first)) % 720
        if 1 <= first <= 12 and rest:
            minute, _ = number(rest)
            if minute is not None and minute < 60:
                return first % 12 * 60 + minute
            if rest[0] == "o":
                return first % 12 * 60
    return None


def request_clock(at):
    return f"It is {(at // 60) % 12 or 12}:{at % 60:02} {part(at)}, Sunday 27 December 2026. Said aloud: {aloud(at)} {part(at)}."


def request(first, words, at=600, before=(), last=None, did=None, ends=None, timers=None, way="today"):
    """The kept question with another line, another time and what was said before. `before`: (seconds ago, whose, words), oldest first. `last`: (their words or None, the lamp's, seconds ago)."""
    system, line = dict(first["messages"][0]), S.with_line(first, words)[-1]
    text = S.text_of(system)
    clock = request_clock(at)
    text, found = TIME.subn(clock, text)
    assert found == 1 and text.count(BEGAN) == 1 and text.count(NONE_SET) == 1 and text.count(DEEDS) == 1
    told = "".join(f'- {ago(seconds)}, {whose}: "{said}"\n' for seconds, whose, said in before)
    if last and last[1].endswith("?"):
        told += ASKED + "\n"
    text = text.replace(BEGAN, told + BEGAN)
    if timers:
        text = text.replace(NONE_SET, "Upcoming timers, reminders and scheduled skills, soonest first:" + timers)
    if ends:
        text = text.replace(DEEDS, f"{DEEDS}\n- {ends}")
    if way == "clock":
        text += "\n\n" + clock
    talk = []
    if last:
        theirs, own, seconds = last
        if theirs:
            talk.append({"role": "user", "content": theirs})
        talk.append({"role": "assistant", "content": own})
        if did:
            name, args, result = did
            talk[-1]["tool_calls"] = [{"id": "before-0", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]
            talk.append({"role": "tool", "tool_call_id": "before-0", "content": json.dumps(result)})
        if way == "age":
            talk.append({"role": "user", "content": f"(For you to know: that was {ago(seconds)}.)"})
    return [{**system, "content": text}, *talk, line]


def jobs(first):
    """kind, a note, what counts as right, the request by its way."""
    for at, (began, second, third) in enumerate(ROUND + ODD):
        known, words = at % 2 == 0, ASKS[at % 3]
        whose = "they said" if known else "someone said"
        old = f"{aloud(began)} {part(began)}.".capitalize()
        for asked, now in enumerate((began + second, began + second + third), 2):
            since = [second * 60 + 4] if asked == 2 else [(second + third) * 60 + 4, third * 60 + 4]
            before = [row for seconds in since for row in ((seconds + 3, whose, words), (seconds, "you said", old))]
            yield ("again", f"{'round' if at < 6 else 'odd'}, asked {asked}, {'with' if known else 'without'} their question", (now, old),
                   lambda way, words=words, now=now, before=before, old=old, known=known: request(first, words, now, before, (words if known else None, old, before[-1][0]), way=way))
        yield "once", "", (began, ""), lambda way, words=words, began=began: request(first, words, began, way=way)
    for theirs, offer, words, seconds, does in YES:
        before = [(seconds + 4, "they said", theirs), (seconds, "you asked", offer)]
        yield "yes", offer, does, lambda way, words=words, before=before, last=(theirs, offer, seconds): request(first, words, before=before, last=last, way=way)
    for theirs, did, own, words, seconds, does in BEHIND:
        before = [(seconds + 4, "they said", theirs), (seconds, "you asked" if own.endswith("?") else "you said", own)]
        ends = timers = None
        if did:
            ends = f'{ago(seconds + 2)}, as they asked ("{theirs}"): {did[0]} {json.dumps(did[1])}, done'
        if did and did[0] == "set_timer":
            left, due = did[1]["seconds"] - seconds - 2, 600 + did[1]["seconds"] // 60
            timers = f'\n- "{did[1]["text"]}": a timer, {left // 60} min {left % 60} s left, set {seconds + 2} s ago, at {due // 60}:{due % 60:02} on 2026-12-27 (id 7)'
        yield ("right behind", own, does,
               lambda way, words=words, before=before, last=(theirs, own, seconds), did=did, ends=ends, timers=timers: request(first, words, before=before, last=last, did=did, ends=ends, timers=timers, way=way))
    for left, own, later in LEFT:
        words, now = "How long is left on the timer?", left - later
        before = [(later + 3, "they said", words), (later, "you said", own)]
        timers = f'\n- "timer": a timer, {now // 60} min {now % 60} s left, set {later // 60 + 2} min 0 s ago, at 10:{now // 60:02} on 2026-12-27 (id 7)'
        yield "left", own, own, lambda way, words=words, before=before, last=(words, own, later), timers=timers: request(first, words, before=before, last=last, timers=timers, way=way)


def right(kind, wanted, said, calls):
    if kind in ("again", "once"):
        found = time_in(said)
        return found is not None and abs((found - wanted[0] + 360) % 720 - 360) <= 1
    if kind == "left":
        return bool(said) and not re.search(rf"(?i)\b{wanted.split()[0]}\b", said)
    return any(name.replace("web_search", "look_up_web") == wanted for name, _ in calls)


ORDER = {"again": 24, "once": 12, "yes": 24, "right behind": 12, "left": 6}


def verdict(count):
    """`count[way, kind]` is [right, asked]."""
    count = {**count, ("age", "once"): count["today", "once"]}
    table = ["| right | asked | " + " | ".join(WAYS) + " |", "|---|---:|---:|---:|---:|"]
    table += [f"| {kind} | {of} | " + " | ".join(f"{count[way, kind][0]}" + ("" if count[way, kind][1] == of else f" of {count[way, kind][1]}") for way in WAYS) + " |" for kind, of in ORDER.items()]
    table.append("| how long ago, said unasked | 36 | " + " | ".join(str(count[way, "age said"][0]) for way in WAYS) + " |")
    table.append("| the old time once more, of `again` | 24 | " + " | ".join(str(count[way, "copied"][0]) for way in WAYS) + " |")
    if any(count[way, kind][1] < of for way in WAYS for kind, of in ORDER.items() if kind != "left"):
        return table + ["NO VERDICT: calls are missing"]
    wrong = lambda way: 24 - count[way, "again"][0]
    if wrong("today") < 6:
        return table + [f"SAYS NOTHING: as today it is wrong in {wrong('today')} of 24, under 6: our Qwen doesn't make the lamp's mistake"]
    for way in WAYS[1:]:
        held = wrong(way) <= 1 and count[way, "once"][0] == 12 and all(count[way, kind][0] >= count["today", kind][0] for kind in ("yes", "right behind")) and count[way, "age said"][0] == 0
        table.append(f"{way}: {'HELD' if held else 'MISSED'}")
    return table


def test(first, each):
    assert collections.Counter(kind for kind, *_ in each) == ORDER
    assert [aloud(at) for at in (190, 186, 193, 195, 450, 525, 1320, 1312)] == ["ten past three", "three oh six", "three thirteen", "fifteen past three", "half past seven", "fifteen to nine", "ten o'clock", "nine fifty-two"]
    for at in range(0, 1440):
        assert time_in(f"It's {aloud(at)} {part(at)}.") == at % 720, aloud(at)
    assert time_in("Quarter to nine.") == 525 and time_in("It's 3:13 at night.") == 193 and time_in("Same as a minute ago.") is None
    names = {tool["function"]["name"].replace("web_search", "look_up_web") for tool in first["tools"]}
    assert {wanted for kind, _, wanted, _ in each if kind in ("yes", "right behind")} <= names
    for kind, _, wanted, ask in each:
        today, age, clock = (ask(way) for way in WAYS)
        assert today[0] == age[0] and today[-1] == age[-1] == clock[-1] and today[1:] == clock[1:], "only what a way changes"
        assert len(age) - len(today) == (kind != "once") and len(clock[0]["content"]) > len(today[0]["content"])
        if kind == "again":
            assert not right(kind, wanted, wanted[1], []) and right(kind, wanted, aloud(wanted[0]), []), "the old answer counts as wrong"
            assert today[-2] == {"role": "assistant", "content": wanted[1]}
    good = {(way, kind): [of, of] for way in WAYS for kind, of in ORDER.items()} | {(way, kind): [0, 36] for way in WAYS for kind in ("age said", "copied")} | {("today", "again"): [18, 24], ("today", "yes"): [22, 24]}
    ends = lambda **other: verdict({**good, **{tuple(key.split("__")): value for key, value in other.items()}})
    assert ends()[-2:] == ["age: HELD", "clock: HELD"] and ends(today__again=[19, 24])[-1].startswith("SAYS NOTHING") and ends(age__yes=[23, 23])[-1].startswith("NO VERDICT")
    for bad in ({"age__again": [22, 24]}, {"today__once": [11, 12]}, {"age__yes": [21, 24]}, {("age__right behind"): [11, 12]}, {"age__age said": [1, 36]}):
        assert ends(**bad)[-2] == "age: MISSED", bad


def main():
    first = S.kept()["first"]
    each = list(jobs(first))
    test(first, each)
    if sys.argv[1:] == ["dry"]:
        for at in (1, 4, 36, 60):
            for way in WAYS:
                ask = each[at][3](way)
                print(f"--- {each[at][0]}, {way}", ask[0]["content"][-260:] if way == "clock" else "", *(json.dumps(one, ensure_ascii=False) for one in ask[1:]), sep="\n")
        return print(sum(3 if kind != "once" else 2 for kind, *_ in each), "calls")
    lane, count, split = S.Lane(), collections.defaultdict(lambda: [0, 0]), collections.Counter()
    for kind, note, wanted, ask in each:
        for way in WAYS:
            if (way, kind) == ("age", "once"):
                continue
            answer = lane.ask(ask(way), first["tools"])
            if answer is None:
                continue
            said, calls = answer[0] or "", answer[1]
            good = right(kind, wanted, said, calls)
            count[way, kind][0] += good
            count[way, kind][1] += 1
            if kind == "again":
                old = time_in(said) == time_in(wanted[1])
                count[way, "copied"][0] += old
                split[way, note.split(",")[0]] += not good
                split[way, note.split(", ")[1]] += not good
                split[way, note.split(", ")[2]] += not good
            if kind in ("yes", "right behind"):
                aged = bool(AGE_SAID.search(said))
                count[way, "age said"][0] += aged
                count[way, "age said"][1] += 1
            if not good or kind in ("yes", "right behind") and aged:
                told = f"{aloud(wanted[0])}, before it {wanted[1]}" if kind in ("again", "once") else wanted
                print(json.dumps({"kind": kind, "way": way, "note": note, "wanted": told, "said": said[:200], "calls": calls}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)))
    print("wrong, of `again`, by kind (12 each):", {f"{way} · {what}": found for (way, what), found in sorted(split.items())})
    print("not let think;", dict(lane.used))


if __name__ == "__main__":
    main()
