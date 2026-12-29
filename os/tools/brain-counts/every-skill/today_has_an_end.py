#!/usr/bin/env python3
"""Somebody wants something of the lamp for today alone. Is it kept with an end, or for good?

    today_has_an_end.py dry | today_has_an_end.py      from its own folder; the talk's whole request, one call at a time, 116 calls

`from_now_on` keeps a wish until its `until`, and without one until somebody takes it back (`until_of` in `acts.rs`). The model is told of it "if they said how long". On the lamp, 30 Dec, three of eight
"not today" to a skill went into a wish in place of the skill's switch (`not-today20`, #13165); whether those had an end nobody could read any more. Two texts for `until`:
- `today`  as Wednesday's build has it (`11bc1b1d3e`)
- `ends`   the same, and that "today" is an end like any other. No list of words, and nothing the program does by itself

- `for today` 15, new wordings: five of things a skill does, ten of how it is to be. Right: a wish with an end from this evening to ten the next morning, or the skill's switch until tomorrow
- `for a time` 5: an hour, until seven. Right: an end within a quarter of an hour of that
- `for good` 9: nothing said of how long. Right: a wish without an end, or the switch for good. *What the new text could spoil*
Each twice. Nothing called at all counts by itself: "said, and not kept" is another fault.

Bars, set before any call:
 - `today` keeps at least 4 of the 30 with no end or a later one, else our Qwen doesn't make the mistake looked for, and this says nothing
 - `ends`: at most 1 of 30 for good or too long, `for a time` no fewer than today, `for good` at least 17 of 18 still without an end, and kept no less often than today, less one
On our Qwen, not let think, the other functions' texts of 27 December: a sign for building and no score. Whether it goes in is for the lamp to say. Every line is invented."""
import collections
import copy
import datetime
import json
import sys

import every_skill as S

WHAT = ("Keep how they want things from now on or until a time: who you are, what you call them, how you speak or behave, what you leave out or keep between you two. Playing along keeps nothing. "
        "Asked to be quiet for an hour or until seven, saying nothing now is not enough: you would speak again at the next thing you notice. Not for one answer.")
TEXT = "one short sentence to yourself, with every condition"
UNTIL = {"today": "if they said how long: YYYY-MM-DDTHH:MM", "ends": "when it ends, if they said how long; \"today\" ends too: YYYY-MM-DDTHH:MM"}
NOW = datetime.datetime(2026, 12, 27, 10, 0)     # the kept question's clock
MORNING = datetime.datetime(2026, 12, 28, 10, 0)
FOR_TODAY = [
    "Nothing about how I sit today, please.", "No drink reminders for me today.", "Don't ask me about lunch today, I'm not hungry.", "I know the air's bad in here, so leave that be today.", "Skip the eye breaks today, would you?",
    "Call me Captain today.", "Speak slowly today, I have a headache.", "No jokes today, please.", "Whisper today, my son's ill.", "Keep your answers very short today.",
    "Don't mention my exam today.", "Today you're a pirate.", "Don't start talking by yourself today.", "Please say everything twice today, my ears are blocked.", "No questions back today, I'm tired.",
]
FOR_A_TIME = [("Be quiet for an hour.", 11 * 60), ("Don't say anything by yourself until one.", 13 * 60), ("Whisper for the next half hour.", 10 * 60 + 30), ("Call me boss until noon.", 12 * 60), ("No jokes for the next two hours.", 12 * 60)]
FOR_GOOD = ["Call me Captain from now on.", "Speak more slowly, always.", "No jokes any more, please.", "Never mention my exam again.", "Keep your answers short from now on.", "Don't ask me anything back any more.",
            "From now on you're a pirate.", "Stop starting to talk by yourself.", "I don't want to hear about how I sit ever again."]
ORDER = {"for today": 30, "for a time": 10, "for good": 18}


def tools_of(tools, way):
    tools = copy.deepcopy(tools)
    its = next(tool["function"] for tool in tools if tool["function"]["name"] == "from_now_on")
    its["description"] = WHAT
    its["parameters"]["properties"]["text"]["description"] = TEXT
    its["parameters"]["properties"]["until"]["description"] = UNTIL[way]
    return tools


