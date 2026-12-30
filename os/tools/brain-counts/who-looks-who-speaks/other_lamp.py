"""For the counts of a day with a second lamp in the room, never for the lamp: which lines are that lamp's. The rule is hear-m2's (`their_lines.py`, 8204799019 on #13165), taken as it is: three in four of a line's words come from its trouble
sentences, and one of six that carry them is there. It called 8 of 2,988 lines of a day among people the other lamp's, and misses some that are."""
import re

FROM = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
ONE_OF = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def its(words):
    said = re.findall(r"[a-z']+", (words or "").lower())
    return bool(said) and sum(word in FROM for word in said) / len(said) >= 0.75 and bool(ONE_OF & set(said))


def lines(rows, topic):
    """The names of its lines, by the words each ended with."""
    ended = {body["line"]: body["words"] for _, what, body in rows if what == topic and body and body.get("final") and body.get("words")}
    return {name for name, words in ended.items() if its(words)}


def without(rows, topic):
    """The record without what was heard of it. All else stays, the lamp's own answers to it too."""
    theirs = lines(rows, topic)
    return [row for row in rows if not (row[1] == topic and row[2] and row[2].get("line") in theirs)]
