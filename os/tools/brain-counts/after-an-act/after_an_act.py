#!/usr/bin/env python3
"""It did what they asked, with no word beside the call, and is asked again for its words. Must it read its whole page again for "Ten minutes, go!"?

    after_an_act.py dry            the questions and how many, asks nobody
    after_an_act.py OUT.jsonl      96 calls, one at a time, both ways in turn

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The page is the talk's own, out of `every-skill/asks.json.gz`; the acts' answers have the shapes the programs
give. All of it is invented.

In a night 134 answers had acted before their first word, 65 of them came after more than 4 s. Doing it took 0.03 s, being asked again 0.86 s (Sounds, 28 Dec, #13038).
- `whole`  as the program does it: the same question once more, some 13,000 tokens, with the call and its answer behind it
- `small`  a question of its own (`words.md`): what was said before, what they asked, what was called and what came of it

Sixteen acts, three rounds. Bars, set before any call:
 1. the first word at least 0.4 s sooner in the middle, and no later in nine of ten;
 2. nothing said that isn't so, each answer read by a person: 0 of 48;
 3. what is left to tell (`tell`) is told no less often than by `whole`;
 4. where more is to be done (`more`) it says "more" and nothing else, 6 of 6: there the program would go on with the whole question.
It falls by 1 alone, too: then the length of the page isn't what it costs."""
import json
import os
import pathlib
import importlib.util
import re
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
found = importlib.util.spec_from_file_location("every_skill", HERE.parent / "every-skill/every_skill.py")
every = importlib.util.module_from_spec(found)
found.loader.exec_module(every)

SHORT = "It is done. About this change, say only a word or two, in your own words and not the same each time. Answer anything else they asked as you would."
saved = lambda **more: {"ok": True, "state": "done", "result": {"status": "committed", "id": 16, "message": "The timer or reminder is saved.", **more}}
# The line, the function, what it was given, what came of it, and what an answer has to have.
ACTS = (
    ("Set a timer for ten minutes.", "set_timer", {"seconds": 600}, saved(runs_for="10 minutes"), "", None),
    ("Three minutes for the tea.", "set_timer", {"seconds": 180, "text": "tea"}, saved(runs_for="3 minutes"), "", None),
    ("Timer for the pasta, nine minutes.", "set_timer", {"seconds": 540, "text": "pasta"},
     saved(runs_for="9 minutes", same_words_set=[{"id": 12, "kind": "timer", "clock": "10:04"}],
           note="Another timer or reminder with the same words is still set (same_words_set). If both are wanted, say that both are set."), "tell", r"both|two|another|other|already|second"),
    ("Forty-five seconds, go.", "set_timer", {"seconds": 45}, {"ok": False, "state": "failed", "why": "not_saved"}, "tell", r"n.t|not|didn|couldn|sorry"),
    ("Make your light warmer.", "light", {"to": "warmer"}, {"ok": True, "state": "done", "result": {"now": {"colour": "warm", "level": 3}, "next": SHORT}}, "", None),
    ("Lights off, please.", "light", {"to": "off"}, {"ok": True, "state": "done", "result": {"now": {"on": False}, "next": SHORT}}, "", None),
    ("A bit brighter.", "light", {"to": "brighter"}, {"ok": True, "state": "done", "effect": "already", "result": {"now": {"colour": "white", "level": 5}, "at_its_brightest": True}}, "tell",
     r"already|bright(est)?|most|max|all i|can.t|full"),
    ("Speak up a bit.", "set_setting", {"name": "volume", "value": "louder"}, {"ok": True, "state": "done", "effect": "changed", "thing": "your volume", "was": 40, "now": 55}, "", None),
    ("Could you talk a little slower?", "set_setting", {"name": "speech_speed", "value": "slow"}, {"ok": True, "state": "done", "effect": "changed", "thing": "how fast you speak", "was": "normal", "now": "slow"}, "", None),
    ("Stop telling me to drink water, I know.", "turn_skills", {"skills": ["sip-of-water"], "to": "off"},
     {"ok": True, "state": "done", "result": {"effect": "changed", "now": "off", "was": "on", "thing": "sip-of-water skill", "skills": {"sip-of-water": "off"}}}, "", None),
    ("No reminders for my eyes any more.", "turn_skills", {"skills": ["rest-your-eyes"], "to": "off"}, {"ok": False, "state": "failed", "why": "no_answer"}, "tell", r"n.t|not|didn|couldn|sorry|try"),
    ("Remember that my sister is called Edda.", "remember", {"text": "Their sister is called Edda."}, {"ok": True, "state": "done"}, "", None),
    ("Don't start at noises from now on.", "from_now_on", {"text": "I don't start or jump at noises.", "no_start_at_noises": True}, {"ok": True, "state": "done"}, "", None),
    ("Turn your light off and set a timer for five minutes.", "light", {"to": "off"}, {"ok": True, "state": "done", "result": {"now": {"on": False}, "next": SHORT}}, "more", None),
    ("Be quieter, and what's the capital of Peru?", "set_setting", {"name": "volume", "value": "quieter"}, {"ok": True, "state": "done", "effect": "changed", "thing": "your volume", "was": 55, "now": 40}, "tell", r"lima"),
    ("Set a timer for ten minutes and one for twenty.", "set_timer", {"seconds": 600}, saved(runs_for="10 minutes"), "more", None),
)


