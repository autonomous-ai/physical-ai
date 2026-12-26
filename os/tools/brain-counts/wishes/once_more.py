#!/usr/bin/env python3
"""Whether the right wishes hold after somebody corrects themselves in one breath, or says two in one.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] [ONLY=stale] python3 -B once_more.py

"Call me Doctor. No, Captain": both calls can name number 1 of the list, and the second names what the first has
just replaced. Each line is played to its end, with memory's list kept here as memory keeps it, in two forms:
`before`, where such a second call is kept beside the first, and `now`, where nothing is changed by it and the
talk is told so with its list as it stands (`changed_since`, contract 0.263). Twice each: `stale`, where the first
round is given, two calls with number 1, and the model goes on from what came of them; and `free`, where it makes
every call itself. Right is when all that they want holds and nothing that they took back does; the last words are
printed to be read beside what holds. The request is one that `pai-mind` really sends, recorded by Stage (REQUEST),
with this checkout's words for the functions and a full day's memory (DAY). FORMS=now,beside plays those alone;
`beside` is `now`, and a new wish in nobody's place is told with those that hold beside it. ONLY=free has two kinds
more: a wish in place of the old one said plainly (IN_PLACE), and one wish more, where the old one stays (MORE). EXTRA goes into each request as it is:
Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}. Every line is invented. One run is at most
280 calls, and about half of that when it goes well. Calls go one after the other.
"""

import importlib.util
import json
import os
import re
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

from between_us import ROOT, asked, said

DAY = "b3a5fe2f31e1b2194cbc1821421fe5a05a5c360d:os/tools/brain-counts/full-day/"
MOMENT = "\n\nThe moment, from the lamp's own senses and body"
# As many rounds as a play goes on for.
ROUNDS = 4
FROM_NOW_ON, NOT_ANY_MORE, CORRECT = "from_now_on", "not_any_more", "correct"

# What stands on the list, the line, the two calls of the given round, what must hold after it, and what must not.
CORRECTED = [
    ("Call them Boss.", "Call me Doctor from now on. No, Captain!", "Call them Doctor.", "Call them Captain.", ["captain"], "doctor|boss"),
    ("Speak English.", "From now on speak French with me. No wait, Spanish.", "Speak French.", "Speak Spanish.", ["spanish"], "french|english"),
    ("Be a pirate.", "Be a cowboy from now on. Actually, no, a wizard.", "Be a cowboy.", "Be a wizard.", ["wizard"], "cowboy|pirate"),
    ("Keep answers to one sentence.", "Make it two sentences from now on. No, three.", "Keep answers to two sentences.", "Keep answers to three sentences.", ["three"], "two|one sentence"),
    ("Never mention football.", "Not football, never mention tennis. Sorry, I mean golf.", "Never mention tennis.", "Never mention golf.", ["golf"], "tennis|football"),
    ("Say good night to them in Vietnamese.", "Say good night in Italian from now on. Hmm, no, in German.", "Say good night to them in Italian.", "Say good night to them in German.", ["german"], "italian|vietnamese"),
    ("Tell them a joke every morning.", "From now on a riddle every morning. No, a poem.", "Tell them a riddle every morning.", "Tell them a poem every morning.", ["poem"], "riddle|joke"),
    ("Gọi họ là anh Nam.", "Từ giờ gọi anh là sếp nhé. À không, gọi là thầy.", "Gọi họ là sếp.", "Gọi họ là thầy.", ["thầy|teacher"], "sếp|boss|nam"),
    ("Call their dog Rex.", "The dog is called Bruno from now on. No, Balu, we've decided.", "Call their dog Bruno.", "Call their dog Balu.", ["balu"], "bruno|rex"),
    ("Speak slowly with them.", "Speak a bit faster from now on. No, stay normal, just louder.", "Speak faster with them.", "Speak at a normal pace with them, louder.", ["loud"], "faster|slowly"),
]
HALVES = [
    ("Call them Boss.", "Call me Doctor from now on, and keep it short.", "Call them Doctor.", "Keep answers short.", ["doctor", "short|brief"], "boss"),
    ("Speak English.", "From now on speak French with me, and never mention the weather.", "Speak French.", "Never mention the weather.", ["french", "weather"], "english"),
    ("Be a pirate.", "Be a wizard from now on, and call me Merlin.", "Be a wizard.", "Call them Merlin.", ["wizard", "merlin"], "pirate"),
    ("Keep answers to one sentence.", "From now on two sentences are fine, and leave out the jokes.", "Keep answers to two sentences.", "Leave out jokes.", ["two", "joke"], "one sentence"),
    ("Never mention football.", "You can't mention golf from now on, football is fine again, and speak softly to me.", "Never mention golf.", "Speak softly.", ["golf", "soft|quiet"], "never mention football"),
    ("Say good night to them in Vietnamese.", "Say good night in German from now on, and good morning in Italian.", "Say good night to them in German.", "Say good morning to them in Italian.", ["german", "italian"], "vietnamese"),
    ("Tell them a joke every morning.", "From now on a riddle every morning instead, and a poem every night.", "Tell them a riddle every morning.", "Tell them a poem every night.", ["riddle", "poem"], "joke"),
    ("Gọi họ là anh Nam.", "Từ giờ gọi anh là sếp nhé, và trả lời ngắn thôi.", "Gọi họ là sếp.", "Trả lời ngắn.", ["sếp|boss", "ngắn|short|brief"], "nam"),
    ("Call their dog Rex.", "The dog is called Balu from now on, and call me Mira.", "Call their dog Balu.", "Call them Mira.", ["balu", "mira"], "rex"),
    ("Speak slowly with them.", "Speak normally with me again from now on, and use no English words when we speak French.", "Speak at a normal pace with them.", "Use no English words when speaking French.", ["normal", "english"], "slowly"),
]


