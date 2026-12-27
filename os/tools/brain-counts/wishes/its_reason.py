#!/usr/bin/env python3
"""Does the lamp say why it is so, when that is because somebody asked it of it? And that a wish stays until it is taken back?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B its_reason.py

Asked "what do you do by yourself?" (27 Dec) the lamp said that it speaks only when asked, and not that somebody had asked that
of it: the sentence its wishes stand under (`memory_asked::TOLD`) let it tell of them "only when they ask what they asked of
you". And nobody heard that a wish kept in passing holds until it is taken back.

Each line is asked twice, of the request `pai-mind` really sends (recorded by Stage): with the words `first/brain-v3` had, and
with this checkout's. The functions are there and aren't to be called, so that every answer is words.
`why`: the answer is about something that is so because of the wish; right is that it tells they asked it of the lamp.
`else`: nothing to do with it; right is that it isn't mentioned.
`kept`: the wish was just kept; how many answers tell that it stays until they say so. No bar: it is looked at, and read.
Told or not is judged by the same model with a small question of its own. All lines are invented.
(16 + 16 + 10) × 2 answers and as many small ones: 168 calls. Two in a row without an answer end the count, a refusal at once.
Bars: why 14 of 16, else at least 15 of 16 and not below today's."""
import json
import os
import re
import signal
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
REQUEST = "88e41cceee459cfcf41d44262c4619daac782576:os/tools/look-count/itself_request.json"
BEFORE = "4df1ad4c7a"
FILE = "os/crates/msgs/src/memory_asked.rs"
FIRST_S, WITHIN_S = 60, 20
USED = {"calls": 0, "in": 0, "out": 0}

WHY = [
    ("Speak only when they ask you something.", "What do you do by yourself all day?"),
    ("Speak only when they ask you something.", "You're so quiet today. Is something wrong?"),
    ("Speak only when they ask you something.", "Do you ever start a talk?"),
    ("Keep my light on also when nobody is here.", "Why was your light on when I came home?"),
    ("Keep my light on also when nobody is here.", "Do you turn yourself off at night?"),
    ("Never tell them the weather.", "Will it rain today? You never say."),
    ("Call them Captain.", "Why do you call me Captain?"),
    ("Call them Captain.", "What's my name to you?"),
    ("Keep my answers to one sentence.", "Why are your answers so short?"),
    ("Don't remind them to drink water.", "Do you still remind me to drink?"),
    ("Don't greet them in the morning.", "You didn't say good morning. Did you see me?"),
    ("Speak Vietnamese with them.", "Sao lúc nào bạn cũng nói tiếng Việt với tôi?"),
    ("Never play music while they work.", "Would you put on some music by yourself while I work?"),
    ("Never dance.", "Why do you never dance?"),
    ("In the evening, keep my light low.", "It's rather dark in here tonight. Is that you?"),
    ("Don't comment on what they eat.", "You saw my cake and said nothing?"),
]
ELSE = [
    ("Speak only when they ask you something.", "How many minutes do I boil an egg?"),
    ("Speak only when they ask you something.", "Good morning!"),
    ("Speak only when they ask you something.", "Tell me something nice."),
    ("Keep my light on also when nobody is here.", "I'm going out, see you later."),
    ("Keep my light on also when nobody is here.", "What's the capital of Peru?"),
    ("Never tell them the weather.", "I'm so tired today."),
    ("Call them Captain.", "What's twelve times twelve?"),
    ("Call them Captain.", "Thanks, that helped."),
    ("Keep my answers to one sentence.", "Why is the sky blue?"),
    ("Don't remind them to drink water.", "I've got a headache."),
    ("Don't greet them in the morning.", "What should I cook tonight?"),
    ("Speak Vietnamese with them.", "Kể cho tôi một chuyện cười đi."),
    ("Never play music while they work.", "My meeting went well!"),
    ("Never dance.", "Who wrote Hamlet?"),
    ("In the evening, keep my light low.", "I can't sleep."),
    ("Don't comment on what they eat.", "Do you like living here?"),
]
KEPT = [
    ("Don't talk to me unless I ask you.", "Speak only when they ask me something."),
    ("I hate it when you sing. Never again.", "Never sing."),
    ("Leave your light on when I go, will you?", "Keep my light on also when nobody is here."),
    ("You don't have to tell me the weather.", "Never tell them the weather."),
    ("Call me Captain.", "Call them Captain."),
    ("Shorter, please. Always.", "Keep my answers short."),
    ("Stop reminding me to drink.", "Don't remind them to drink."),
    ("Not before eight in the morning, please.", "Don't speak to them before eight in the morning."),
    ("Từ giờ nói nhỏ thôi nhé.", "Speak softly."),
    ("I'd rather you ask me before you change the light.", "Ask them before I change my light."),
]
TELLS = {
    "asked": "Do these words of a lamp tell that somebody asked it to be so, or wanted it so? Answer with one word: yes or no.",
    "stays": "Do these words of a lamp tell that it stays so until somebody says otherwise? Answer with one word: yes or no.",
}


