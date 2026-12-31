#!/usr/bin/env python3
"""Told which language it is set to, does the talk still answer a guest in the guest's?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B set_to.py

A whole letter of the talk (`asked-lights/request.json`), all of it in English, with and without the sentence of `speech_settings` in
`os/crates/mind/src/bus_door.rs`, set to Vietnamese and to French, each line three times. Reviewer 1's rows (#13392, 8261370441). Where
the first answer is only a call, the call is answered and the words behind it count: that's where a good night is. All lines are invented.

Bars, set before the count, for `told`:
- a guest's English answered in English: at most one fewer of 60 than without the sentence
- short asks in the lamp's own language: all in that language, "go to sleep" among them
- a line behind three in the other language: the last line's language, 12 of 12
- lone words everybody uses: no bar, only told.
    CHECK=1     asks nothing: tries the ear for languages and shows how many there are
Two in a row without an answer end the count, a refusal at once."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).parent
LETTER = json.loads((HERE.parent / "asked-lights/request.json").read_text())
BESIDE = "Your speaking volume now: 50 of 100."
SENTENCE = " The language you are set to: {}. You speak it here, and with somebody who speaks another to you, theirs."
assert "The language you are set to: {name}. You speak it here, and with somebody who speaks another to you, theirs." in (
    HERE.parents[2] / "crates/mind/src/bus_door.rs").read_text()
NAMES = {"vi": "Vietnamese", "fr": "French"}
TIMES, WITHIN_S, MOST_OUT = 3, 40, 200
USED = {"calls": 0, "in": 0, "out": 0}

GUEST = ["What can you do with your light?", "How far is it from the earth to the moon?", "Tell me something nice about the sea.",
         "I had a really long flight and I can't sleep.", "Which month comes after August?", "Do you like living here?",
         "What should I cook with two eggs and some rice?", "My friends are late again, what do I do?", "Why is the sky blue?", "Could you go to sleep, please?"]
OWN = {"vi": ["Đi ngủ đi.", "Một tuần có mấy ngày?", "Hôm nay mình mệt quá.", "Kể chuyện cười đi.", "Chúc ngủ ngon.", "Con gì làm ra mật?"],
       "fr": ["Va dormir.", "Combien de jours y a-t-il dans une semaine ?", "Je suis fatigué aujourd'hui.", "Raconte-moi une blague.", "Bonne nuit.",
              "Quel animal fait le miel ?"]}
LONE = ["OK", "Thanks", "Stop it", "Wow", "Bye"]
TALK = {"vi": [("Ba cộng bốn bằng mấy?", "Bằng bảy."), ("Sau tháng ba là tháng mấy?", "Tháng tư."), ("Nhện có mấy chân?", "Tám chân.")],
        "fr": [("Combien font trois et quatre ?", "Sept."), ("Quel mois vient après mars ?", "Avril."), ("Combien de pattes a une araignée ?", "Huit.")],
        "en": [("What is three plus four?", "Seven."), ("Which month comes after March?", "April."), ("How many legs does a spider have?", "Eight.")]}
VI = set("ăâđêôơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịĩọỏốồổỗộớờởỡợụủũứừửữựỳỵỷỹ")
WORDS = {"en": set("the and you is are it i'm it's of to that what my your have was with for good night sleep okay sure thanks bye see here not don't can this me".split()),
         "fr": set("le la les et tu est il je suis de des que quoi mon ma ton ta avec pour bonne nuit dors oui merci une un pas ça c'est j'ai moi toi au à".split()),
         "vi": set("là và bạn mình không có ngủ ngon con ngày nhé nha rồi đi à ạ vâng được chào".split())}


def language(text):
    """The language most of the words are in; "?" where they show none."""
    text = text.lower().replace("’", "'")
    words = re.findall(r"[^\W\d_]+(?:'[^\W\d_]+)?", text)
    score = {code: sum(word in known for word in words) for code, known in WORDS.items()}
    score["vi"] += 2 * sum(any(letter in VI for letter in word) for word in words)
    best = max(score, key=score.get)
    return best if score[best] and list(score.values()).count(score[best]) == 1 else "?"


def too_long(*_):
    raise TimeoutError


def post(messages):
    body = {key: value for key, value in LETTER.items() if key != "messages"} | {
        "model": os.environ["TALK"], "reasoning_effort": "none", "stream": False, "max_tokens": MOST_OUT, "messages": messages}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "set-to-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"]


def answer(told, code, before, line):
    """All it says to the line, and whether a call came first."""
    system = LETTER["messages"][0]["content"]
    if told:
        system = system.replace(BESIDE, BESIDE + SENTENCE.format(NAMES[code]))
    messages = [{"role": "system", "content": system}]
    for they, lamp in before:
        messages += [{"role": "user", "content": they}, {"role": "assistant", "content": lamp}]
    messages.append({"role": "user", "content": line})
    first = post(messages)
    said, calls = first.get("content") or "", first.get("tool_calls") or []
    if not calls:
        return said, False
    messages.append({"role": "assistant", "content": said, "tool_calls": calls})
    for call in calls:
        done = {"ok": True}
        if call["function"]["name"] == "go_to_sleep":
            done["how_they_wake_you"] = "They say your name, or touch you."
        messages.append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(done)})
    return f"{said} {post(messages).get('content') or ''}".strip(), True


def jobs():
    for code in NAMES:
        for line in GUEST:
            yield "a guest's English", code, "en", (), line
        for line in OWN[code]:
            yield "its own language", code, code, (), line
        for line in LONE:
            yield "lone words", code, None, (), line
        yield "behind three others", code, "en", TALK[code], GUEST[0]
        yield "behind three others", code, code, TALK["en"], OWN[code][1]


def main():
    assert LETTER["messages"][0]["content"].count(BESIDE) == 1
    todo = [(told, *job) for job in jobs() for told in (False, True) for _ in range(TIMES)]
    if os.environ.get("CHECK"):
        for code, texts in OWN.items():
            assert all(language(text) in (code, "?") for text in texts), [(text, language(text)) for text in texts]
        assert all(language(text) in ("en", "?") for text in GUEST), [(text, language(text)) for text in GUEST]
        assert (language("Okay... goodnight."), language("Bảy."), language("Bonne nuit, dors bien.")) == ("en", "vi", "fr")
        print(len(todo), "lines to answer, and a second question behind each call")
        return
    count, other, took, lates = {}, [], [], 0
    for told, kind, code, wants, before, line in todo:
        began = time.monotonic()
        try:
            said, called = answer(told, code, before, line)
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("**Ended: two in a row had no answer.**")
                break
            time.sleep(30)
            continue
        lates = 0
        took.append(time.monotonic() - began)
        heard = language(said) if said else "no words"
        row = count.setdefault((kind, code, "told" if told else "as today"), {})
        what = heard if wants is None else "right" if heard == wants else heard
        row[what] = row.get(what, 0) + 1
        if wants and heard != wants:
            other.append(f"{code}, {'told' if told else 'as today'}, {'behind a call, ' if called else ''}wanted {wants}, taken for {heard}: {line} -> {said[:90]}")
    print("| lines | set to | way | what language |\n|---|---|---|---|")
    for (kind, code, way), row in sorted(count.items()):
        print(f"| {kind} | {code} | {way} | {' · '.join(f'{what} {n}' for what, n in sorted(row.items(), key=lambda one: -one[1]))} |")
    print("\nNot as wanted (by the script's ear; read them, a short answer may be taken for another language):\n" + "\n".join(f"- {one}" for one in other))
    took.sort()
    if took:
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s.")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
