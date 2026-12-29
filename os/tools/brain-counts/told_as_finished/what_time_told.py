#!/usr/bin/env python3
"""Somebody asks what time it is, and the lamp says a wrong one. What was the talk really sent (Builder 4, #13165, 8202225800)?

    python3 -B -I what_time_told.py [--from MS] [--until MS] DAY...
    python3 -B -I what_time_told.py --test

DAY: `day.*.jsonl` of memory's record, packed or not, or a folder of them. Asks no model. Prints clock times, codes and counts, and no other word of anybody's.

For each time question answered aloud, from its first request (`asked`, round 1):
  told    the time in its paragraph "The time", and how far that is from the clock as it was asked
  last    the time in the lamp's own last answer, where that stands as a message of its own before the question, and how old it was told to be (the age is in the trial's build alone)
  as      how its last answer said it, and how the time it was told is said aloud there: "round" ("ten past three", "half past", "ten to five", "o'clock") or "numbers" ("three oh six"), as core-loop-m2 asks (8202373765)
  behind  how many characters stand between the end of each of the two and the end of the question
  said    the time it said, and where that stands in the request: "told", "last", "list" (elsewhere in what it was told), "nowhere"
Wrong is what differs from the time it was told by a minute or more, or, where that one was old, from the clock.

Causes, in this order, each wrong one once:
  ours      the time it was told was missing, or two minutes or more from the clock
  copied    the right time stood there, and it said the one of its own last answer
  the list  the right time stood there, and what it said stands elsewhere in the request
  neither   the right time stood there, and what it said stands nowhere
And beside it, what a cause needs to be one: of all questions with *another* time in the last answer, how many said that one and how many the right one; and of those with none, how many were right."""
import argparse, collections, datetime, json, pathlib, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "nobody-with-it"))
import count

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ASKS = re.compile(r"\b(what time is it|what's the time|what is the time|what time it is|have you got the time)\b(?! (in|there|over)\b)", re.I)
TOLD = re.compile(r"The time\nIt is (\d+):(\d\d) ")
ALOUD = re.compile(r"Said aloud: ([^.]*)")
AGE = re.compile(r"\(For you to know: that was (.*?)\.\)")
UNITS = {word: n for n, word in enumerate("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split())}
TENS = {"twenty": 20, "thirty": 30, "forty": 40, "fifty": 50}
HALF_DAY = 720


def number(words):
    """The number at the front of `words`, below sixty, and how many words it takes."""
    if words and words[0] in TENS:
        if len(words) > 1 and 0 < UNITS.get(words[1], 0) < 10:
            return TENS[words[0]] + UNITS[words[1]], 2
        return TENS[words[0]], 1
    if words and words[0] in UNITS:
        return UNITS[words[0]], 1
    if words and words[0].isdigit() and int(words[0]) < 60:
        return int(words[0]), 1
    return None, 0


def times(text):
    """Every clock time in `text`, as minutes of half a day."""
    words = re.findall(r"\d+:\d\d|\d+|[a-z']+", (text or "").lower().replace("’", "'").replace("-", " "))
    found, at = [], 0
    while at < len(words):
        rest = words[at:]
        if ":" in rest[0]:
            hour, minute = map(int, rest[0].split(":"))
            if hour < 24 and minute < 60:
                found.append((hour * 60 + minute) % HALF_DAY)
            at += 1
            continue
        part, long = {"half": (30, 1), "quarter": (15, 1)}.get(rest[0], (None, 0))
        if part is None:
            part, long = number(rest)
        if part is None:
            at += 1
            continue
        behind = rest[long:]
        if behind and behind[0] in ("minutes", "minute"):
            behind, long = behind[1:], long + 1
        if behind and behind[0] in ("past", "after", "to", "before", "till"):
            hour, more = number(behind[1:])
            if hour and hour <= 12:
                found.append((hour * 60 + (part if behind[0] in ("past", "after") else -part)) % HALF_DAY)
                at += long + 1 + more
                continue
        if long == 1 and 1 <= part <= 12 and rest[0] not in ("half", "quarter"):
            if behind and behind[0] in ("o'clock", "oclock"):
                found.append(part * 60 % HALF_DAY)
                at += 2
                continue
            if len(behind) > 1 and behind[0] in ("oh", "o") and 0 < UNITS.get(behind[1], 0) < 10:
                found.append((part * 60 + UNITS[behind[1]]) % HALF_DAY)
                at += 3
                continue
            minute, more = number(behind)
            if minute is not None and minute >= 10 and not behind[0].isdigit():
                found.append((part * 60 + minute) % HALF_DAY)
                at += 1 + more
                continue
        at += 1
    return found


def apart(one, other):
    """How many minutes `one` is behind `other` on the dial, less than none where it is ahead."""
    return (other - one + HALF_DAY // 2) % HALF_DAY - HALF_DAY // 2


def dial(minute):
    return "none" if minute is None else f"{minute // 60 or 12}:{minute % 60:02}"


def form(text):
    """How a clock time in it is said, as people say it roughly or by its numbers."""
    if not times(text):
        return None
    return "round" if re.search(r"\b(past|after|to|before|till)\s+(" + "|".join([*list(UNITS)[1:13], r"\d"]) + r")\b|\bo['’]?clock\b", text, re.I) else "numbers"


def questions(rows):
    """Each time question answered, by its decision: when, the request's messages, what was said, and by which model."""
    parts, asked, left = {}, {}, collections.Counter()
    for row in rows:
        facts, words = {**row, **(row.get("facts") or {})}, {**row, **(row.get("words") or {})}
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked" and facts.get("cause") == "line" and facts.get("round") == 1:
            if row.get("withheld") or not words.get("messages"):
                left["words kept out of the record"] += 1
                continue
            messages = [dict(message) for message in words["messages"]]
            for message in messages:
                message["content"] = count.whole(message, parts) if message.get("content") is not None else ""
            if messages[-1]["role"] == "user" and ASKS.search(messages[-1]["content"] or ""):
                asked[name] = {"at_ms": row["at_ms"], "messages": messages, "model": facts.get("model"), "said": "", "calls": []}
        elif what == "answered" and name in asked:
            # It is asked once more behind its answer whether anything is left to do, and says "Nothing.": what was said is the first
            # of its answers that has a time in it, else the first with words (the PM, 8202988156).
            text = words.get("text") or ""
            if text and (not asked[name]["said"] or times(text) and not times(asked[name]["said"])):
                asked[name]["said"] = text
            asked[name]["calls"] += [call.get("name") for call in words.get("calls") or []]
        elif what == "ended" and name in asked:
            asked[name]["ended"], asked[name]["sent"] = bool(facts.get("said")), words.get("sent") or ""
    for one in asked.values():
        one["said"] = one["said"] or one.get("sent", "")
        if "ended" not in one:
            left["no end in the record"] += 1
        elif not one["ended"]:
            left["asked and never said aloud"] += 1
        elif not one["said"]:
            left["said aloud, and its words aren't in the record"] += 1
        elif not times(one["said"]):
            left["answered with no time in it"] += 1
        else:
            yield one, left
    yield None, left


def seen(one):
    messages = one["messages"]
    clock = datetime.datetime.fromtimestamp(one["at_ms"] / 1000, ZONE)
    now = (clock.hour * 60 + clock.minute) % HALF_DAY
    whole = "\n".join(message["content"] or "" for message in messages)
    found = TOLD.search(whole)
    told = (int(found[1]) * 60 + int(found[2])) % HALF_DAY if found else None
    own = next((n for n in range(len(messages) - 2, 0, -1) if messages[n]["role"] == "assistant"), None)
    last = next(iter(times(messages[own]["content"])), None) if own is not None else None
    age = next((AGE.search(message["content"])[1] for message in messages[(own or 0) + 1:] if own is not None and AGE.search(message["content"] or "")), None)
    behind = lambda n, at: len(messages[n]["content"]) - at + sum(len(message["content"] or "") for message in messages[n + 1:])
    system = messages[0]["content"]
    inside = TOLD.search(system)
    said = times(one["said"])[0]
    others = times(whole[:found.start()] + "\n" + whole[found.end():].split("Said aloud: ", 1)[-1].split(". ", 1)[-1]) if found else times(whole)
    right = told if told is not None and abs(apart(told, now)) < 2 else now
    stands = "told" if said == told else "last" if said == last else "list" if said in others else "nowhere"
    wrong = said != right
    cause = None
    if wrong:
        cause = "ours" if told is None or abs(apart(told, now)) >= 2 else {"last": "copied", "list": "the list"}.get(stands, "neither")
    return {"clock": clock, "now": now, "told": told, "last": last, "age": age, "said": said, "stands": stands, "wrong": wrong, "off": apart(said, right), "cause": cause,
            "told_behind": behind(0, inside.end()) if inside else None, "last_behind": behind(own, len(messages[own]["content"])) if own is not None else None,
            "last_as": form(messages[own]["content"]) if last is not None else None, "told_as": form((ALOUD.search(whole[found.start():]) or [0, ""])[1]) if found else None, "own": own is not None, "looked": "the_time" in one["calls"], "model": one["model"], "right": right, "said_as": form(one["said"])}


def report(rows, out=print):
    some, left = [], collections.Counter()
    for one, left in questions(rows):
        if one:
            some.append(seen(one))
    if not some:
        out("no time question answered aloud in it: NOT COUNTED")
        return some
    some.sort(key=lambda one: one["clock"])
    out("| asked | told | from the clock | said there as | its last answer | said as | how old, as told | told, characters before the end | last answer, the same | said | said as | which stands | off by | cause |")
    out("|---|---|---:|---|---|---|---|---:|---:|---|---|---|---:|---|")
    for one in some:
        gap = "" if one["told"] is None else f"{apart(one['told'], one['now']):+d}"
        last = dial(one["last"]) if one["last"] is not None else "no time in it" if one["own"] else "none"
        out(f"| {one['clock']:%d %b %H:%M:%S} | {dial(one['told'])} | {gap} | {one['told_as'] or ''} | {last} | {one['last_as'] or ''} | {one['age'] or ''} | {one['told_behind'] or ''} | {'' if one['last_behind'] is None else one['last_behind']} | {dial(one['said'])}"
            f"{', looked up' if one['looked'] else ''} | {one['said_as']} | {one['stands']} | {one['off'] if one['wrong'] else 0} | {one['cause'] or 'right'} |")
    out("")
    wrong = [one for one in some if one["wrong"]]
    out(f"questions {len(some)}, wrong {len(wrong)}: " + ", ".join(f"{cause} {sum(one['cause'] == cause for one in wrong)}" for cause in ("ours", "copied", "the list", "neither")))
    for name, group in (("no age beside its last answer", [one for one in some if not one["age"]]), ("with the age", [one for one in some if one["age"]])):
        other = [one for one in group if one["last"] is not None and one["last"] != one["right"]]
        none = [one for one in group if one["last"] is None]
        same = len(group) - len(other) - len(none)
        out(f"{name}: another time in its last answer {len(other)}, said that one {sum(one['said'] == one['last'] for one in other)}, the right one {sum(not one['wrong'] for one in other)}"
            f" · no time in it, or no last answer {len(none)}, right {sum(not one['wrong'] for one in none)} · the same time in it {same}")
    for name in ("round", "numbers"):
        group = [one for one in some if one["last"] is not None and one["last"] != one["right"] and one["last_as"] == name]
        out(f"another time in its last answer, said as {name}: {len(group)}, wrong {sum(one['wrong'] for one in group)}, of them said that same time {sum(one['wrong'] and one['said'] == one['last'] for one in group)}")
    numbers = [one for one in some if one["told_as"] == "numbers"]
    out(f"told by its numbers {len(numbers)}, and said roughly all the same {sum(one['said_as'] == 'round' for one in numbers)}")
    out("models: " + ", ".join(f"{name} {n}" for name, n in collections.Counter(one["model"] for one in some).items()))
    out("left out: " + (", ".join(f"{why} {n}" for why, n in left.items() if n) or "none"))
    return some


def test():
    for text, minute in (("It's ten to five.", 290), ("Two minutes to five.", 298), ("It's half past five in the morning.", 330), ("Five thirty-three in the morning.", 333), ("five oh one", 301), ("It's 5:07.", 307),
                         ("Quarter past three at night.", 195), ("It is twelve o'clock.", 0), ("five to one", 55), ("seventeen past four", 257), ("It's three ten.", 190)):
        assert times(text) == [minute], (text, times(text))
    for text, how in (("Half past five in the morning.", "round"), ("two minutes to five", "round"), ("It's five o'clock.", "round"), ("Three oh six.", "numbers"), ("5:07", "numbers"), ("Here to help.", None)):
        assert form(text) == how, text
    for text in ("I have two lamps.", "One moment.", "Four minutes, starting now.", "It is Sunday 20 December 2026."):
        assert times(text) == [], (text, times(text))
    # Each minute of half a day as `time.rs` says it.
    words = {n: word for word, n in UNITS.items()}
    say = lambda n: words[n] if n < 20 else next(word for word, ten in TENS.items() if ten == n - n % 10) + (f"-{words[n % 10]}" if n % 10 else "")
    for hour in range(1, 13):
        for minute in range(60):
            following = words[hour % 12 + 1]
            text = (f"{words[hour]} o'clock" if minute == 0 else f"half past {words[hour]}" if minute == 30 else f"{say(minute)} past {words[hour]}" if minute % 5 == 0 and minute < 30
                    else f"{say(60 - minute)} to {following}" if minute % 5 == 0 else f"{words[hour]} oh {words[minute]}" if minute < 10 else f"{words[hour]} {say(minute)}")
            assert times(text) == [(hour * 60 + minute) % HALF_DAY], (text, times(text))
    base = int(datetime.datetime(2026, 12, 30, 5, 32, 10, tzinfo=ZONE).timestamp() * 1000)
    made = [{"what": "part", "is": "p", "text": "Persona."}]

    def ask(name, told, last, said, age=None, more="", question="What time is it?", ended=True):
        time = f"\n\nThe time\nIt is {told}, Wednesday 30 December 2026. Said aloud: whatever. Your clock read this as you were asked: answer from it." if told else ""
        messages = [{"role": "system", "content": [{"part": "p"}, time + more]}]
        if last:
            messages += [{"role": "user", "content": "“What time is it?”"}, {"role": "assistant", "content": last}]
            messages += [{"role": "user", "content": f"(For you to know: that was {age}.)"}] if age else []
        messages.append({"role": "user", "content": question})
        made.extend([{"id": name, "at_ms": base, "what": "asked", "facts": {"cause": "line", "cause_id": name, "round": 1, "model": "m"}, "words": {"messages": messages}},
                     {"id": name, "at_ms": base + 900, "what": "answered", "facts": {"round": 1, "ended": "whole"}, "words": {"text": said, "calls": []}},
                     {"id": name, "at_ms": base + 999, "what": "ended", "facts": {"said": ended}, "words": {}}])

    ask("right", "5:32 in the morning", None, "Five thirty-two.")
    ask("copied", "5:32 in the morning", "Half past five in the morning.", "Half past five in the morning.")
    ask("aged", "5:32 in the morning", "Half past five in the morning.", "Half past five in the morning.", age="2 min ago")
    ask("not-copied", "5:32 in the morning", "Half past five in the morning.", "Five thirty-two.")
    ask("old", "5:20 in the morning", "Half past five.", "Twenty past five.")
    ask("missing", None, None, "Ten to four.")
    ask("list", "5:32 in the morning", "Here's a joke.", "Five fifteen.", more="\n- 17 min ago you said: “Five fifteen.”")
    ask("made-up", "5:32 in the morning", "Half past five.", "Two minutes to six.")
    ask("thrown", "5:32 in the morning", None, "Five thirty-two.", ended=False)
    ask("no-time", "5:32 in the morning", None, "Hm?")
    # As the lamp writes them: the answer, a second round behind it, and the end (30 Dec 4:52, "Ten to five in the morning.").
    ask("two-rounds", "4:52 in the morning", "Ten to five in the morning.", "Ten to five in the morning.")
    made.insert(-1, {"id": "two-rounds", "at_ms": base + 950, "what": "answered", "facts": {"round": 2, "ended": "whole"}, "words": {"text": "Nothing.", "calls": []}})
    for row in made[-4:]:
        row["at_ms"] -= 40 * 60_000
    ask("elsewhere", "5:32 in the morning", None, "Ten to four.", question="What time is it in London?")
    lines = []
    some = report(made, lines.append)
    assert sorted(str(one["cause"]) for one in some) == sorted(["None", "copied", "copied", "copied", "None", "ours", "ours", "the list", "neither"]), [one["cause"] for one in some]
    text = "\n".join(lines)
    assert "questions 9, wrong 7: ours 2, copied 3, the list 1, neither 1" in text, text
    assert "with the age: another time in its last answer 1, said that one 1, the right one 0" in text, text
    assert "asked and never said aloud 1, answered with no time in it 1" in text, text
    assert "said as round: 6, wrong 5, of them said that same time 3" in text, text
    assert "joke" not in text and "Persona" not in text and "London" not in text
    assert report([], lines.append) == [] and "NOT COUNTED" in lines[-1]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--from", dest="since", type=int, default=0)
    given.add_argument("--until", type=int)
    given.add_argument("day", nargs="+")
    given = given.parse_args()
    if given.until:
        count.UNTIL_MS = given.until
    # A part is written once, maybe before `--from`.
    report(row for row in count.rows(given.day) if row.get("what") == "part" or row.get("at_ms", 0) >= given.since)


if __name__ == "__main__":
    main()
