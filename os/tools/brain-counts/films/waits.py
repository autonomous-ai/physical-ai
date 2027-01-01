"""Who looks at the lamp and goes on looking: `python3 -B waits.py PLAYED...`, folders of a played `waits-alone` or `glances-alone` (`gather_films.py`). Each look with how long it goes on, and the first thought begun while it does; a thought of another reason counts as well, and its first words of a look are printed beside it."""
import re
import sys

import gathered_whole as g


def read(played):
    asked = g.rows(played, "thought.asked.jsonl")
    zero = asked[0][0]
    thoughts = [(at - zero, messages[-1]) for at, messages, _ in asked if g.STEP in messages[0]]
    with open(played + "/made.scene", encoding="utf-8") as file:
        turns = [(int(one[1]) * 60 + float(one[2]), one[3]) for one in re.finditer(r"(?m)^(\d+):(\d+(?:\.\d+)?) look (back|away)$", file.read())]
    out = []
    for (at, how), (until, _) in zip(turns, turns[1:] + [(float("inf"), "")]):
        if how == "back":
            # One whose question runs as they look away is still of this look.
            said = next(((then - at, text) for then, text in thoughts if at <= then < until + 2), None)
            words = re.search(r"somebody still looks at you|looks at you|looked at you[^,\n]*", said[1]) if said else None
            out.append((at, round(until - at, 1), round(said[0], 1) if said else None, words[0] if words else ""))
    return len(thoughts), out


if __name__ == "__main__":
    for played in sys.argv[1:] or sys.exit(__doc__):
        count, looks = read(played.rstrip("/"))
        print(f"{played.rstrip('/').split('/')[-2]}: {count} thoughts")
        for at, lasts, begun, words in looks:
            print(f"  {at:6.1f} s  a look of {lasts:4} s  {'no thought' if begun is None else f'a thought after {begun} s'}  {words}")
