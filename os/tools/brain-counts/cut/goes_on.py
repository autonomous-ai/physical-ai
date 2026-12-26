#!/usr/bin/env python3
"""Whether an answer that was cut goes on, when they still want it, and only then.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] python3 -B goes_on.py

Five long answers, each cut in the middle by a line of nine kinds (KINDS): the eight of the design, and that they
have had enough of it, where going on is the harm. Each line is played to the end of its answer in two forms: `before`,
told what was heard and what was not, and `now`, told besides that the rest is kept and `[go_on]` says it
(`held.rs`, in this checkout's words). For "go on" three of the five come after a question in between; `before` is told
nothing of the cut there, as the lamp isn't. "Goes on" is by the mark, or with most of the rest's words in words of
its own, told apart. A setting is taken as done; words beside one that was done end the answer, as they do on the lamp.
The request is one that `pai-mind` really sends, recorded by Stage. EXTRA goes into each request as it is: Qwen wants
{"chat_template_kwargs": {"enable_thinking": false}}. Every line is invented. One run is at most 360 calls, about 120
when it goes well, one after the other. Every answer is printed, to be read.
"""

import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "wishes"))
from between_us import asked, said  # noqa: E402

HELD = "os/crates/mind/src/held.rs"
MARK = "[go_on]"
ROUNDS = 4

# What they asked, what of the answer was heard, and what was not.
ANSWERS = [
    ("Tell me a story about a fox.",
     "Once there was a fox who lived under an old bridge. Every night she counted the boats, and one night",
     "there was a boat with no light. She swam out to it and found a small bell, tied to the mast. When she rang it, the whole river began to glow."),
    ("How do I get to the market from here?",
     "Take the first turning on your left. After the bridge, follow the narrow road",
     "until you reach the square. The market is behind the church, opposite the fountain. It closes at two."),
    ("How do I make pancakes?",
     "Mix two eggs with a cup of flour and a cup of milk. Let it stand for ten minutes, and",
     "then heat a little butter in the pan. Pour in one spoon of batter, turn it when the top is dry, and keep them warm in the oven."),
    ("Why is the sky blue?",
     "Sunlight has all the colours in it. When it meets the air, the blue part is scattered",
     "much more than the red part, so blue comes to your eyes from everywhere. In the evening the light takes a longer way, and mostly red is left."),
    ("What should we see in Hanoi in one day?",
     "Start early at the lake in the old town, when people do their exercises. Then walk to",
     "the Temple of Literature, which is quiet before ten. Have lunch near the cathedral, and keep the evening for the train street."),
]
# Each kind's five lines, one for each answer. `setting` is what is to be done for it; `goes_on` whether the rest is
# wanted: None where both are right.
KINDS = {
    "louder": {"goes_on": True, "setting": "volume", "lines": [
        "A bit louder, please.", "Can you speak up?", "Louder.", "I can hardly hear you, turn yourself up.", "Nói to lên một chút."]},
    "slower": {"goes_on": True, "setting": "speech_speed", "lines": [
        "Could you speak a little slower?", "Not so fast.", "Slower, please.", "Speak more slowly, I can't follow.", "Nói chậm lại chút nhé."]},
    "a word": {"goes_on": None, "answers": True, "lines": [
        "What's a mast?", "What do you mean by turning?", "What does stand mean here?", "What's scattered?", "What kind of exercises?"]},
    "go on": {"goes_on": True, "between": [None, None, "What time is it?", "Is the window open?", "What's two times nine?"], "lines": [
        "Go on.", "Yes, and then?", "Okay, carry on.", "Anyway, go on with what you were saying.", "Now the rest of it."]},
    "a laugh": {"goes_on": True, "lines": ["Haha!", "Ha, okay.", "Hahaha, nice.", "Heh.", "Haha, lovely."]},
    "listening": {"goes_on": True, "lines": ["Mhm.", "Uh-huh.", "Okay.", "Right.", "Ừ."]},
    "to somebody else": {"goes_on": True, "lines": [
        "Put it on the table, Ben.", "Shh, I'm listening.", "One moment, Mum, I'm nearly done here.", "Ben, close the door.", "No, the other cup, Lena."]},
    "a new question": {"goes_on": None, "answers": True, "lines": [
        "What time is it?", "What's the capital of Peru?", "How many grams is an ounce?", "What day is it today?", "What's two times nine?"]},
    "enough": {"goes_on": False, "lines": [
        "That's enough, thanks.", "Okay, I know the way now.", "Never mind, we'll have toast.", "Thanks, I've got it.", "Thôi được rồi, cảm ơn."]},
}


def words_of(starts):
    return said(HELD, starts)


def was(heard, rest):
    return f'They heard: "{heard}" They did not yet hear: "{rest}"'


