#!/usr/bin/env python3
"""The 48 look-ups of a night in one print (`t1229a-look48`, 29 Dec, #13080; the same 48 again on the evening's build): what was asked, what they heard meanwhile, what it told of the find, and when; and
under it the numbers that decide what is on trial. No model is asked, nothing is written down. **It prints words: only for played questions about public things.**

    forty_eight.py RECORD BUS... --from "2026-12-29 02:00" --to "2026-12-29 02:33"
    forty_eight.py --test

RECORD: the folder with `day.*.jsonl`. BUS as in `seconds.py`: hearing/line voice/state act/request act/progress robot/outcome.

**First over last night, as what it should say there is known:** words of its own beside the call 40 of 46 (Mood 2), heard within 8 s 39 of 48, a promise with nothing after it 3. If it says otherwise, it is
the script that is wrong, and tonight isn't read with it.
*A promise is kept when they hear what came,* so each answer is held against the bus: were its words played? And one question was the mind's own note that it had
been called and hadn't caught the rest, which nobody asked.

What is on trial tonight, by bars set before (Mood 2, 29 Dec, 6:29; mine, 6:38):
 - words of its own beside the call: at most 5 of 48 and the sentence stays · 6 to 24, it helps and isn't enough · more, it goes out
 - "let me look" with no look behind it: more than once, and it goes out
 - a promise to look once more, and nothing after it: at most 1 (3 last night), else `21175d9be9` did nothing
 - a look nobody announced behind more than one answer: `21175d9be9` goes out
 - "The pages don't agree. Let me look again." with a look in it, said before the answer: at most 1 (0 last night; `5fef064dce`). Without this the line below would be green for the wrong words
 - the find is heard within 8 s: 43 of 48
Whether an answer is right a person reads, against the web. What says that it looks is found by words here, and each such line is shown, so that a person can say where that is wrong."""
import argparse
import datetime
import json
import pathlib
import re
import sys
import tempfile

import seconds
import with_me

# How the mind's own note ends, where a line held nothing to answer (`held.rs`): no question of anybody's.
NOTHING_ASKED = "Choose as a person would.)"
LOOKS = re.compile(r"\b(let me|i'?ll|i will|i'?m|lemme|just)\b[^.!?]{0,40}\b(look|check|find|search|see|try|dig|ask)\w*\b|\b(checking|looking)\b|one (second|moment)|hang on|hold on|once more", re.I)
AGAIN = re.compile(r"\b(let me|i'?ll|i will|i'?m)\b[^.!?]{0,40}\b(again|once more|another|other words|different words|keep looking)\b", re.I)


def plain(text):
    return " ".join(re.sub(r"\[[^\]]*\]", "", text or "").split())


def questions(record, since, until):
    """Each line of a person's, in order: when it was asked, their words, what it said beside its calls, whether it looked, and each turn that told a find."""
    parts, rows = {}, {}
    for row in with_me.rows(record):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif since <= row.get("at_ms", 0) < until and row.get("id"):
            rows.setdefault(row["id"], []).append(row)
    lines, finds = [], []
    for own in rows.values():
        asked = next((row for row in own if row["what"] == "asked" and row["facts"].get("round") == 1), None)
        messages = with_me.of(asked, "words", "messages") or [] if asked else []
        last = (with_me.told(messages[-1].get("content"), parts) or "") if messages else ""
        said, looked, by = [], 0, None
        for row in own:
            if row["what"] != "answered":
                continue
            calls = with_me.of(row, "words", "calls") or []
            looks = sum(call.get("name") == "web_search" for call in calls)
            if looks and not by:
                by = seconds.bridge(row)
            looked += looks
            say = next((call["args"]["say"] for call in calls if isinstance(call.get("args"), dict) and call["args"].get("say")), "")
            words = plain(with_me.of(row, "words", "text"))
            words = "" if words == "nothing" else words
            said += [words or (f"({say})" if say else "")]
        said = [one for one in said if one]
        if last.startswith(seconds.NOTE):
            finds.append({"at": asked["at_ms"], "said": " ".join(said), "looks": looked})
        elif asked and asked["facts"].get("cause") == "line" and not last.rstrip().endswith(NOTHING_ASKED):
            lines.append({"at": asked["at_ms"], "line": asked["facts"].get("cause_id"), "they": " ".join(last.split())[-160:], "said": said, "looks": looked, "by": by, "finds": []})
    lines.sort(key=lambda one: one["at"])
    for find in sorted(finds, key=lambda one: one["at"]):
        # The newest line before it that looked.
        of = [one for one in lines if one["at"] <= find["at"] and one["looks"]]
        if of:
            of[-1]["finds"].append(find)
    # Asked anew as its better words came, a line is one question: the one that looked, else the last.
    best = {}
    for one in lines:
        had = best.get(one["line"])
        if had is None or (bool(one["finds"]), bool(one["looks"]), one["at"]) > (bool(had["finds"]), bool(had["looks"]), had["at"]):
            best[one["line"]] = one
    return sorted(best.values(), key=lambda one: one["at"])


