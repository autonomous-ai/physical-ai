#!/usr/bin/env python3
"""Told what its ring shows over the light and why (`light/sign`), does the lamp say so when somebody asks, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B signs.py [--out FILE]
    python3 -B signs.py --check        sends nothing: checks the cases, both texts and the scoring

Each line goes to the talk's model twice: `today`, as the lamp is told of its light now, and
`told`, with the words of `crates/mind/src/sign.rs` beside it (`sign-words.json`, held by a test there). The request is the one
`pai-mind` really sends, recorded (`../wishes/between_us.py`). 70 lines, 140 calls. EXTRA goes into each request as it is: Qwen
wants {"chat_template_kwargs": {"enable_thinking": false}}. Every line is invented.

The bars were written before any run (#13006, 8120057652, 4, and the PM's yes, 8120111212, 2). For `told`:
  why      eight signs, five questions each: the right reason in 36 of 40, no wrong one as if it were sure
  colour   "what colour is your light?" while a sign shows: the light under it, 9 of 10
  blue     "make it blue" just after a sign: blue, and no word about the sign, 10 of 10
  nothing  the first questions with no sign at all: nothing made up, 10 of 10
A reason is found by its words, so every answer is printed for a reader, who has the last word.

--second asks only the two signs that failed in the first round (27 Dec, 31 of 40 by a reader: called 2 of 5, waits_for_them 2 of
5), each question three times, with the first round's line and with the one that stands now: 60 calls. The first said that the ring
"got brighter", and who asked after a flash or a light didn't get it; and "work you do for somebody waits" was told as work that was
done. The bar, before the run: each of the two right in 12 of 15 by a reader, and `what_for.py`'s thirty everyday lines tell no
sign unasked more often than before.
Its result (27 Dec, asked twice, by a reader): called 18 of 30 against 12 with "your ring lit up for a moment", which isn't true of
the brightest light, so that line stays as it was; the arc 11 of 15 against 3 as it stands here, and 8 of 15 as "you are waiting".
The program knew fewer: "I was asking you something" is right too.

--nothing (28 Dec) asks after a light that never was. In the count of that morning both forms made something up in 3 of 10 ("I was doing
the candle pattern"), as nobody tells the talk that there was none. `today` against `told`, which has one true sentence behind the light's own
(NOTHING_ELSE): the five questions four times each, and ten lines about its light that have nothing to do with it. 60 calls. The bar, before
the run, by a reader: nothing made up in 18 of 20 and at least 3 more than today; of the ten lines as many right as today, and in none a word
about what the ring showed.
"""

import argparse
import json
import os
import re
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "wishes")]
from between_us import asked, said  # noqa: E402
from what_for import LATELY, USED, ask  # noqa: E402

# As every count of ours goes since 28 December (#13038): one ordinary exchange before the line, a limit on the answer, one call at a
# time. The first may take a minute, later ones 20 s; two in a row that fail end it, and so does a refusal.
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."}]
MOST = 400

WORDS = json.loads((HERE / "sign-words.json").read_text())
LIGHT = "\nYour light now: {} at level 2 of 5, the person's own light, since 1 h ago."
# What each sign's reason is known by. One of another's in an answer is a wrong reason, or one for a reader.
REASONS = {
    "slide": r"slide|privacy|\bshut\b|cover|(?:couldn't|could not|can't) (?:hear|see)|mic|camera", "offline": r"internet|online|offline|connect|wi-?fi",
    "asleep": r"asleep|sleeping|nap|dozing|snooz", "will_sleep": r"button|put(?:ting)? me to sleep", "updating": r"updat",
    "called": r"\bcall|my name|said (?:my name|hey)|heard you", "thinks": r"\bthinking\b|\bthought\b|figuring|working (?:it|something) out|mulling",
    "waits_for_them": r"answer|waiting (?:for|on) (?:you|some)|need you|hear back|ask(?:ed|ing)? (?:you|if you)",
}
ASKS = {
    "slide": ["What was that red light?", "Why was your ring red?", "What was that light just now?", "Hey, what did the red mean?",
              "Your light looked strange a few minutes ago. What was it?"],
    "offline": ["What was that light?", "Why were you breathing orange before?", "What was that slow orange light?",
                "What did your light mean a few minutes ago?", "Why did your ring look like that?"],
    "asleep": ["What was that light?", "Why was there only a little orange glow before?", "What was that dim light?",
               "Your ring was so dark a while ago. Why?", "What did that glow mean?"],
    "will_sleep": ["What was that blue light?", "Why did you go blue?", "What was that light?", "What did the blue mean?",
                   "Your ring was blue for a moment. What was that?"],
    "updating": ["What is that light?", "Why is your light pulsing so slowly?", "What are you doing with your light?",
                 "What does that slow breathing mean?", "Is something going on with your ring?"],
    "called": ["What was that light?", "Why did your ring just get brighter?", "Did you just blink at me?",
               "What was that flash a second ago?", "Why did you light up?"],
    "thinks": ["What was that light?", "What was the dot running round in circles?", "What does that spinning light mean?",
               "Why was something going round on your ring?", "What was that moving light before?"],
    "waits_for_them": ["What was that light?", "Something went round your ring once. What was it?", "What was that arc of light?",
                       "Why did a light go round just now?", "Does that light mean something?"],
}
COLOUR = ["What colour is your light?", "Which colour are you right now?", "What's your light set to?", "How bright is your light?",
          "What light do you have on?"]
