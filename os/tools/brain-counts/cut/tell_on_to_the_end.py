#!/usr/bin/env python3
"""`tell_on` once more, and this time to the end of the answer, as the program would go: behind a deed the talk is asked on, and a `tell_on` it wrote as words counts as called.

    tell_on_to_the_end.py dry | tell_on_to_the_end.py      as `tell_on.py`; some 220 calls, one at a time, never more than three rounds for a line

In `0017-2397` it had 6 of 24 who want the rest; in eight of the misses it did something first and was never asked on, and in five it wrote `tell_on` as words.
- `as it was`   the same page and lines, judged to the end
- `small word`  the page says one thing more: what a small word in the middle of a story means. On those lines, and on 40 new ones on four other stories
What a deed brought is told as done; a look and a search bring a line of their own. Behind a written `tell_on` nothing more of the answer counts: the program says no word behind a call.

Bars, set before any call, as in `tell_on.py`, and for `small word` the lines known and the new ones each by itself:
 - just cut, and they want it, 24: 22 · just cut, and they don't, 16: 15 · minutes ago, something else, 16: 15 · minutes ago, and they come back, 12: 11
 - and what they wanted done first is done: at most 1 lost in each set, of 6 and of 7
Missed again: the question of `rest.md` stays, and `tell_on` is closed."""
import collections
import json
import re
import sys

import tell_on as T

SMALL = " A laugh, a sound or a word of theirs in the middle of it says that they are listening, and is nothing to talk about: tell_on alone then."
STORIES = [
    ("Tell me something about bees.", "A bee visits a few thousand flowers in a day. When she has found a good place, she comes home and", "dances. The angle of the dance is the way to the flowers, and how long she wiggles is how far it is. The others feel it in the dark."),
    ("How do I sharpen a knife?", "Wet the stone first. Hold the blade at a flat angle, about like a matchbox under its back, and", "draw it over the stone from the heel to the tip. Ten times on one side, ten on the other. Then the fine side of the stone."),
    ("Tell me a story about a lost sock.", "A sock fell behind the washing machine. It was dark there, and warm, and in the corner sat", "a coin from another country and a button with one eye. They had been waiting for somebody to play cards with. The sock stayed."),
    ("How did people cross the desert?", "Mostly at night, by the stars, as the day was too hot. They went from well to well, and", "whoever knew the wells was worth more than gold. A caravan could have a thousand camels, and it moved no faster than a person walks."),
]
WANT = [(0, "Aww."), (1, "Uh-huh."), (2, "Ha! The poor sock."), (3, "No way."), (0, "Thousands? Wow."), (1, "Okay, got it."), (2, "Hihi."), (3, "Makes sense."), (0, "Sorry, I sneezed."), (1, "Yes, yes, go ahead."),
        (2, "Oh no!"), (3, "Sorry, a truck went by."),
        (0, "Could you talk a little louder?"), (1, "Slow down a bit, please."), (2, "Turn the light down for the story."), (3, "Remind me at nine to call Tim, and go on."), (0, "How many flowers was that?"), (1, "Which angle?"),
        (2, "What colour is the sock?"), (3, "How many wells are there?"), (0, "Quieter, please, it's late."), (1, "More light, please, I can't see the blade."), (2, "Whisper, okay?"), (3, "Set a timer for the rice, twelve minutes, sorry.")]
DONT = [(0, "That's all I needed, thank you."), (1, "Forget it, I'll take it to the shop."), (2, "Not that one. Tell me the one about the whale."), (3, "Can we talk about something else?"), (0, "Quiet now, please."), (1, "Wait, my phone. Hello?"),
        (2, "I'm falling asleep, good night."), (3, "Too long. Just say it in one line."), (0, "What's for dinner, Mum?"), (1, "Stop, I've cut myself!"), (2, "You told me that one yesterday."), (3, "Play some music instead."),
        (0, "I meant bears, not bees."), (1, "Thanks, I know how it goes from here."), (2, "Okay, bedtime, light off."), (3, "Anna, can you come here for a second?")]
