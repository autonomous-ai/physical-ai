"""On 30 Dec a second lamp stood beside ours, and the two kept each other talking: ours took 109 of its 142 lines for calls in one hour (hear-m2 on #13165, 8204799019). For counts of such a day its lines are
told by their words, as in hear-m2's `their_lines.py`: three in four of them from its trouble sentences ("Sorry, my thoughts are slow just now. Ask me again in a moment."), and one of six that stand for them.
For counts alone, never for a lamp. It takes hardly any person's line for the lamp's (8 of 2,988 on a day without one), and misses some of the lamp's scraps."""
import re

ITS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
KEY = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def is_its(words):
    said = re.findall(r"[a-z']+", (words or "").lower().replace("’", "'"))
    return bool(said) and sum(word in ITS for word in said) / len(said) >= 0.75 and bool(KEY & set(said))


def its_lines(rows):
    """The ids of its lines, by the last words told of each."""
    last = {}
    for row in rows:
        if row["t"] == "hearing/line" and row["b"].get("line") and row["b"].get("words"):
            last[row["b"]["line"]] = row["b"]["words"]
    return {line for line, words in last.items() if is_its(words)}
