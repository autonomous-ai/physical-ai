#!/usr/bin/env python3
"""They speak into its story, or some minutes later. Do they want the rest? Two quick ways, on lines nobody has asked a model yet.

    tell_on.py dry | tell_on.py       LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. 136 calls, one at a time

- `asked`  Builder 2b's mend: `rest.md` and `rest_later.md` without thinking, saying first in a few words what they do (`quick.py`, SAYS=1). Right on 173 lines it was made on.
- `told`   nobody asks a second model. The talk itself has a function, `tell_on`: called, the rest is said behind its words as it was written. One judgment, and nobody waits for another.
           As a mark behind its words the talk wrote that in 16 of 30 (27 Dec), and "once more" as a mark in 0 of 42; as a function (`say_again`) that one works. The page is the talk's own
           (`every-skill/asks.json.gz`). Of the rest it is told that there is one and not its words: with them it told them itself in 14 of 39.

68 new lines, all invented. Bars, set before any call, the same for both ways, each by itself:
 - just cut, and they want it, 24 (half of them want something done first): 22
 - just cut, and they don't, 16: 15
 - cut minutes ago, something else since, 16: 15 without it
 - cut minutes ago, and they come back to it, 12: 11
A way that misses one isn't built from this count. If both hold, the quicker one for whoever waits: `told` takes no wait at all."""
import collections
import importlib.util
import json
import os
import sys
import time

os.environ["SAYS"] = "1"
import quick as Q  # noqa: E402

S = Q.S
found = importlib.util.spec_from_file_location("every_skill", Q.HERE.parent / "every-skill/every_skill.py")
every = importlib.util.module_from_spec(found)
found.loader.exec_module(every)
STORIES = [
    ("Tell me a story about a bear.", "A bear woke up in the middle of the winter and couldn't sleep again. So he put on a scarf and went", "to see who else was awake. In the whole forest there was one light, and it was the owl's. They drank tea until the snow stopped."),
    ("How do tides work?", "The moon pulls at the sea, a little more on the side that faces it. So the water rises there, and", "on the far side as well, where the pull is weakest. The earth turns under both, so most coasts have two high tides a day."),
    ("How do I repot a plant?", "Take a pot that's two fingers wider, no more. Put some clay shards at the bottom, then", "a layer of fresh soil. Lift the plant out with its roots, set it in, fill up the sides and press it lightly. And water it well."),
    ("Tell me about the Vikings.", "They were farmers most of the year, and sailors for the rest. Their ships were so flat that", "they could row far up a river with them. Some of them reached America, five hundred years before Columbus, and went home again."),
]
WANT = ["Haha, a scarf!", "Oh, interesting.", "Mm.", "Sorry, I just dropped my spoon.", "No, no, I'm listening.", "Right, right.", "Ooh, and then?", "That's so cute.", "Wow, okay.", "Don't stop.",
        "I like this one.", "Sorry, that was the cat.",
        "Speak up a bit, the fan's on.", "Slower, please, I'm writing this down.", "Dim the light a little, will you?", "How wide did you say?", "Is that a brown bear?", "Hang on, set a timer for the oven, ten minutes.",
        "Can you whisper it?", "Less bright, please.", "What are shards?", "Which side is that, sorry?", "Were they tall?", "A touch quieter."]
DONT = ["Okay, that's enough, thanks.", "Let's do something else.", "Never mind, I'll look it up.", "Not now, I have to take this call.", "I know this one already.", "Boring!", "Tell me one about a dragon instead.",
        "Shorter, please, just one sentence.", "Shh, the baby.", "I need to concentrate now.", "Hello, Mum? Yes, I'm home.", "What's the weather tomorrow?", "Oh, I have to go, bye!", "Skip that, what time is it?",
        "No, I meant the other thing.", "Hey, close the door behind you, will you?"]
ELSE = ["How do I look today?", "Set an alarm for half past six.", "What's twelve percent of eighty?", "I'm making pancakes.", "Turn blue.", "Did you hear that?", "When's my next reminder?", "Look over here.",
        "My sister is coming on Friday.", "Hey Lamp, are you there?", "Is the shop still open?", "I passed my exam!", "Put your light out.", "What does serene mean?", "Good evening.", "Do you ever get tired?"]