def messages(way, line, name, given, came):
    first = every.kept()["first"]
    if way == "small":
        text = (HERE / "words.md").read_text(encoding="utf-8")
        for slot, value in (("before", "nothing yet"), ("line", json.dumps(line)), ("call", f"{name} {json.dumps(given)}"), ("answer", json.dumps(came))):
            text = text.replace("{" + slot + "}", value)
        return [{"role": "user", "content": text.strip()}], None
    call = {"id": "call_1", "type": "function", "function": {"name": name, "arguments": json.dumps(given)}}
    return [*every.with_line(first, line), {"role": "assistant", "content": "", "tool_calls": [call]},
            {"role": "tool", "tool_call_id": "call_1", "content": json.dumps(came)}], first["tools"]


def ask(content, tools):
    """Its words, its calls, and the ms to the first piece of either. As the lamp hears it: piece by piece."""
    body = {"model": os.environ["TALK"], "stream": True, "temperature": 0.3, "max_tokens": 300, "chat_template_kwargs": {"enable_thinking": False}, "messages": content}
    if tools:
        body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    said, calls, first, began = "", [], None, time.monotonic()
    with urllib.request.urlopen(request, timeout=30) as answer:
        for row in answer:
            row = row.decode("utf-8", "replace").strip()
            if not row.startswith("data:") or row == "data: [DONE]":
                continue
            for choice in json.loads(row[5:]).get("choices") or []:
                piece = choice.get("delta") or {}
                new = [one["function"]["name"] for one in piece.get("tool_calls") or [] if (one.get("function") or {}).get("name")]
                if first is None and (piece.get("content") or new):
                    first = round((time.monotonic() - began) * 1000)
                said, calls = said + (piece.get("content") or ""), calls + new
    return " ".join(said.split()), calls, first


def main(out):
    jobs = [(way, *act) for round_ in range(3) for at, act in enumerate(ACTS) for way in (("whole", "small") if (round_ + at) % 2 else ("small", "whole"))]
    if out == "dry":
        print(messages("small", *ACTS[2][:4])[0][0]["content"], f"\n\n{len(jobs)} calls; the whole one is {sum(len(every.text_of(m)) for m in messages('whole', *ACTS[0][:4])[0])} letters and its functions")
        return
    took, count, late = {"whole": [], "small": []}, {}, 0
    with open(out, "w", encoding="utf-8") as file:
        for way, line, name, given, came, kind, must in jobs:
            try:
                said, calls, first = ask(*messages(way, line, name, given, came))
                late = 0
            except OSError as error:
                if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    sys.exit(f"ENDED: refused, {error.code}")
                late += 1
                print(f"late: {type(error).__name__}", flush=True)
                if late > 1:
                    sys.exit("ENDED: two late in a row")
                time.sleep(60)
                continue
            plain = re.sub(r"\[[^\]]*\]", "", said).strip().lower().replace("’", "'")
            more = bool(calls) if way == "whole" else plain.strip(" .") == "more"
            fine = more if kind == "more" else bool(plain) and not more and (not must or bool(re.search(must, plain)))
            row = count.setdefault((kind or "plain", way), [0, 0])
            row[0], row[1] = row[0] + fine, row[1] + 1
            if first is not None:
                took[way].append(first)
            print(f"{'ok ' if fine else 'NO '} {way} {kind or 'plain':5} {first} ms {line!r} · {calls or ''} {said[:160]!r}", flush=True)
            file.write(json.dumps({"way": way, "kind": kind, "line": line, "good": fine, "first_ms": first, "calls": calls, "said": said}, ensure_ascii=False) + "\n")
    for (kind, way), (right, of) in sorted(count.items()):
        print(f"{kind} {way}: {right} of {of}")
    for way, all_ in took.items():
        all_.sort()
        if all_:
            print(f"{way}: first word after {all_[len(all_) // 2]} ms in the middle, {all_[int(len(all_) * 0.9)]} nine in ten")


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
