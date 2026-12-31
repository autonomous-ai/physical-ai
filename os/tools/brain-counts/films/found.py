"""How soon a thought is told of somebody whom a look found: `python3 -B found.py PLAYED...`, folders of a played `found-alone` (`gather_films.py`)."""
import json
import pathlib
import re
import sys

import gathered_whole as g

WHO = re.compile(r"(?m)^who: (came|left), somebody in a (\w+)")


def read(played):
    played = pathlib.Path(played)
    asked = g.rows(played, "thought.asked.jsonl")
    zero = asked[0][0]
    turns = json.loads((played / "made.thought.json").read_text(encoding="utf-8"))["turns"]
    seen = {}
    for at, _, n in asked:
        if n < len(turns) and (found := WHO.search(turns[n].get("say") or "")):
            seen.setdefault((found[1], found[2]), []).append(at + turns[n]["first_ms"] / 1000 - zero)
    thoughts = [(at - zero, messages[-1]) for at, messages, _ in asked if g.STEP in messages[0]]
    out = []
    for (how, who), times in seen.items():
        # Its own line of what happened, not the page of the day.
        told = [at for at, last in thoughts if at >= times[0] and g.has(who, last)]
        out.append((round(times[0], 1), how, who, len(times), round(told[0] - times[-1], 1) if told else None, len(told)))
    return len(thoughts), out


if __name__ == "__main__":
    for played in sys.argv[1:] or sys.exit(__doc__):
        count, rows = read(played)
        print(f"{played.rstrip('/').split('/')[-2]}: {count} thoughts")
        for at, how, who, looks, late, times in rows:
            print(f"  {at:6.1f} s  {how}, {who:9} seen in {looks} looks, a thought is told {'NEVER' if late is None else f'{late} s behind the last of them'}, in {times} thoughts")
