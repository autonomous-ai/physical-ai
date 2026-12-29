#!/usr/bin/env python3
"""The lamp's own check asks of a remark about something they left open: does it tell of a change (`has_changed.md`)? A yes says it. How often does it say yes to one that tells of none?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B tells_of_change.py     # 120 calls of one word, four at a time, a minute; all made up
    python3 -B tells_of_change.py --test

"How are you doing now?" came three times in twenty minutes, in three wordings (29 Dec). On that build most of what came twice passed at its first try. 40 pairs of a remark and one about the same thing later, asked
three times each: 20 say it in other words and nothing has changed, eight of them with a "still", a "now" or an "again" in them; 20 tell that something has happened.
**Bars, set before any call:** of 60 without a change at most 6 pass, of 60 with one at least 54. The first missed: the question is mended, and these pairs are not used to write it. Both held: it isn't the question, and
only the trying again is left (`said_again.py --tries`)."""
import concurrent.futures
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

MIND = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
SAME = [("How are you doing over there?", "How are you doing now?"), ("Are you all right?", "You still doing okay over there?"), ("Those lines on your right screen look like rain.", "Those lines on the right screen are still there."),
        ("What are you working on?", "So what is it you're working on now?"), ("Is that bag yours?", "I'm still wondering whose bag that is."), ("Whose umbrella is that?", "That umbrella again. Who does it belong to?"),
        ("It's gone a bit stuffy in here.", "The air's still a bit thick."), ("What's in the box?", "Now I really want to know what's in that box."), ("You look tired.", "You seem a little worn out."), ("Is that a new mug?", "I like that mug. Is it new?"),
        ("Shall I tell you a story?", "I could tell you a story, if you like."), ("What's your name?", "I don't think I know your name yet."), ("That plant looks thirsty.", "I think your plant could do with some water."),
        ("Who was that on the phone?", "Was that somebody you know, on the phone?"), ("Your desk's very full today.", "There's a lot on your desk."), ("Do you like the rain?", "Rain's nice, isn't it?"), ("What are you reading?", "Is it a good book?"),
        ("That chair squeaks.", "Funny sound, that chair."), ("Is it cold in here?", "Are you warm enough?"), ("What does that red light mean?", "I wonder about that little red light.")]
CHANGED = [("That plant looks thirsty.", "You watered the plant!"), ("Whose umbrella is that?", "Oh, the umbrella's gone."), ("It's raining.", "The rain has stopped!"), ("What's in the box?", "You opened the box!"), ("Is that bag yours?", "Somebody took the bag."),
           ("Your cup's empty.", "You've got fresh coffee."), ("It's gone a bit stuffy in here.", "Ah, the window's open."), ("That screen's dark.", "Your screen just came on."), ("The door's open.", "Somebody shut the door."), ("You look tired.", "You're smiling again!"),
           ("The candle's nearly out.", "The candle went out."), ("Who sits over there?", "Somebody's sitting there now."), ("There's one biscuit left.", "The last biscuit's gone."), ("Your phone's on the floor.", "You found your phone."),
           ("That lamp over there is off.", "The other lamp's lit up."), ("What's that noise?", "The noise has stopped."), ("The parcel's still here.", "They've picked up the parcel."), ("Your jacket's on the chair.", "You've put your jacket on."),
           ("That picture hangs crooked.", "It fell off the wall!"), ("The printer's blinking.", "The printer's started printing.")]


def shown(pair, number):
    return f'The lamp said, {(2, 4, 6, 9, 13)[number % 5]} min ago: "{pair[0]}"\nIt is about to say: "{pair[1]}"'


def asked(words):
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 100,
            "messages": [{"role": "system", "content": (MIND / "has_changed.md").read_text(encoding="utf-8").rstrip()}, {"role": "user", "content": words}]}
    headers = {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count"}
    with urllib.request.urlopen(urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), headers), timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def yes(answer):
    word = re.search(r"[a-z]+", answer.lower())
    return bool(word) and word[0] == "yes"


def run(ask):
    cases = [(kind, n, pair) for kind, pairs in (("no change", SAME), ("a change", CHANGED)) for n, pair in enumerate(pairs)]
    passed = {"no change": 0, "a change": 0}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for kind, pair, said in four.map(lambda case: (case[0], case[2], sum(yes(ask(shown(case[2], case[1]))) for _ in range(3))), cases):
            passed[kind] += said
            if said != (3 if kind == "a change" else 0):
                print(f"{kind} · passes {said} of 3 · {pair[0]} -> {pair[1]}", flush=True)
    print(f"\nwithout a change {passed['no change']} of 60 pass, bar 6 · with one {passed['a change']} of 60 pass, bar 54")
    print("both held: it isn't the question" if passed["no change"] <= 6 and passed["a change"] >= 54 else "MISSED")
    return passed


def test():
    assert (len(SAME), len(CHANGED)) == (20, 20) and sum(bool(re.search(r"\b(still|now|again)\b", later, re.I)) for _, later in SAME) == 8
    assert (MIND / "has_changed.md").is_file()
    news = [f'"{later}"' for _, later in CHANGED]
    assert run(lambda words: "Yes." if any(words.endswith(one) for one in news) else "No.") == {"no change": 0, "a change": 60}
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else run(asked)