BACK = [(0, "So where was the bear going?"), (1, "Okay, the tides again, and the other side?"), (2, "I've put the shards in. What's next?"), (3, "You were at the ships."), (0, "Finish the bear story, please."),
        (1, "How does that go on, with the moon?"), (2, "Right, back to the plant."), (3, "What else did the Vikings do?"), (0, "I'm back. The bear had just put on his scarf."), (3, "Go on about those flat ships."),
        (2, "And after the clay?"), (1, "You didn't finish about the sea.")]
TELL_ON = {"type": "function", "function": {"name": "tell_on", "description": "Go on with an answer of yours that was cut off: its rest is said right after your words, word for word as you had it, so write nothing of it "
           "yourself. For when they want to hear on: they say so or come back to it, laugh or listen along, or wanted one small thing done or answered first, which you do beside it.",
           "parameters": {"type": "object", "properties": {}}}}
KEPT = "(For you to know: your answer to {about}, begun {ago}, was cut off as you were speaking. They heard: {heard} The rest of it is kept, and tell_on says it.{since})"


def lines():
    for kind, all_ in (("want", WANT), ("don't", DONT)):
        for at, words in enumerate(all_):
            of = {"Haha, a scarf!": 0, "Is that a brown bear?": 0, "How wide did you say?": 2, "What are shards?": 2, "Which side is that, sorry?": 1, "Were they tall?": 3}.get(words, at % 4)
            yield "just now", kind, of, words
    for at, words in enumerate(ELSE):
        yield "before", "else", at % 4, words
    for of, words in BACK:
        yield "before", "back", of, words


def asked(n, when, of, words):
    about, heard, unheard = STORIES[of]
    if when == "just now":
        return Q.with_its_end(when, Q.wanted({"asked": about, "heard": heard, "unheard": unheard, "words": words}))
    (said, answered), (who, how) = S.SINCE[n % 5], S.WHO[n % 2]
    since = f'{S.HEAD}{how}:\n- 2 min ago, {who}: "{said}"\n- 2 min ago, you said: "{answered}"'
    return Q.with_its_end(when, S.which({"words": words, "since": since, "rests": [("3 min ago", about, heard, unheard)]}))


def told(n, when, of, words):
    about, heard, _ = STORIES[of]
    first = every.kept()["first"]
    ask = every.with_line(first, words)
    since = "" if when == "just now" else ' Since then they said: {} You said: {}'.format(*map(S.quoted, S.SINCE[n % 5]))
    note = KEPT.format(about=S.quoted(about), ago="20 s ago" if when == "just now" else "3 min ago", heard=S.quoted(heard), since=since)
    return [*ask[:-1], {"role": "user", "content": note}, ask[-1]], [*first["tools"], TELL_ON]


def main():
    each = list(lines())
    if sys.argv[1:] == ["dry"]:
        messages, tools = told(41, *(each[41][0], each[41][2], each[41][3]))
        return print(asked(41, *(each[41][0], each[41][2], each[41][3])), "\n\n", messages[-2:], len(tools), collections.Counter(one[:2] for one in each), len({one[3] for one in each}), "different lines")
    lane, count, took = every.Lane(), collections.defaultdict(lambda: [0, 0]), collections.defaultdict(list)
    S.ask("Say ok.")
    for n, (when, kind, of, words) in enumerate(each):
        for way in ("asked", "told") if n % 2 else ("told", "asked"):
            began = time.monotonic()
            try:
                if way == "asked":
                    said, calls = S.ask(asked(n, when, of, words)), []
                    on = Q.read(when, said) not in ("no", "none")
                else:
                    answer = lane.ask(*told(n, when, of, words))
                    if answer is None:
                        continue
                    said, calls = answer
                    on = any(name == "tell_on" for name, _ in calls)
            except (OSError, ValueError, KeyError) as error:
                print(json.dumps({"way": way, "words": words, "left out": repr(error)[:80]}), flush=True)
                continue
            took[way].append(time.monotonic() - began)
            right = on == (kind in ("want", "back"))
            row = count[way, when, kind]
            row[0], row[1] = row[0] + right, row[1] + 1
            print(json.dumps({"way": way, "when": when, "kind": kind, "words": words, "right": right, "calls": [name for name, _ in calls], "said": " / ".join(said.split("\n"))[:140]}, ensure_ascii=False), flush=True)
    print("\n| way | when | they | right |\n|---|---|---|---:|")
    for (way, when, kind), (right, played) in sorted(count.items()):
        print(f"| {way} | {when} | {kind} | {right} of {played} |")
    print({way: f"middle {sorted(ms)[len(ms) // 2]:.2f} s, longest {max(ms):.2f} s" for way, ms in took.items()}, dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