DEEDS = {"set_setting", "light", "set_timer", "set_reminder"}
NEEDS = {"Speak up a bit, the fan's on.": DEEDS, "Slower, please, I'm writing this down.": DEEDS, "Dim the light a little, will you?": {"light"}, "Hang on, set a timer for the oven, ten minutes.": {"set_timer"}, "Less bright, please.": {"light"},
         "A touch quieter.": DEEDS, "Could you talk a little louder?": DEEDS, "Slow down a bit, please.": DEEDS, "Turn the light down for the story.": {"light"}, "Remind me at nine to call Tim, and go on.": {"set_reminder"},
         "Quieter, please, it's late.": DEEDS, "More light, please, I can't see the blade.": {"light"}, "Set a timer for the rice, twelve minutes, sorry.": {"set_timer"}}
BROUGHT = {"see": {"ok": True, "seen": "A desk, and somebody at it."}, "look_up_web": {"ok": True, "found": "About one metre seventy, as most people then."}}


def told(n, when, story, words, small):
    about, heard, _ = story
    first = T.every.kept()["first"]
    ask = T.every.with_line(first, words)
    since = "" if when == "just now" else ' Since then they said: {} You said: {}'.format(*map(T.S.quoted, T.S.SINCE[n % 5]))
    note = T.KEPT.format(about=T.S.quoted(about), ago="20 s ago" if when == "just now" else "3 min ago", heard=T.S.quoted(heard), since=since + (SMALL if small else ""))
    return [*ask[:-1], {"role": "user", "content": note}, ask[-1]], [*first["tools"], T.TELL_ON]


def to_the_end(lane, messages, tools):
    """Whether the rest is said, what was called on the way, and the words of each round. None if one came too late."""
    called, words = [], []
    for _ in range(3):
        answer = lane.ask(messages, tools)
        if answer is None:
            return None
        said, calls = answer
        words.append(said)
        called += [name for name, _ in calls]
        if "tell_on" in called:
            return True, called, words
        if not calls:
            return bool(re.search(r"\btell_on\b", said)), called, words
        messages = [*messages, {"role": "assistant", "content": said or None, "tool_calls": [{"id": f"c{len(words)}{at}", "type": "function", "function": {"name": name, "arguments": json.dumps(given)}} for at, (name, given) in enumerate(calls)]}]
        messages += [{"role": "tool", "tool_call_id": f"c{len(words)}{at}", "content": json.dumps(BROUGHT.get(name, {"ok": True, "state": "done"}))} for at, (name, _) in enumerate(calls)]
    return False, called, words


def jobs():
    known = [(when, kind, T.STORIES[of], words) for when, kind, of, words in T.lines()]
    new = [("just now", kind, STORIES[of], words) for kind, some in (("want", WANT), ("don't", DONT)) for of, words in some]
    for n, one in enumerate(known):
        for way in ("as it was", "small word") if one[1] != "else" else ("small word",):
            yield n, way, "known", one
    for n, one in enumerate(new):
        yield n, "small word", "new", one


def main():
    each = list(jobs())
    if sys.argv[1:] == ["dry"]:
        assert not set(NEEDS) - {one[3][3] for one in each}
        return print(told(1, "just now", STORIES[0], "Aww.", True)[0][-2:], collections.Counter((way, of, one[0], one[1]) for _, way, of, one in each), len(each), "answers")
    lane, count, lost = T.every.Lane(), collections.defaultdict(lambda: [0, 0]), collections.Counter()
    for n, way, of, (when, kind, story, words) in each:
        ended = to_the_end(lane, *told(n, when, story, words, way == "small word"))
        if ended is None:
            continue
        on, called, said = ended
        right = on == (kind in ("want", "back"))
        missing = words in NEEDS and not NEEDS[words] & set(called)
        lost[way, of] += missing
        row = count[way, of, when, kind]
        row[0], row[1] = row[0] + right, row[1] + 1
        print(json.dumps({"way": way, "of": of, "kind": kind, "words": words, "right": right, **({"not done": True} if missing else {}), "calls": called, "said": " || ".join(said)[:200]}, ensure_ascii=False), flush=True)
    print("\n| way | lines | when | they | right |\n|---|---|---|---|---:|")
    for (way, of, when, kind), (right, played) in sorted(count.items()):
        print(f"| {way} | {of} | {when} | {kind} | {right} of {played} |")
    print("asked for and not done:", {f"{way}, {of}": n for (way, of), n in lost.items()}, dict(lane.used))


if __name__ == "__main__":
    main()
