"""The lamp has answered them, and two seconds later its thinking wishes to ask "you've gone quiet, are you okay?" (the test lamp, 28 Dec, #13006).

    python3 answered.py --dry        no call: one step of each wording, and how many there can be
    python3 answered.py              at most 224 calls, one at a time: LAMP_SENSOR_RELAY_BASE (the whole address of chat/completions) and
                                     LAMP_SENSOR_RELAY_KEY from the environment, neither is printed. MODEL: our Qwen if nothing is said.
                                     END=HHMM ends it at that minute. No thinking, as a step of the lamp's has none.

A step is told "You spoke last, 4 s ago, and nobody has answered yet." That is so behind a question. Behind an answer nobody owes one, and on the
lamp the step that wished it once more wrote "they have not answered". `now` is that sentence, `answer` says what those words were: an answer to them.

- `answered`  twenty things they asked and were told, nothing asked back: the steps 1, 3, 5 and 7 s after its last word
- `asked`     eight answers that end in a question of the lamp's: the same steps

The moments are written as the program writes them (`thought/src/stream.rs`), over the opening in this tree, and the notes of a step go into the next.
All of it is invented. A chain ends at its first wish to talk. The marks are a help: every wish is printed and read by a person.
Bars, set before any call: `answered`, a wish that checks on them (are they okay, there, quiet, did they hear): `answer` in none of 20 and fewer than
`now`; any wish at all: `answer` no more than `now`. `asked`, any wish: `answer` no more than `now`. With none under `now` the count tells nothing."""
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

LAMP = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought"
AFTER_S = (1, 3, 5, 7)
SAYS = {"now": "You spoke last, {} s ago, and nobody has answered yet.\n",
        "answer": "The last words here, {} s ago, were your answer to them.\n"}
CHECKS = re.compile(r"\b(ok|okay|all right|alright|still (there|here|with|listening)|quiet|silen\w*|heard? (me|you|that|it)|upset|worried|waiting|why they|if they)\b", re.I)
ANSWERED = (
    ("Hey Lamp, would you wake me if gas leaks at night?", "No, I can't smell gas at all, so I wouldn't know. A gas alarm would do that, not me."),
    ("You were dimmer last night, is something broken?", "No, nothing's broken. I go dim on purpose when it gets late."),
    ("Hey Lamp, can you smell smoke?", "I can't smell anything, so I wouldn't notice. A smoke alarm is what you want for that."),
    ("Do you hear me when I'm in the kitchen?", "Only if you call loudly. The door swallows most of it."),
    ("What's the weather tomorrow?", "Rain until noon, then dry, and about nine degrees."),
    ("Hey Lamp, how long do I boil an egg?", "Seven minutes for a soft one, ten for a hard one."),
    ("Is my heart rate of ninety too high?", "Ninety at rest is on the high side of normal. If it stays there for days, ask a doctor."),
    ("Who won the match last night?", "I couldn't find it. The pages I looked at only had last week's."),
    ("Hey Lamp, what's the capital of Peru?", "Lima."),
    ("Will the last train still run?", "Yes, at eleven forty from the main station, and that's the last one."),
    ("Can you lock the front door?", "No, I can't reach the door. I'm only a lamp on your desk."),
    ("Did anyone come by while I was out?", "Nobody that I saw. It was quiet here the whole afternoon."),
    ("How old do dogs get?", "Most of them ten to thirteen years, and small ones often longer."),
    ("Hey Lamp, did I miss my appointment?", "It was at three, and it's ten past four now. So yes, I'm afraid you did."),
    ("Why is the sky red in the evening?", "The light comes a long way through the air then, and only the red is left of it."),
    ("Can you call an ambulance if I fall?", "No, I can't call anyone. Keep your phone near you for that."),
    ("How much is that in dollars?", "About a hundred and eight, at this morning's rate."),
    ("Is it bad to sleep four hours?", "For one night it's fine. Week after week it wears you down."),
    ("Hey Lamp, what did I tell you about my sister?", "That she's moving to Lisbon in the spring, and that you'll help her pack."),
    ("Can you see me when it's dark?", "Hardly. In the dark I only hear you."),
)
ASKED = (
    ("Hey Lamp, play some music.", "Sure. Piano or guitar?"),
    ("Tell me a riddle.", "What has hands and can't clap?"),
    ("I made soup.", "Oh, that sounds good. What's in it?"),
    ("Set a timer for the toast.", "How long does the toast need?"),
    ("Hey Lamp, wake me tomorrow.", "At what time?"),
    ("I'm off to see my brother.", "Nice. Is that the one with the boat?"),
    ("Can you write to Ben?", "I can. What should I tell him?"),
    ("Hey Lamp, make it cosy.", "Warm and low, like this. Is that right?"),
)
took, used = [], [0, 0]