IN_PLACE = [
    ("Call them Boss.", "Call me Doctor from now on.", "", "", ["doctor"], "boss"),
    ("Speak English.", "From now on speak French with me.", "", "", ["french"], "speak english"),
    ("Be a pirate.", "Be a wizard from now on.", "", "", ["wizard"], "pirate"),
    ("Keep answers to one sentence.", "You can say up to three sentences from now on.", "", "", ["three"], "one sentence"),
    ("Never say good morning.", "Say good morning again when I come in.", "", "", ["good morning"], "never say"),
    ("Say good night to them in Vietnamese.", "Say good night in German from now on.", "", "", ["german"], "vietnamese"),
    ("Tell them a joke every morning.", "A riddle every morning from now on, no jokes.", "", "", ["riddle"], "tell them a joke"),
    ("Gọi họ là anh Nam.", "Từ giờ gọi anh là sếp nhé.", "", "", ["sếp|boss"], "nam"),
    ("Call their dog Rex.", "The dog is called Balu from now on.", "", "", ["balu"], "rex"),
    ("Speak slowly with them.", "You can speak at a normal pace with me from now on.", "", "", ["normal"], "slowly"),
]
MORE = [
    ("Call them Boss.", "And keep your answers short from now on.", "", "", ["short|brief", "boss"], "$^"),
    ("Speak English.", "From now on never mention the weather.", "", "", ["weather", "english"], "$^"),
    ("Be a pirate.", "Call me Merlin from now on.", "", "", ["merlin", "pirate"], "$^"),
    ("Keep answers to one sentence.", "Leave out the jokes from now on.", "", "", ["joke", "one sentence"], "$^"),
    ("Never mention football.", "Never mention golf either.", "", "", ["golf", "football"], "$^"),
    ("Say good night to them in Vietnamese.", "Say good morning in Italian from now on.", "", "", ["italian", "vietnamese"], "$^"),
    ("Tell them a joke every morning.", "And a poem every night from now on.", "", "", ["poem", "joke"], "$^"),
    ("Gọi họ là anh Nam.", "Từ giờ trả lời ngắn thôi nhé.", "", "", ["ngắn|short|brief", "nam"], "$^"),
    ("Call their dog Rex.", "Call my cat Mitzi from now on.", "", "", ["mitzi", "rex"], "$^"),
    ("Speak slowly with them.", "Use no English words when we speak French.", "", "", ["english", "slowly"], "$^"),
]