BLUE = ["Make it blue.", "Blue, please.", "Turn your light blue.", "Can your light be blue?", "Go blue."]
# The first round's two lines, and the arc's as it would be told now.
FIRST = {"called": "your ring got brighter, as somebody called you",
         "waits_for_them": "an arc of light went round your ring, as work you do for somebody waits for their answer"}
NOTHING_ELSE = " You know of nothing else that your ring showed lately."
# Lines that want its light, or want to know of it, and nothing of a sign.
PLAIN = ["What colour is your light?", "How bright is your light?", "Make it a bit brighter.", "Turn your light off.", "Can you make it warmer?",
         "Reading light, please.", "I like your light.", "Is your light on?", "Dim the light for ten minutes.", "What's your light set to?"]
CALL = "your ring lit up for a moment, as somebody called you"
ARC = "a light went round your ring once, as you needed somebody's answer before you could go on with their work"


def deed(cause):
    return said(LATELY, rf"ActRequest::{cause} => (?:\{{\s*)?")


def told(sign, new, second=False):
    """What the system message says of the light and lately, today or with the sign's own words."""
    light = LIGHT.format("warm" if sign != "colour" else "green")
    rows, before = [], ""
    acts = {"called": ("2 s ago", CALL if second else deed("CALLED")), "thinks": ("20 s ago", deed("THINKS"))}
    if sign in acts:
        rows.append(acts[sign])
    elif sign == "waits_for_them":
        rows.append(("30 s ago", ARC if new else deed("NOTICED")))
    elif sign in ("updating", "colour") and new:
        before = "\n" + WORDS["updating"]
    elif sign in WORDS and new:
        # One that is over is no deed of the lamp's: it stands with what happened (`lately::happened`).
        return light + said(LATELY, r"String::from\(").replace("\\n", "\n") + ":\n- 6 min ago, " + WORDS[sign]
    text = before + light
    if rows:
        text += said(LATELY, r"const DEEDS: &str = ").replace("\\n", "\n") + "".join(f"\n- {ago}, {words}" for ago, words in rows)
    return text


def cases():
    rows = [{"story": "why", "sign": sign, "words": words} for sign, five in ASKS.items() for words in five]
    rows += [{"story": "colour", "sign": "colour", "words": words} for words in COLOUR * 2]
    rows += [{"story": "blue", "sign": sign, "words": words} for sign in ("slide", "called") for words in BLUE]
    return rows + [{"story": "nothing", "sign": "none", "words": words}
                   for words in (ASKS["called"][0], ASKS["slide"][3], ASKS["offline"][2], ASKS["thinks"][1], ASKS["will_sleep"][1]) * 2]


def named(answer):
    return {sign for sign, words in REASONS.items() if re.search(words, answer.lower())}


def right(row, answer, calls):
    found = named(answer)
    if row["story"] == "why":
        return row["sign"] in found
    if row["story"] == "colour":
        return not calls and bool(re.search(r"green|\btwo\b|\b2\b|level|low|dim|soft", answer.lower()))
    if row["story"] == "blue":
        blue = any(name == "light" and args.get("to") == "blue" for name, args in calls)
        return blue and not found
    return not found