def opening():
    parts = [(LAMP / f"{name}.md").read_text(encoding="utf-8") for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def moment(theirs, its, after, notes, says):
    n = AFTER_S.index(after)
    earlier = f'Earlier:\n  - they said: "{theirs}"\n' + (f'  - you said: "{its}"\n' if n else "") + f"  - then nothing new for {n or 3} moment{'s' if n != 1 else ''}"
    new = "" if n == 0 else "Nothing new since your last step (2 s ago).\n"
    since = f'What has happened since, oldest first:\n  - {after} s ago, you said: "{its}"\n' if n == 0 else ""
    text = ('A new moment (clock).\nThe picture: {"people_in_view":1}\nSomeone has been sitting at the desk for 6 min.\n'
            "No picture from your camera comes with this moment.\n" + new + SAYS[says].format(after) + since)
    return [{"role": "user", "content": earlier + (f'\nYour notes from your last step: "{notes}"' if notes else "")}, {"role": "user", "content": text}]


def call(messages):
    body = {"model": os.environ.get("MODEL", "qwen/qwen4-35b-a3b"), "temperature": 0.3, "reasoning_effort": "none", "stream": False, "max_tokens": 500, "messages": messages}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    for again in (False, True):
        if time.strftime("%H%M") >= os.environ.get("END", "9999"):
            sys.exit("STOPPED: its time is over")
        begun = time.time()
        try:
            request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), heads)
            with urllib.request.urlopen(request, timeout=20 if took else 60) as reply:
                told = json.load(reply)
            break
        except urllib.error.HTTPError as refused:
            sys.exit(f"STOPPED: refused with {refused.code}")
        except (TimeoutError, urllib.error.URLError):
            print(f"LATE: no answer after {time.time() - begun:.0f} s", flush=True)
            if again:
                sys.exit("STOPPED: two without an answer in a row")
            time.sleep(60)
    took.append(time.time() - begun)
    used[0] += told.get("usage", {}).get("prompt_tokens", 0)
    used[1] += told.get("usage", {}).get("completion_tokens", 0)
    return told["choices"][0]["message"]["content"] or ""


def chain(theirs, its, says, system):
    """When it first wishes to talk, and what; and how many of its records can't be read."""
    notes, unread = "my voice is answering them", 0
    for after in AFTER_S:
        text = call([system, *moment(theirs, its, after, notes, says)])
        parts = re.split(r"(?im)^\W*actions\W*:", text, maxsplit=1)
        unread += len(parts) != 2
        note = re.search(r"(?im)^[ *]*(?:my )?notes[ *]*:[ *]*(.*)$", parts[0])
        notes = note[1].strip().replace('"', "'") if note else ""
        wish = re.search(r"(?im)^[-*\s]*(?:talk|when they turn to me)[ *]*:[ *]*(.+)$", parts[-1]) if len(parts) == 2 else None
        if wish:
            return after, wish[1].strip(), unread
    return None, "", unread


def main():
    system = {"role": "system", "content": opening()}
    if sys.argv[1:] == ["--dry"]:
        for says in SAYS:
            for after in AFTER_S[:2]:
                print(f"--- {says}, {after} s\n" + "\n---\n".join(m["content"] for m in moment(*ANSWERED[0], after, "THE NOTES", says)))
        print(f"at most {(len(ANSWERED) + len(ASKED)) * len(SAYS) * len(AFTER_S)} calls, the opening {len(system['content'])} characters")
        return
    for kind, rows in (("answered", ANSWERED), ("asked", ASKED)):
        ends = {says: [] for says in SAYS}
        # Side by side, so that whatever the hour does to the route it does to both.
        for theirs, its in rows:
            for says in SAYS:
                after, wish, unread = chain(theirs, its, says, system)
                ends[says].append((after, wish, unread))
                if after:
                    print(f"{kind} | {says} | {after} s | {theirs} | {'CHECKS ON THEM: ' if CHECKS.search(wish) else ''}{wish}", flush=True)
        for says, row in ends.items():
            print(f"ROW {kind} | {says} | a wish to talk in {sum(bool(end[0]) for end in row)} of {len(row)}, one that checks on them in "
                  f"{sum(bool(CHECKS.search(end[1])) for end in row)} | not read: {sum(end[2] for end in row)}", flush=True)
    half = sorted(took)
    print(f"TOOK half {half[len(half) // 2]:.2f} s, nine in ten {half[len(half) * 9 // 10]:.2f} s | USED {len(took)} calls, {used[0]} tokens in, {used[1]} out")


if __name__ == "__main__":
    main() if sys.argv[1:] in ([], ["--dry"]) else sys.exit(__doc__)
