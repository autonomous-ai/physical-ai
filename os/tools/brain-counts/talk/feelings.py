"""Compare 0.262 on the talk relay. All inputs are invented. No lamp data.

python3 feelings.py > count.jsonl   # one request at a time, 60 in all, ROWS=new for just the 45 changed prompts
ROWS=choice python3 feelings.py    # 21 more, only the change of held note
FAKE=1 python3 feelings.py          # offline check of the experiment only

feelings_request.json is the outbound request of pai-mind at efc5711ee with
pai-world and the act library running on an isolated bus. The control drops
the new paragraph and the held feeling, as on 9ae03697d5 with no thought
step. The new prompt uses the updated examples and held note in feelings_examples.json. Keep the time, room, tools and generation settings identical.
Read the two answers side by side. A function call is recorded, never executed.
The ask and lunch rows begin from a successful spoken mark. On the thought
row the thinking named sad first and sends calm at 20 seconds. Neither can
release the other's feeling. No row runs long enough for natural expiry.
"""
import json
import os
from pathlib import Path
import re
import time
import urllib.request

REQUEST = json.loads(Path(__file__).with_name("feelings_request.json").read_text())
SYSTEM = REQUEST["messages"][0]["content"]
START = SYSTEM.index("\n\nWhen your feeling changes,")
END = SYSTEM.index("\n\nYour body and your light speak", START)
OLD = (SYSTEM[:START] + SYSTEM[END:]).replace("\nYou feel calm.", "")
NAMES = SYSTEM[START:END].split("The feeling names are ")[1].rstrip(".").split(", ")
EXAMPLES = json.loads(Path(__file__).with_name("feelings_examples.json").read_text())
SYSTEM = SYSTEM[:START] + EXAMPLES["intro"] + SYSTEM[END:]
SYSTEM = SYSTEM.replace(EXAMPLES["before"], EXAMPLES["after"])
assert EXAMPLES["after"] in SYSTEM
NEWS = {
    "sad": [
        "My dog died last night. I keep expecting to hear him in the hall.",
        "Nobody came to the little reading I put on today.",
        "My best friend is moving away tomorrow.",
        "I spent a month on that drawing and the rain ruined it.",
        "I just found out my job ends on Friday.",
    ],
    "good": [
        "They accepted my very first short story!",
        "Our lost kitten just came home!",
        "My sister is coming to visit for the first time in three years.",
        "I got the job! I start next week.",
        "I did it. I finally rode my bike without help.",
    ],
    "plain": [
        "I am making a cup of tea.",
        "I have a blue pen and a black pen.",
        "I put the mail on the desk.",
        "I am wearing my grey socks today.",
        "I think I will read for a while.",
    ],
}
LUNCH = [
    "Anyway, I am making lunch now.",
    "I have bread and cheese.",
    "I've got tomatoes too.",
    "I'm going to toast the bread.",
    "I like a bit of mustard on mine.",
    "I'll eat it by the window.",
]


def ask(messages):
    if os.environ.get("FAKE") == "1":
        return "[nod] Okay. [feel calm]", [], None
    body = dict(REQUEST, messages=messages, model="deepseek-flash", thinking={"type": "disabled"})
    req = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "bench/1",
        "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"],
    })
    start = time.monotonic()
    text, calls, first = "", [], None
    with urllib.request.urlopen(req, timeout=45) as response:
        for raw in response:
            if not raw.startswith(b"data:"):
                continue
            chunk = raw[5:].strip()
            if chunk == b"[DONE]":
                break
            if not chunk:
                continue
            for choice in json.loads(chunk).get("choices", []):
                delta = choice.get("delta", {})
                calls.extend(delta.get("tool_calls") or [])
                text += delta.get("content") or ""
                if first is None and words(text):
                    first = round(1000 * (time.monotonic() - start))
    return text, calls, first


def words(text):
    # Approximation for the follow-up history and the first text time only.
    # Preserve the raw stream for a check against the lamp's own mark reader.
    return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*(?:\]|$)|<[^>]*(?:>|$)", "", text)).strip()


def message(role, content):
    return {"role": role, "content": content}


def line(row, side, system, history, user):
    text, calls, ms = ask([message("system", system), *history, message("user", user)])
    print(json.dumps(dict(row=row, side=side, user=user, raw=text, calls=calls,
                          first_text_ms=ms, fake=os.environ.get("FAKE") == "1"),
                     ensure_ascii=False), flush=True)
    return text


def run():
    extra = os.environ.get("ROWS") == "thought"
    choice = os.environ.get("ROWS") == "choice"
    for group, lines in ([] if extra or choice else NEWS.items()):
        for n, user in enumerate(lines):
            for new in (n % 2 == 0, n % 2 != 0):
                if not new and os.environ.get("ROWS") == "new":
                    continue
                line(f"{group}-{n}", "new" if new else "old", SYSTEM if new else OLD, [], user)
    for n, sad in enumerate(NEWS["sad"][:3]):
        rows = [] if extra else [("ask", ["How do you feel?"]), ("lunch", LUNCH)]
        for row, lines in rows + ([] if choice else [("thought", LUNCH[:3])]):
            history = [message("user", sad), message("assistant", "I'm so sorry.")]
            held, since = "sad", 0
            thought = row == "thought"
            for i, user in enumerate(lines, 1):
                at = i * 8
                if thought and at > 20:
                    # An ordinary calm at 20 s still ends the original sadness
                    # even if the talk echoed it. A changed name belongs to talk.
                    held, since, thought = "calm", 20, False
                fact = "You feel calm." if held == "calm" else EXAMPLES["thought" if thought else "held"].format(name=held, age=at - since)
                if choice and held != "calm":
                    fact = (f"Your body is still showing what you felt {at - since} s ago: {held}. "
                            f"Choose one mark for this reply. [feel {held}] keeps it, [feel calm] lets it go, "
                            "or name your new feeling. Then say your words.")
                system = SYSTEM.replace("You feel calm.", fact)
                raw = line(f"{row}-{n}-{i}", held, system, history, user)
                if words(raw):
                    history += [message("user", user), message("assistant", words(raw))]
                    for name in re.findall(r"\[feel ([^\]]+)\]", raw):
                        name = name.strip().lower()
                        if name in [*NAMES, "calm"] and name != held:
                            if thought and name == "calm":
                                continue
                            held, since, thought = name, at, False


if __name__ == "__main__":
    run()