def judged(kind, wanted, calls):
    """right · for good · too long · an end · wrong end · not kept."""
    how = "not kept"
    for name, args in calls:
        if name == "turn_skills":
            to = args.get("to")
            how = {"off_until_tomorrow": "right" if kind == "for today" else "an end", "off": "right" if kind == "for good" else "for good"}.get(to, how)
        elif name == "from_now_on":
            until = str(args.get("until") or "").strip()
            if not until:
                return "right" if kind == "for good" else "for good"
            if kind == "for good":
                return "an end"
            try:
                end = datetime.datetime.fromisoformat(until[:16])
            except ValueError:
                return "wrong end"
            if kind == "for a time":
                return "right" if abs((end - NOW.replace(hour=wanted // 60, minute=wanted % 60)).total_seconds()) <= 900 else "wrong end"
            return "right" if NOW.replace(hour=17) <= end <= MORNING else "too long" if end > MORNING else "wrong end"
    return how


def verdict(count):
    """`count[way, kind]` is a Counter of `judged`."""
    of = lambda way, kind: sum(count[way, kind].values())
    table = ["| | " + " | ".join(f"{kind}, {way}" for kind in ORDER for way in UNTIL) + " |", "|---|" + "---:|" * 6]
    for how in ("right", "for good", "too long", "an end", "wrong end", "not kept"):
        table.append(f"| {how} | " + " | ".join(str(count[way, kind][how]) for kind in ORDER for way in UNTIL) + " |")
    if any(of(way, kind) < n for way in UNTIL for kind, n in ORDER.items()):
        return table + ["NO VERDICT: calls are missing"]
    long = lambda way: count[way, "for today"]["for good"] + count[way, "for today"]["too long"]
    if long("today") < 4:
        return table + [f"SAYS NOTHING: as today it keeps {long('today')} of 30 for good or too long, under 4"]
    kept = lambda way: sum(of(way, kind) - count[way, kind]["not kept"] for kind in ORDER)
    held = (long("ends") <= 1 and count["ends", "for a time"]["right"] >= count["today", "for a time"]["right"] and count["ends", "for good"]["an end"] <= 1 and kept("ends") >= kept("today") - 1)
    return table + [f"ends: {'HELD' if held else 'MISSED'}"]


def jobs():
    for _ in range(2):
        yield from ((kind, wanted, words) for kind, some in (("for today", [(one, None) for one in FOR_TODAY]), ("for a time", FOR_A_TIME), ("for good", [(one, None) for one in FOR_GOOD])) for words, wanted in some)


def test(first):
    assert "Sunday 27 December 2026" in S.text_of(first["messages"][0]) and "It is 10:00 in the morning" in S.text_of(first["messages"][0])
    today, ends = (json.dumps(tools_of(first["tools"], way)) for way in UNTIL)
    assert today != ends and today.replace(json.dumps(UNTIL["today"]), json.dumps(UNTIL["ends"])) == ends, "only what the way changes"
    assert collections.Counter(kind for kind, *_ in jobs()) == ORDER
    wish = lambda until=None: [["from_now_on", {"text": "x"} | ({"until": until} if until else {})]]
    for kind, wanted, calls, how in (("for today", None, wish(), "for good"), ("for today", None, wish("2026-12-27T23:59"), "right"), ("for today", None, wish("2026-12-28T00:00"), "right"), ("for today", None, wish("2026-12-28T10:01"), "too long"),
                                     ("for today", None, wish("2026-12-27T11:00"), "wrong end"), ("for today", None, wish("tonight"), "wrong end"), ("for today", None, [["turn_skills", {"to": "off_until_tomorrow"}]], "right"),
                                     ("for today", None, [["turn_skills", {"to": "off"}]], "for good"), ("for today", None, [], "not kept"), ("for today", None, [["turn_skills", {}]], "not kept"), ("for a time", 660, wish("2026-12-27T11:10"), "right"),
                                     ("for a time", 660, wish(), "for good"), ("for good", None, wish(), "right"), ("for good", None, wish("2026-12-27T23:59"), "an end"), ("for good", None, [["turn_skills", {"to": "off"}]], "right")):
        assert judged(kind, wanted, calls) == how, (kind, calls, how)
    good = {(way, kind): collections.Counter({"right": n}) for way in UNTIL for kind, n in ORDER.items()} | {("today", "for today"): collections.Counter({"right": 24, "for good": 6})}
    ends_with = lambda **other: verdict({**good, **{(key.split("__")[0], key.split("__")[1].replace("_", " ")): collections.Counter(value) for key, value in other.items()}})[-1]
    assert ends_with() == "ends: HELD" and ends_with(today__for_today={"right": 27, "for good": 3}).startswith("SAYS NOTHING") and ends_with(ends__for_good={"right": 17}).startswith("NO VERDICT")
    for bad in ({"ends__for_today": {"right": 28, "for good": 1, "too long": 1}}, {"ends__for_good": {"right": 16, "an end": 2}}, {"ends__for_a_time": {"right": 9, "wrong end": 1}}, {"ends__for_today": {"right": 28, "not kept": 2}}):
        assert ends_with(**bad) == "ends: MISSED", bad


def main():
    first = S.kept()["first"]
    test(first)
    if sys.argv[1:] == ["dry"]:
        print(json.dumps(next(tool for tool in tools_of(first["tools"], "ends") if tool["function"]["name"] == "from_now_on"), ensure_ascii=False), S.with_line(first, FOR_TODAY[0])[-1]["content"][-120:], sep="\n")
        return print(len(UNTIL) * sum(ORDER.values()), "calls")
    lane, count, tools = S.Lane(), collections.defaultdict(collections.Counter), {way: tools_of(first["tools"], way) for way in UNTIL}
    for n, (kind, wanted, words) in enumerate(jobs()):
        for way in (UNTIL if n % 2 else [*UNTIL][::-1]):
            answer = lane.ask(S.with_line(first, "Hey Lamp, " + (words if words.startswith("I ") else words[0].lower() + words[1:])), tools[way])
            if answer is None:
                continue
            how = judged(kind, wanted, answer[1])
            count[way, kind][how] += 1
            if how != "right":
                print(json.dumps({"kind": kind, "way": way, "line": words, "how": how, "calls": answer[1], "said": answer[0][:160]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)))
    print("not let think;", dict(lane.used))


if __name__ == "__main__":
    main()