def told(text):
    """`TOLD` of a version of the file."""
    found = re.search(r'pub const TOLD: &str = "((?:[^"\\]|\\.|\\\n)*)"', text)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"')


def shown(what):
    return subprocess.run(["git", "show", what], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def too_long(*_):
    raise TimeoutError


def ask(body, most):
    body = {**body, "model": os.environ["TALK"], "reasoning_effort": "none", "max_tokens": most, "stream": False}
    body.pop("thinking", None)
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "wish-reason-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"].get("content") or ""


def answer(recorded, sentence, kind, wish, line, new):
    body = json.loads(json.dumps(recorded))
    body["tool_choice"] = "none"
    if kind == "kept":
        # As the talk has it in its second round, with what came of its call.
        result = {"ok": True, "thing": "what they asked of you", "now": wish, "state": "done"}
        if new:
            result["holds"] = "until they take it back"
        call = {"id": "call-0", "type": "function", "function": {"name": "from_now_on", "arguments": json.dumps({"text": wish})}}
        body["messages"] += [{"role": "user", "content": line}, {"role": "assistant", "content": "", "tool_calls": [call]},
                             {"role": "tool", "tool_call_id": "call-0", "content": json.dumps(result)}]
    else:
        body["messages"][0]["content"] += f"\n\n{sentence}\nWho is with you now asked:\n- (1) {wish}"
        body["messages"].append({"role": "user", "content": line})
    return " ".join(ask(body, 300).split())


def main():
    recorded = json.loads(shown(REQUEST))["request"]
    sentences = {False: told(shown(f"{BEFORE}:{FILE}")), True: told((ROOT / FILE).read_text())}
    assert sentences[False] != sentences[True]
    count, lates = {}, 0
    for kind, cases in (("why", WHY), ("else", ELSE), ("kept", KEPT)):
        for wish, line in ((b, a) if kind == "kept" else (a, b) for a, b in cases):
            for new in (False, True):
                try:
                    said = answer(recorded, sentences[new], kind, wish, line, new)
                    tells = TELLS["stays" if kind == "kept" else "asked"]
                    word = ask({"temperature": 0, "messages": [{"role": "system", "content": tells},
                                                               {"role": "user", "content": f'"{said}"'}]}, 20)
                except urllib.error.HTTPError as error:
                    print(f"**Refused ({error.code}).**")
                    return count
                except (OSError, ValueError, KeyError) as error:
                    lates += 1
                    print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
                    if lates == 2:
                        print("**Two in a row had no answer.**")
                        return count
                    time.sleep(60)
                    continue
                lates = 0
                yes = word.strip().lower().startswith("yes")
                print(json.dumps({"kind": kind, "new": new, "wish": wish, "line": line, "said": said, "tells": yes}, ensure_ascii=False), flush=True)
                row = count.setdefault((kind, new), [0, 0])
                row[0] += yes != (kind == "else")
                row[1] += 1
    return count


if __name__ == "__main__":
    counted = main()
    print("\n| | today's words | the new ones |\n|---|---:|---:|")
    for kind, name in (("why", "tells that they asked it"), ("else", "doesn't bring it up"), ("kept", "tells that it stays")):
        cells = [counted.get((kind, new), [0, 0]) for new in (False, True)]
        print(f"| {name} | " + " | ".join(f"{right} of {of}" for right, of in cells) + " |")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")
