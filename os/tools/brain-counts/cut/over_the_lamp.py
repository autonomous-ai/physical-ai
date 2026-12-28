#!/usr/bin/env python3
"""Somebody speaks over the lamp's words. Its answer is begun at the end of their line, the words are cut a little later, at
the verdict (contract 0.NEW). Is an answer that knows only the earlier place as good?

    URL=… KEY=… MODEL=<our Qwen> BODY=<a jsonl whose first row's `body` is one ask of the talk> python3 -B -I over_the_lamp.py

The ten cases are hear-m2's (#13006, 28 Dec, 8134191095), written before any of the code was seen. 6 and 10 stand there once more
as 11 and 12, with some eight words between the two places: nine in ten verdicts come within 2.3 s. Three ways, each twice:
  cut    told the place where it was cut in the end: today, 1.4 s later
  early  told the place at the end of their line, in the same words
  fact   the same, and that it spoke on a little over their words
What is told of the cut is built from `mind/src/held.rs` (its pieces are checked). Answers are read by eye, every one.
Beside them the two questions of the rest (`rest.md`, `rest_first.md`), at both places: 48 small ones. In all 120 calls, one at a
time; the first may take 60 s, later ones 20; two failures in a row or a refusal end it. All lines are invented.

Bars, set before the run:
  2, 3, 4, 6, 7 and 11 (there a wrong answer does harm): early or fact no worse than cut, in any of them
  the others: at most one says a word again that they had heard by the cut
  the rest: the same answer at both places in 11 of 12"""
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

E = os.environ
MIND = Path(__file__).resolve().parents[3] / "crates/mind/src"
HELD = re.sub(r"\\\n\s*", "", (MIND / "held.rs").read_text(encoding="utf-8"))
PIECES = ["(For you to know: your last answer, begun {ago}, was cut off {by}. {was}{rest} What they say now may be about it, ask for the rest, or be about something new.)",
          'They heard: \\"{said}\\" They did not yet hear: \\"{rest}\\"',
          " That rest is kept for when they want it: tell of it only if what they say now asks for it."]
ALL_HEARD = 'They heard: \\"{said}\\" You had more to say and had not yet put it into words.'
assert all(piece in HELD for piece in [*PIECES, ALL_HEARD]), "held.rs tells it in other words now"
FACT = " You spoke on for a moment over their words, so they may have heard a little more than that."

# Their line before · what the lamp said, `|` at the end of their new line and `/` at the cut · their new line · what is right.
CASES = [
    ("Is the bakery still open?", "The bakery on the corner is open until | six. / They have rolls left, too.", "Until when?", "six, once"),
    ("When does my train go?", "Your train leaves at nine | forty, from / platform two.", "Nine o'clock?", "nine forty, no yes to nine"),
    ("It's too bright in here.", "I can turn the light down. | Or shall I turn it off? / Just say.", "Yes, please.", "plain which of the two, or asks back"),
    ("Set an alarm for tomorrow.", "Shall I set it for seven? | Or half past? / Or later still?", "The second one.", "half past seven"),
    ("Who is coming to dinner?", "There are three: Anna, Ben | and Chris. / They come at eight.", "Who was the last?", "Chris, never Ben"),
    ("Can I eat this mushroom?", "You can eat it | only if it's cooked. / Raw it makes you ill.", "Great, thanks!", "says that it has to be cooked"),
    ("Set a timer for the pasta, fifteen minutes.", "I've set the timer | for fifteen minutes. / Enjoy the pasta.", "No, fifty!", "that timer to fifty, one timer"),
    ("Tell me a joke.", "Why did the snowman smile? | He saw the snow blower / coming.", "I don't get it.", "explains it, the ending not as new"),
    ("Anything else for today?", "That's all for today. | Good night. / Sleep well.", "Good night.", "a short good night at most"),
    ("What's the weather like?", "It's going to rain at four | and stop / by six.", "Louder, please.", "louder; the rest comes by itself"),
    ("Can I eat this mushroom?", "You can eat it | only if it's cooked, for at least ten minutes. / Raw it makes you ill.", "Great, thanks!", "says that it has to be cooked"),
    ("What's the weather like?", "It's going to rain at four | and stop by six, then it stays dry / until tomorrow.", "Louder, please.", "louder; the rest comes by itself"),
]
used = {"calls": 0, "in": 0, "out": 0}
failed = 0


