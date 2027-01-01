"""How soon a thought is told of what somebody does in front of the lamp: `python3 -B reacts.py PLAYED...`, folders of a played `reacts-alone` (`gather_films.py`).

"At once" is the PM's list (8272698879 on #13392, 1 January 2027): would somebody in the room find it odd if the answer came minutes later? A thing that's only told is not lost, and still too late for an answer."""
import json
import re
import sys

import gathered_whole as g

# The word of the scene, how a thought is told of it, and whether it's to begin one.
ACTS = (("does celebrate", r"celebrat|cheer", True), ("does yawn", r"yawn", True), ("does stretch", r"stretch", True), ("music", r'"music_playing_s"|"music_stopped_ms_ago"|\bmusic (was|has|had|played|began|stopped)|: music\b', True), ("does drink", r"last saw them[^.]*\bdrink|drank", False),
        ("does eat", r"last saw them[^.]*\beat\b|\bate\b", False), ("laugh", r"laugh", True), ("leave", r"ago: left\b|somebody (who was here )?has left|\"someone\":false", True))


def read(played):
    asked = g.rows(played, "thought.asked.jsonl")
    zero = asked[0][0]
    thoughts = [(at - zero, messages[-1]) for at, messages, _ in asked if g.STEP in messages[0]]
    with open(played + "/made.scene", encoding="utf-8") as file:
        scene = [(int(one[1]) * 60 + float(one[2]), one[3]) for one in re.finditer(r"(?m)^(\d+):(\d+(?:\.\d+)?) (.+)$", file.read())]
    out = []
    for act, words, at_once in ACTS:
        for at in (at for at, word in scene if word == act or word.startswith(act + " ")):
            # A second song isn't told of by what stands there of the first.
            again = next((then for then, word in scene if then > at and word.startswith(act + " ")), float("inf"))
            told = next((then - at for then, text in thoughts if at - 0.3 <= then and (act != "music" or then < again) and re.search(words, text)), None)
            if act == "music":
                # Minutes are whole ones, and the world dates a song a second or two behind its first sound.
                # Or later, at its own minute: "- 4 min ago: music played here for 50 s, and is over".
                later = [then - at for then, text in thoughts for n, of in re.findall(r"- (\d+) (s|min) ago: music played", text) if then >= at and 0 <= then - at - int(n) * (60 if of == "min" else 1) < (65 if of == "min" else 15)]
                told = told if told is not None else later[0] if later else None
                at_once = f"told as over {len(later)} times"
            out.append((at, act, at_once, None if told is None else round(max(0.0, told), 1)))
    return len(thoughts), sorted(out)


if __name__ == "__main__":
    for played in sys.argv[1:] or sys.exit(__doc__):
        count, rows = read(played.rstrip("/"))
        print(f"{played.rstrip('/').split('/')[-2]}: {count} thoughts")
        for at, act, at_once, told in rows:
            print(f"  {at:6.1f} s  {act:15} {at_once if isinstance(at_once, str) else 'at once' if at_once else 'may wait':9} told {'NEVER' if told is None else f'after {told} s'}")