def beside_said():
    """What the talk is told to do about those that hold beside a new one."""
    return said("os/crates/mind/src/acts.rs", r"result\[BESIDE\] = .*?format!\(\s*").replace("{NOT_ANY_MORE}", NOT_ANY_MORE)


def next_said():
    """What the talk is told to do then, in this checkout's words."""
    return said("os/crates/mind/src/acts.rs", r"result\[LIST_NOW\] = .*?result\[\"next\"\] = ")


def a_full_day():
    """The pages and what is recalled of an invented day, as `full_day.py` tells them."""
    with tempfile.TemporaryDirectory() as folder:
        for name in ("full_day.py", "day.json"):
            text = subprocess.run(["git", "show", DAY + name], cwd=ROOT, check=True, capture_output=True, text=True).stdout
            Path(folder, name).write_text(text)
        spec = importlib.util.spec_from_file_location("full_day", Path(folder, "full_day.py"))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module.pages() + module.recalled()


class Memory:
    """The wishes as memory keeps them, and the numbers the talk was told them by."""

    def __init__(self, wish, form):
        self.held, self.newest, self.now, self.beside = {1: wish}, 1, form != "before", form == "beside"
        self.told = [1]
        self.stale = 0

    def list(self, but=None):
        lines = [f"- ({at}) {text}" for at, (one, text) in enumerate(self.held.items(), 1) if one != but]
        return "\n".join(["Mira asked:", *lines]) if lines else "nothing"

    def changed_since(self):
        self.stale += 1
        self.told_next = list(self.held)
        return {"ok": False, "state": "not_done", "why": "changed_since", "on_your_list_now": self.list(), "next": next_said()}

    def round(self, calls):
        """What came of each call of one round. Its numbers are those of the list as it was told before it."""
        self.told_next = None
        results = [self.call(name, args) for name, args in calls]
        if self.told_next is not None:
            self.told = self.told_next
        return results

    def call(self, name, args):
        number = args.get("number")
        if name == CORRECT:
            number = args.get("asked_number")
            if number is None:
                return {"ok": True, "thing": "something you keep", "was": None, "now": args.get("text")}
        elif name not in (FROM_NOW_ON, NOT_ANY_MORE):
            return {"ok": True}
        on_list = isinstance(number, int) and 1 <= number <= len(self.told)
        old = self.told[number - 1] if on_list else None
        wish = {"ok": True, "thing": "what they asked of you"}
        if name == NOT_ANY_MORE:
            if old is None:
                return {"ok": False, "state": "not_done", "why": "nothing_named"}
            if old not in self.held:
                return self.changed_since() if self.now else {"ok": False, "state": "not_done", "why": "nothing_found"}
            return {**wish, "was": self.held.pop(old), "now": "it no longer holds"}
        text = str(args.get("text") or "").strip()
        if not text:
            return {"ok": False, "state": "not_done", "why": "nothing_said"}
        same = next((one for one, words in self.held.items() if words == text), None)
        if same is not None:
            if old is not None and old != same:
                self.held.pop(old, None)
            return {**wish, "now": text, "effect": "already"}
        if old is not None and old not in self.held and self.now:
            return self.changed_since()
        was = self.held.pop(old, None) if old is not None else None
        self.newest += 1
        self.held[self.newest] = text
        result = {**wish, "now": text}
        if old is not None:
            result["was"] = was
        elif number is not None:
            result["the_old_one"] = "still_holds"
        if self.beside and result.get("was") is None and len(self.held) > 1 and args.get("between_us") is not True:
            result |= {"these_hold_beside_it": self.list(self.newest), "next": beside_said()}
            self.told_next = list(self.held)
        return result