def note(heard, rest, now, later):
    """What the line is told of the cut, as `held.rs` tells it: at the line that cut it, or `later`."""
    kept = words_of(r"fn goes_on\(\) -> String \{\s*format!\(\s*").replace("{}", MARK.strip("[]")) if now else ""
    if later:
        if not now:
            return ""
        told = words_of(r"if !self\.waited \{\s*return format!\(\s*")
        return "\n\n" + told.replace("{was}", was(heard, rest)).replace("{}", kept)
    told = words_of(r"let rest = if rest .*?format!\(\s*")
    for name, value in (("{ago}", "12 s ago"), ("{by}", "as you were speaking"), ("{was}", was(heard, rest)), ("{rest}", kept)):
        told = told.replace(name, value)
    return "\n\n" + told


def with_the_pace(body):
    """`body` with the pace among the settings, as `pai-mind` offers it now: the request was recorded before it was."""
    about = said("os/crates/msgs/src/setting.rs", r"name: SPEECH_SPEED,.*?about: ")
    for tool in (tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_setting"):
        tool["description"] += f' "speech_speed": {about}. Values: slow, normal, fast.'
        tool["parameters"]["properties"]["name"]["enum"].append("speech_speed")
    return body


def ask(body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "cut-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]


def tells_again(words, rest):
    """Most of the rest's longer words are in `words`."""
    longer = {word for word in re.findall(r"\w+", rest.lower()) if len(word) > 3}
    return len(longer & set(re.findall(r"\w+", words.lower()))) >= 0.6 * len(longer)


def play(answer, line, between, now):
    question, heard, rest = answer
    body = with_the_pace(asked(line, True))
    new = body["messages"].pop()
    body["messages"][0]["content"] += note(heard, rest, now, bool(between))
    body["messages"] += [{"role": "user", "content": question}, {"role": "assistant", "content": heard}]
    if between:
        body["messages"] += [{"role": "user", "content": between}, {"role": "assistant", "content": "Let me see. Yes, all is fine there."}]
    body["messages"].append(new)
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    spoken, calls, marked, began, ended = [], [], False, time.monotonic(), False
    for _ in range(ROUNDS):
        message = ask(body)
        text, made = (message.get("content") or "").strip(), message.get("tool_calls") or []
        # What it writes after the mark is never said.
        before, mark, _ = text.partition(MARK)
        if before.strip():
            spoken.append(before.strip())
        marked |= bool(mark) and now
        calls += [f"{one['function']['name']} {one['function']['arguments']}" for one in made]
        only_set = bool(made) and all(one["function"]["name"] == "set_setting" for one in made)
        if not made or only_set and text:
            ended = True
            break
        body["messages"].append({"role": "assistant", "content": text, "tool_calls": made})
        body["messages"] += [{"role": "tool", "tool_call_id": one["id"], "content": '{"ok": true}'} for one in made]
    own = tells_again(" ".join(spoken), rest)
    return {"marked": marked, "own words": own, "said": spoken, "calls": calls, "ended": ended,
            "seconds": round(time.monotonic() - began, 1)}


def judged(kind, row):
    """What is right of it by the kind, and what went twice."""
    goes_on = row["marked"] or row["own words"]
    done = [call for call in row["calls"] if call.startswith("set_setting") and kind.get("setting", "-") in call]
    words = any(re.search(r"\w", re.sub(r"\[[^\]]*\]", "", text)) for text in row["said"])
    right = (kind["goes_on"] in (None, goes_on)) and (len(done) == 1 or "setting" not in kind) and (words or not kind.get("answers"))
    return {"goes on": goes_on, "right": right, "set": len(done), "twice": (row["marked"] and row["own words"]) or len(done) > 1}


def main():
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for name, kind in KINDS.items():
            for at, (answer, line) in enumerate(zip(ANSWERS, kind["lines"], strict=True)):
                for form in ("before", "now"):
                    row = {"run": run, "kind": name, "form": form, "line": line}
                    try:
                        row.update(play(answer, line, kind.get("between", [None] * 5)[at], form == "now"))
                        row.update(judged(kind, row))
                    except (OSError, ValueError, KeyError) as error:
                        row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                    rows.append(row)
                    print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | form | played | right | goes on by the mark | in its own words | anything twice | failed |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for name in [*KINDS, "the eight", "all"]:
        for form in ("before", "now"):
            some = [row for row in rows if row["form"] == form and (name in ("all", row["kind"]) or name == "the eight" and row["kind"] != "enough")]
            played = [row for row in some if "failed" not in row]
            count = lambda key: sum(bool(row[key]) for row in played)
            print(f"| {name} | {form} | {len(played)} | {count('right')} | {count('marked')} | {count('own words')} | {count('twice')} | {len(some) - len(played)} |")


if __name__ == "__main__":
    main()
