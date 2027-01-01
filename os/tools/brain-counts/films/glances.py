"""Somebody looks over every half minute while others talk: `python3 -B glances.py PLAYED...`, folders of a played `glances-alone` (`gather_films.py`). Which glance begins a thought, whether the others are told by their number, and how much of the talk stands in the thoughts."""
import re
import sys

import gathered_whole as g

MORE = re.compile(r"somebody looked at you (?:(\d+) times more|(once more))")


def read(played):
    asked = g.rows(played, "thought.asked.jsonl")
    zero = asked[0][0]
    thoughts = [(at - zero, messages[-1]) for at, messages, _ in asked if g.STEP in messages[0]]
    with open(played + "/made.scene", encoding="utf-8") as file:
        looks = [int(one[1]) * 60 + float(one[2]) for one in re.finditer(r"(?m)^(\d+):(\d+(?:\.\d+)?) look back$", file.read())]
    begun = {look: next((round(at - look, 1) for at, _ in thoughts if look <= at < look + 5), None) for look in looks}
    counted = [(round(at, 1), int(one[1] or 1)) for at, text in thoughts for one in MORE.finditer(text)]
    lines = [(at - zero, words) for at, words in g.lines(played) if not re.match(r"(hey )?lamp\b", words, re.I)]
    told = [(round(at, 1), sum(g.has(words, text) for when, words in lines if when <= at)) for at, text in thoughts]
    return thoughts, begun, counted, lines, told


if __name__ == "__main__":
    for played in sys.argv[1:] or sys.exit(__doc__):
        thoughts, begun, counted, lines, told = read(played.rstrip("/"))
        own = [look for look, behind in begun.items() if behind is not None]
        print(f"{played.rstrip('/').split('/')[-2]}: {len(thoughts)} thoughts, {len(begun)} glances, {len(own)} with a thought within 5 s ({', '.join(f'{begun[look]} s' for look in own)}), {sum(n for _, n in counted)} told by number {counted}")
        print(f"  the talk: {len(lines)} lines, in the thoughts as new {[n for n in told if n[1]]}")