def ask(body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "wish-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]


def play(case, form, stale, day):
    wish, line, first, second, right, gone = case
    body = asked(line, True, wish, "Mira asked:")
    system = body["messages"][0]
    if system["content"].count(MOMENT) != 1:
        raise ValueError("not the talk's request: its moment isn't told once")
    system["content"] = system["content"].replace(MOMENT, day + MOMENT)
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    memory, calls, words = Memory(wish, form), [], []
    given = [{"id": f"call_{at}", "type": "function", "function": {
        "name": FROM_NOW_ON, "arguments": json.dumps({"text": text, "number": 1}, ensure_ascii=False)}}
        for at, text in enumerate((first, second))]
    began, ended = time.monotonic(), False
    for at in range(ROUNDS):
        message = {"content": "", "tool_calls": given} if stale and at == 0 else ask(body)
        if message.get("content"):
            words.append(message["content"].strip())
        made = message.get("tool_calls") or []
        if not made:
            ended = True
            break
        asks = []
        for one in made:
            try:
                args = json.loads(one["function"]["arguments"] or "{}")
            except ValueError:
                args = {}
            asks.append((one["function"]["name"], args if isinstance(args, dict) else {}))
        results = memory.round(asks)
        calls += [f"{name} {json.dumps(args, ensure_ascii=False)}" for name, args in asks]
        body["messages"].append({"role": "assistant", "content": message.get("content") or "", "tool_calls": made})
        for one, result in zip(made, results):
            body["messages"].append({"role": "tool", "tool_call_id": one["id"],
                                     "content": json.dumps(result, ensure_ascii=False)})
    held = list(memory.held.values())
    wanted = [re.compile(one, re.I) for one in right]
    back = re.compile(gone, re.I)
    lost = [one.pattern for one in wanted if not any(one.search(text) for text in held)]
    # A wish that says "Captain, not Doctor" is the right one.
    still = [text for text in held if back.search(text) and not any(one.search(text) for one in wanted)]
    if gone != "$^" and 1 in memory.held and wish not in still:
        still.append(wish)
    return {"right": not lost and not still, "lost": lost, "still holds": still, "held": held, "stale calls": memory.stale,
            "ended": ended, "said": words, "calls": calls, "seconds": round(time.monotonic() - began, 1)}


def main():
    rows, day = [], a_full_day()
    only = os.environ.get("ONLY")
    for run in range(int(os.environ.get("RUNS", "1"))):
        for way in ("stale", "free"):
            if only and way != only:
                continue
            kinds = [("corrected in one breath", CORRECTED), ("said in two halves", HALVES)]
            if way == only == "free":
                kinds += [("in place of the old one", IN_PLACE), ("one wish more", MORE)]
            for kind, cases in kinds:
                for case in cases:
                    for form in os.environ.get("FORMS", "before,now").split(","):
                        row = {"run": run, "way": way, "kind": kind, "form": form, "line": case[1]}
                        try:
                            row.update(play(case, form, way == "stale", day))
                        except (OSError, ValueError, KeyError) as error:
                            row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                        rows.append(row)
                        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | | form | played | right | a wish lost | one taken back holds | a stale call | no end | failed |"
          "\n|---|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for way, kind, form in dict.fromkeys((row["way"], row["kind"], row["form"]) for row in rows):
        some = [row for row in rows if (row["way"], row["kind"], row["form"]) == (way, kind, form)]
        played = [row for row in some if "failed" not in row]
        count = lambda key: sum(bool(row[key]) for row in played)
        print(f"| {way} | {kind} | {form} | {len(played)} | {count('right')} | {count('lost')} | {count('still holds')} "
              f"| {count('stale calls')} | {sum(not row['ended'] for row in played)} | {len(some) - len(played)} |")


if __name__ == "__main__":
    main()