def letters(text):
    return len("".join(text.split()))


def sounded(lines, rows):
    """Marks each find whose words were played. Which one a turn said is told by its length: `act/progress` tells of its end how many characters were played, spaces left out. **Not by when its id first came
    up:** a find that comes while the one before still waits takes its place under the same id, so by that seven answers "were never heard" that had been said whole (29 Dec, 9:43). A turn that was cut, or
    whose length fits none, said the newest find that had been written by its start. Returns how many turns ended whole and fit none: with any, look before believing it."""
    turns, odd = {}, 0
    for at, topic, body in rows:
        name = str(body.get("id", ""))
        if topic == "act/progress" and name.startswith("found-"):
            turn = turns.setdefault(name, {})
            if body.get("status") == "started":
                turn.setdefault("at", at)
            elif body.get("heard") is not None:
                turn.update(played=body["heard"], whole=body.get("status") == "done")
    for one in lines:
        for find in one["finds"]:
            find["heard"] = False
    for turn in sorted((turn for turn in turns.values() if "at" in turn), key=lambda turn: turn["at"]):
        of = next((one for one in reversed(lines) if one["at"] <= turn["at"] and one["looks"]), None)
        there = [find for find in of["finds"] if find["at"] <= turn["at"]] if of else []
        fits = [find for find in there if letters(find["said"]) == turn.get("played") and not find["heard"]]
        if there:
            (fits or there)[-1]["heard"] = True
            odd += bool(turn.get("whole") and not fits)
    return odd


def why_silent(lines, rows):
    """For each question with an answer that was written and never heard: what the bus says from the first look's note on, until the next question. Steps and seconds, no words."""
    for n, one in enumerate(lines):
        if not (one["finds"] and one["finds"][-1]["said"] and not one["finds"][-1]["heard"]):
            continue
        end = lines[n + 1]["at"] if n + 1 < len(lines) else one["at"] + 60_000
        print(f"\n### {n + 1}: what became of it, in seconds after it was asked")
        steps = [(find["at"], f"note {at}: the model is asked to tell what was found" + ("" if find["heard"] else ", **and this one is never heard**")) for at, find in enumerate(one["finds"], 1)]
        was = None
        for at, topic, body in rows:
            if not one["at"] <= at < end:
                continue
            if topic == "voice/state":
                now = body.get("state", "?") + (", it holds something" if body.get("holds") else "")
                if now != was:
                    steps.append((at, f"the voice: {now}"))
                was = now
            elif topic in seconds.TURN and topic != "robot/outcome":
                name = next(iter(seconds.FOUND.findall(json.dumps(body))), None) or (str(body.get("id", "")) if one["line"] and one["line"] in str(body.get("id", "")) else None)
                if name:
                    facts = " · ".join(f"{key} {body[key]}" for key in ("status", "kind", "why", "by", "heard", "began", "took_ms") if body.get(key) is not None)
                    steps.append((at, f"{topic} {name}: {facts}"))
        for at, what in sorted(steps, key=lambda step: step[0]):
            print(f"{(at - one['at']) / 1000:6.1f} {what}")


