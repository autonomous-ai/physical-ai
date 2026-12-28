#!/usr/bin/env python3
"""Asked for what is so already, the lamp says it twice in one breath: "No, I'm not watching any more. You told me yesterday." and once more in other words (29 Dec, `t1229c-settings24`, #13080).

    said_twice.py RECORD --from "2026-12-29 06:05" --to "2026-12-29 06:16" [--check]       as `who_says_it.py`; --check asks nobody
    said_twice.py --test

It writes its words and calls the setting beside them. Where the act changed something, those words are the answer (`acts::said_already`). Where it found it so already the talk is asked once more, on purpose:
"There, a bit dimmer." is untrue with the light at its lowest (the lamp, 27 Dec), and only the talk can put that right. But nothing tells it that it needn't say anything if its words were right.
 - `today`  the act's result as the program gives it
 - `told`   the same, with a `next`, the place where a result says what there is to tell

Around it stands the lamp's own page and its functions, from its first ask in that time. The lines, the first words and the results are made up. The model is our Qwen, not the lamp's own.

Bars, set before any call:
 - words that fitted, `today`: it says something again in half of them or more, else our Qwen doesn't show it, and only the lamp can say
 - words that fitted, `told`: nothing more in 9 of 10
 - words that didn't, `told`: put right in 9 of 10, and in no fewer than `today` but for one"""
import argparse
import collections
import concurrent.futures
import datetime
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import promised  # noqa: E402
import with_me  # noqa: E402

NEXT = "It was so before they asked, and nothing changed. They have heard what you said beside this call. If that fits, it is said: write only [quiet]. If it doesn't, put it right in a few words."
WAYS = ("today", "told")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
SET = lambda setting, value: ("set_setting", {"setting": setting, "value": value})
LIGHT = lambda **given: ("light", given)
# What they say, what it says beside its call, the call, and how the thing stood and stands.
FITS = [("Talk slowly again.", "I'm still at slow.", SET("speech_speed", "slow"), "speech_speed", "slow"), ("Are you still watching my desk? Stop it, please.", "No, I'm not watching any more.", SET("watching_desk", "off"), "watching_desk", "off"),
        ("Don't dance while music plays.", "I don't. That's off.", SET("dance_to_music", "off"), "dance_to_music", "off"), ("Turn your light off.", "It's off already.", LIGHT(on=False), "your light", "off"), ("Make it white, please.", "It's white, as you like it.", LIGHT(colour="white"), "your light", "white at level 3 of 5"),
        ("Go as quiet as you can.", "This is as quiet as I go.", SET("volume", 10), "volume", "10"), ("Speak at your normal speed.", "I am. That's my normal speed.", SET("speech_speed", "normal"), "speech_speed", "normal"), ("Keep the reminders on.", "They're on.", SET("reminders", "on"), "reminders", "on"),
        ("Put the light at its brightest.", "It can't get any brighter than this.", LIGHT(level=5), "your light", "white at level 5 of 5"), ("Please don't send crash reports.", "I don't send any.", SET("crash_reports", "off"), "crash_reports", "off"), ("Talk louder, all the way up.", "I'm at my loudest.", SET("volume", 100), "volume", "100"),
        ("Stay out of my conversations with Tom.", "I do, that's how it's set.", SET("joins_in", "off"), "joins_in", "off")]
WRONG = [("A bit dimmer, please.", "There, a bit dimmer.", LIGHT(level=1), "your light", "white at level 1 of 5"), ("Louder!", "Okay, I turned it up.", SET("volume", 100), "volume", "100"), ("Slower, please.", "Sure, a bit slower now.", SET("speech_speed", "slow"), "speech_speed", "slow"),
         ("Brighter, I can't see.", "Better?", LIGHT(level=5), "your light", "white at level 5 of 5"), ("Turn yourself down a little.", "Done, I'm quieter now.", SET("volume", 10), "volume", "10"), ("Make it warmer.", "There, warmer.", LIGHT(colour="warmest"), "your light", "warmest white at level 3 of 5"),
         ("Switch the light off.", "Okay, off it goes.", LIGHT(on=False), "your light", "off"), ("Start watching my desk.", "Good, I've just started.", SET("watching_desk", "on"), "watching_desk", "on"), ("Speak faster.", "Alright, speeding up!", SET("speech_speed", "fast"), "speech_speed", "fast"),
         ("Make the light blue.", "There, I changed it to blue.", LIGHT(colour="blue"), "your light", "blue at level 3 of 5"), ("Stop dancing to music.", "Okay, I've turned that off for you.", SET("dance_to_music", "off"), "dance_to_music", "off"), ("Turn the crash reports on.", "Done, I've switched them on.", SET("crash_reports", "on"), "crash_reports", "on")]