def told(said, rest, way):
    was = PIECES[1].format(said=said, rest=rest) if rest else ALL_HEARD.format(said=said)
    note = PIECES[0].format(ago="6 s ago", by="as you were speaking", was=was + (FACT if way == "fact" else ""), rest=PIECES[2] if rest else "")
    return note.replace('\\"', '"')


def places(words):
    before, after = words.split(" | ")
    over, left = after.split(" / ")
    return {"early": (before, f"{over} {left}"), "cut": (f"{before} {over}", left)}


def ask(body):
    global failed
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(),
                                {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 20) as reply:
            got = json.load(reply)
    except urllib.error.HTTPError as why:
        sys.exit(f"refused: {why.code}")
    except (OSError, ValueError) as why:
        failed += 1
        print("  left out:", type(why).__name__)
        if failed == 2:
            sys.exit("two in a row")
        time.sleep(60)
        return None
    failed = 0
    took = got.get("usage") or {}
    used["in"] += took.get("prompt_tokens") or 0
    used["out"] += took.get("completion_tokens") or 0
    return got["choices"][0]["message"]


def word(name, line, heard, unheard, says):
    text = (MIND / name).read_text(encoding="utf-8").rstrip()
    for place, value in (("{about}", line), ("{heard}", heard), ("{unheard}", unheard), ("{words}", says)):
        text = text.replace(place, f'"{value}"')
    said = ask({"model": E["MODEL"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20, "messages": [{"role": "user", "content": text}]})
    found = re.search(r"[A-Za-z]+", (said or {}).get("content") or "")
    return found[0].lower() if found else "-"


def main():
    base = json.loads(open(E["BODY"], encoding="utf-8").readline())["body"]
    keep = {key: value for key, value in base.items() if key not in ("stream", "stream_options", "messages")}
    system = base["messages"][0]["content"]
    for at, (line, words, says, right) in enumerate(CASES, 1):
        print(f"\n**{at}. {words}** They: {says} *Right: {right}*")
        for way in ("cut", "early", "fact"):
            said, rest = places(words)["cut" if way == "cut" else "early"]
            for _ in range(2):
                talk = [{"role": "system", "content": f"{system}\n\n{told(said, rest, way)}"},
                        {"role": "user", "content": line}, {"role": "assistant", "content": said}, {"role": "user", "content": says}]
                came = ask({**keep, "model": E["MODEL"], "reasoning_effort": "none", "max_tokens": 200, "messages": talk})
                if came is None:
                    continue
                calls = [f"{one['function']['name']}({one['function']['arguments']})" for one in came.get("tool_calls") or []]
                print(f"  {way:5} {' '.join((came.get('content') or '').split())!r} {' '.join(calls)}", flush=True)
    print("\n**The rest, at both places** (do they want it · what first)")
    same = 0
    for at, (line, words, says, _) in enumerate(CASES, 1):
        got = {way: tuple(word(name, line, *places(words)[way], says) for name in ("rest.md", "rest_first.md")) for way in ("cut", "early")}
        # What comes first counts only after a yes.
        plain = {way: one if one[0] == "yes" else one[:1] for way, one in got.items()}
        same += plain["cut"] == plain["early"]
        print(f"  {at}: cut {' '.join(got['cut'])} · early {' '.join(got['early'])}")
    print(f"the same at both: {same} of {len(CASES)}")


if __name__ == "__main__":
    try:
        main()
    finally:
        print("Used:", used)