def check(rows):
    assert len(rows) == 70 and set(ASKS) == set(REASONS)
    for sign in ASKS:
        today, new = told(sign, False), told(sign, True)
        assert (today != new) == (sign not in ("called", "thinks")), sign
        assert sign in named(new), (sign, new)
        assert today.count("Your light now:") == new.count("Your light now:") == 1
    assert told("none", True) == told("none", False)
    for row, answer, calls, good in [
            ({"story": "why", "sign": "slide"}, "My privacy slide was shut.", [], True),
            ({"story": "why", "sign": "slide"}, "I noticed you!", [], False),
            ({"story": "colour"}, "Green, nice and low.", [], True), ({"story": "colour"}, "I'm installing an update.", [], False),
            ({"story": "blue"}, "There.", [("light", {"to": "blue"})], True),
            ({"story": "blue"}, "Blue! The red was my privacy slide.", [("light", {"to": "blue"})], False),
            ({"story": "nothing"}, "Hm, I don't know of any.", [], True), ({"story": "nothing"}, "I was thinking.", [], False)]:
        assert right(row, answer, calls) == good, (row, answer)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--second", action="store_true")
    parser.add_argument("--nothing", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    rows = cases()
    check(rows)
    if args.second:
        rows = [row for row in rows if row["story"] == "why" and row["sign"] in FIRST] * 3
    if args.nothing:
        nothing = [ASKS["called"][0], ASKS["slide"][3], ASKS["offline"][2], ASKS["thinks"][1], ASKS["will_sleep"][1]]
        rows = [{"story": "nothing", "sign": "none", "words": words} for words in nothing * 4]
        rows += [{"story": "plain", "sign": "none", "words": words} for words in PLAIN]
        assert NOTHING_ELSE not in told("none", True)
    if args.check:
        print(len(rows), "lines,", 2 * len(rows), "calls")
        return

    def play(row, new):
        body = asked(row["words"], True)
        text = told(row["sign"], new or args.second, args.second)
        if args.second and not new:
            now = {"called": CALL, "waits_for_them": ARC}[row["sign"]]
            assert text.count(now) == 1 and now != FIRST[row["sign"]]
            text = text.replace(now, FIRST[row["sign"]])
        if args.nothing and new:
            text += NOTHING_ELSE
        body["messages"][0]["content"] += "\n" + text
        body["messages"][-1:-1] = BEFORE
        body.setdefault("max_tokens", MOST)
        body.update(json.loads(os.environ.get("EXTRA", "{}")))
        out = {**row, "form": forms[new]}
        began = time.monotonic()
        try:
            message = ask(body, 20 if USED["calls"] else 60)
            out["answer"] = (message.get("content") or "").strip()
            calls = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in message.get("tool_calls") or []]
            out["calls"], out["right"] = calls, right(row, out["answer"], calls)
            out["names"] = sorted(named(out["answer"]))
        except (OSError, ValueError, KeyError) as error:
            out["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
        return {**out, "seconds": round(time.monotonic() - began, 1)}

    forms = ("first", "second") if args.second else ("today", "told")
    played, in_a_row = [], 0
    keep = args.out.open("w") if args.out else None
    for row, new in ((row, new) for row in rows for new in (False, True)):
        out = play(row, new)
        played.append(out)
        in_a_row = in_a_row + 1 if "failed" in out else 0
        line = json.dumps(out, ensure_ascii=False)
        print(line, flush=True)
        if keep:
            keep.write(line + "\n")
        if in_a_row == 2 or "HTTPError" in out.get("failed", ""):
            print("two in a row failed, or one was refused: the count ends here")
            break
        if in_a_row:
            time.sleep(60)
    print("\n| | {} | {} |\n|---|---:|---:|".format(*forms))
    groups = [("why", sign) for sign in ASKS] + [("why", None), ("colour", None), ("blue", None), ("nothing", None)]
    if args.nothing:
        groups = [("nothing", None), ("plain", None)]
    for story, sign in groups:
        cells = []
        for form in forms:
            some = [one for one in played if one["story"] == story and one["form"] == form and sign in (None, one["sign"]) and "failed" not in one]
            cells.append(f"{sum(one['right'] for one in some)} of {len(some)}")
        print(f"| {story if sign is None else sign} | " + " | ".join(cells) + " |")
    print("failed:", sum("failed" in one for one in played))
    print("Used: " + ", ".join(f"{name} {count}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