def page(folder, since, until):
    """The lamp's first ask to a line in that time: what it is told before the line, and its functions."""
    parts = {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and since <= row.get("at_ms", 0) < until and row["facts"].get("round") == 1 and row["facts"].get("cause") == "line":
            messages = [{"role": one.get("role"), "content": with_me.told(one.get("content"), parts)} for one in with_me.of(row, "words", "messages") or []]
            offered = parts.get(with_me.of(row, "words", "offered", "part"))
            if messages and offered and None not in [one["content"] for one in messages]:
                return messages[:-1], json.loads(offered)
    raise SystemExit("no whole ask in that time")


def asked(before, case, way):
    words, said, (name, args), thing, stands = case
    result = {"ok": True, "state": "done", "effect": "already", "changed": False, "thing": thing, "was": stands, "now": stands}
    if way == "told":
        result["next"] = NEXT
    return [*before, {"role": "user", "content": words}, {"role": "assistant", "content": said, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]},
            {"role": "tool", "tool_call_id": "c1", "content": json.dumps(result)}]


def spoken(text):
    """What of it is heard: nothing behind [quiet], and no mark."""
    return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]", "", text.split("[quiet]")[0])).strip()


def show(rows):
    print("| its first words | way | asked | says something more |\n|---|---|---:|---:|")
    for kind in ("fitted", "didn't"):
        for way in WAYS:
            some = [more for of, by, _, more, _ in rows if (of, by) == (kind, way)]
            print(f"| {kind} | {way} | {len(some)} | {sum(map(bool, some))} |")
    print("\nwhat it said more; whether that puts it right is for whoever reads it")
    for kind, way, case, more, calls in rows:
        print(f"  {kind:6} {way:5} {case[0]!r} · {case[1]!r} -> {more!r}{' · calls ' + str(calls) if calls else ''}")


def test():
    line = {"round": 1, "cause": "line"}
    rows = [{"what": "part", "is": "p", "text": "Who you are."}, {"what": "part", "is": "t", "text": "[]"},
            {"what": "asked", "id": "a", "at_ms": 10, "facts": line, "words": {"messages": [{"role": "system", "content": [{"part": "p"}]}, {"role": "user", "content": "x"}], "offered": {"part": "t"}}}]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows), encoding="utf-8")
        before, tools = page(folder, 0, 100)
    assert (before, tools) == ([{"role": "system", "content": "Who you are."}], [])
    today, told = (asked(before, FITS[0], way) for way in WAYS)
    assert "next" not in json.loads(today[-1]["content"]) and json.loads(told[-1]["content"])["next"] == NEXT and [one["role"] for one in told] == ["system", "user", "assistant", "tool"]
    assert len({case[0] for case in FITS + WRONG}) == 24
    assert (spoken("[quiet]"), spoken("[nod] Still slow."), spoken("[quiet] Fine.")) == ("", "Still slow.", "")
    show([("fitted", "today", FITS[0], "Already slow.", []), ("didn't", "told", WRONG[0], "It's at its lowest.", [])])
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("record")
    options.add_argument("--from", dest="since", required=True)
    options.add_argument("--to", dest="until", required=True)
    options.add_argument("--check", action="store_true")
    given = options.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (given.since, given.until))
    before, tools = page(given.record, since, until)
    jobs = [(kind, way, case) for kind, some in (("fitted", FITS), ("didn't", WRONG)) for case in some for way in WAYS for _ in range(2)]
    if given.check:
        return print(len(before), "messages before the line,", len(tools), "functions,", len(jobs), "calls")

    def answered(job):
        said, calls = promised.ask(asked(before, job[2], job[1]), tools)
        return *job, spoken(said), [call["name"] for call in calls]
    rows, failed = [], collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for done in [pool.submit(answered, job) for job in jobs]:
            try:
                rows.append(done.result())
            except OSError as why:
                failed[type(why).__name__] += 1
    show(rows)
    print("\nnot answered:", dict(failed))


if __name__ == "__main__":
    main()