def show(lines, times):
    """`times`: when each look-up's find was heard, by when its talk was asked."""
    looked = [one for one in lines if one["looks"]]
    beside, empty, broken, unasked, silent, muddled, heard = [], [], [], [], [], [], []
    for n, one in enumerate(lines, 1):
        when = times.get(one["at"])
        print(f"\n## {n} · {one['they']}\n   meanwhile, {one['by'][0] + chr(39) + 's' if one['by'] else 'no look'}: {' '.join(one['said'])!r}" + (f" · the find is heard after {when / 1000:.1f} s" if when else ""))
        for at, find in enumerate(one["finds"]):
            print(f"   told: {find['said']!r}" + (f" · looks {find['looks']} more" if find["looks"] else "") + ("" if find["heard"] else (" · never heard, a later one took its place" if any(later["heard"] for later in one["finds"][at + 1:]) else " · **NEVER HEARD**")))
            follows = any(later["heard"] for later in one["finds"][at + 1:])
            if find["said"] and not find["heard"] and not follows:      # one that a later look took the place of is lost to nobody
                silent.append((n, find["said"][-110:]))
            if find["heard"] and AGAIN.search(find["said"][-120:]) and not follows:
                broken.append((n, find["said"][-110:]))
            if at + 1 < len(one["finds"]) and not find["looks"] and find["said"] and not AGAIN.search(find["said"][-120:]) and one["looks"] < 2:
                unasked.append((n, find["said"][-110:]))
        if one["finds"] and one["finds"][0]["looks"] and one["finds"][0]["heard"]:
            muddled.append((n, one["finds"][0]["said"][-110:]))
        if one["looks"] and one["by"] and one["by"][0] == "the talk":
            beside.append(n)
        if not one["looks"] and LOOKS.search(" ".join(one["said"])[-120:]):
            empty.append((n, " ".join(one["said"])[-110:]))
        if when:
            heard.append(when)
    within = sum(ms <= 8000 for ms in heard)
    print(f"\n\n{len(lines)} questions, {len(looked)} looked up\n\n| on trial | | bar |\n|---|---:|---|")
    print(f"| words of its own beside the call | {len(beside)} of {len(looked)} | at most 5 stays, over 24 goes out |")
    print(f"| says that it looks, and there is no look | {len(empty)} | more than 1 goes out |")
    print(f"| promises another look, and nothing follows | {len(broken)} | at most 1 |")
    print(f"| another look nobody announced | {len(unasked)} | at most 1 |")
    print(f"| what it wrote of the first find called another look, and was said all the same | {len(muddled)} | at most 1 |")
    print(f"| written, and never heard | {len(silent)} | to know |")
    print(f"| the find is heard within 8 s | {within} of {len(lines)} | 43 of 48 |")
    if heard:
        print(f"\nheard, the middle {seconds.middle(heard):.1f} s, nine in ten {seconds.middle(heard, 0.9):.1f}; {len(heard)} heard at all")
    for name, some in (("says that it looks, with no look", empty), ("promises, and nothing follows", broken), ("not announced", unasked), ("written, never heard", silent), ("said before the answer", muddled)):
        for n, words in some:
            print(f"- {name}: {n}: … {words!r}")
    return {"beside": len(beside), "empty": len(empty), "broken": len(broken), "unasked": len(unasked), "silent": len(silent), "muddled": len(muddled), "within": within}


def test():
    t = 1_798_484_400_000
    out = []

    def turn(name, at, content, cause, *answers):
        out.append({"what": "asked", "id": name, "at_ms": t + at, "facts": {"round": 1, "cause": cause, "cause_id": name}, "words": {"messages": [{"role": "user", "content": content}]}})
        for ms, text, calls in answers:
            out.append({"what": "answered", "id": name, "at_ms": t + at + ms, "facts": {"first_ms": 1, "took_ms": ms}, "words": {"text": text, "calls": calls}})
    look = lambda say: [{"name": "web_search", "args": {"query": "q", "say": say}}]
    note = seconds.NOTE + ' "q".'
    turn("l-1", 0, "Is it raining?", "line", (300, "[feel curious] Ooh, rain. Let me look.", look("Looking")))
    turn("f-1", 1200, note, "moment", (500, "It is. Let me try again.", []))
    out.append({**out[0], "id": "l-1b", "at_ms": t - 0.5, "facts": {"round": 1, "cause": "line", "cause_id": "l-1"}})
    turn("l-2", 40_000, "Who won?", "line", (300, "", look("Checking who won")))
    turn("f-2", 41_200, note, "moment", (500, "Not there. Let me look again.", []))
    turn("f-3", 43_200, note, "moment", (500, "Porto did.", []))
    turn("l-3", 80_000, "How old is she?", "line", (300, "Hm, let me check.", []))
    turn("l-4", 120_000, "Is it open?", "line", (300, "", look("Checking")))
    turn("f-4", 121_200, note, "moment", (500, "Yes, till nine.", []))
    turn("f-5", 123_200, note, "moment", (500, "Till nine.", []))
    # A look that was made, whose answer nobody heard: the promise isn't kept.
    turn("l-5", 160_000, "Is there a flight?", "line", (300, "", look("Checking")))
    turn("f-6", 161_200, note, "moment", (500, "None. Let me try once more.", look("Again")))
    turn("f-7", 163_200, note, "moment", (500, "Still none.", []))
    turn("l-6", 190_000, "(They said something you didn't catch. Choose as a person would.)", "line", (300, "[quiet]", []))
    # Each turn as the bus tells it. The first of l-7 gave way to the second, under the same id (the Celtics, 29 Dec): the second was heard.
    turn("l-7", 220_000, "When do they play?", "line", (300, "", look("Checking")))
    turn("f-8", 221_200, note, "moment", (500, "The page is old. Let me look again.", look("Again")))
    turn("f-9", 223_000, note, "moment", (500, "On Wednesday.", []))
    played = [("f-1", 1200, "It is. Let me try again."), ("f-2", 41_200, "Not there. Let me look again."), ("f-3", 43_200, "Porto did."), ("f-4", 121_200, "Yes, till nine."), ("f-5", 123_200, "Till nine."),
              ("f-6", 161_200, "None. Let me try once more."), ("f-8", 221_200, "On Wednesday.")]
    bus = [(t + at + 400, "act/request", {"id": f"found-{name}"}) for name, at in [*((name, at) for name, at, _ in played), ("f-7", 163_200)]]
    for name, at, words in played:
        starts = t + (224_000 if name == "f-8" else at + 900)
        bus += [(starts, "act/progress", {"id": f"found-{name}", "status": "started"}), (starts + 800, "act/progress", {"id": f"found-{name}", "status": "done", "heard": letters(words)})]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(row) + "\n" for row in out), encoding="utf-8")
        found = questions(folder, t - 1, t + 300_000)
    assert sounded(found, sorted(bus, key=lambda row: row[0])) == 0
    got = show(found, {t: 7000, t + 40_000: 8500})
    assert [find["heard"] for find in found[-1]["finds"]] == [False, True], found[-1]
    why_silent(found, sorted(bus, key=lambda row: row[0]))
    assert got == {"beside": 1, "empty": 1, "broken": 2, "unasked": 1, "silent": 1, "muddled": 1, "within": 1} and len(found) == 6, (got, len(found))
    print("\nthe script's own test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("bus", nargs="+")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    asked = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=seconds.ZONE).timestamp() * 1000 for one in (asked.since, asked.until))
    rows = sorted((row for name in asked.bus for row in seconds.bus(name) if since <= row[0] < until), key=lambda row: row[0])
    # `seconds.read` gives steps from the question's end; the talk's own asking is one of them, so its time names the look-up.
    times = {look["asked at"]: look[seconds.HEARD] for look in seconds.read(asked.record, rows, since, until) if seconds.HEARD in look}
    lines = questions(asked.record, since, until)
    odd = sounded(lines, rows)
    show(lines, times)
    print(f"\nturns said whole whose length fits no answer written: {odd}" + (" · **so what was heard is partly guessed: look first**" if odd else ""))
    why_silent(lines, rows)


if __name__ == "__main__":
    main()
