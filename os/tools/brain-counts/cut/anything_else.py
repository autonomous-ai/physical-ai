#!/usr/bin/env python3
"""Whether a line over a cut answer asks the lamp for anything beside the rest of it: a yes or no of its own.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] [RUNS=1] python3 -B anything_else.py [ONE_TELLER.txt]

The PM's third form (27 Dec, 10:26), beside those of `one_teller.py`: two questions side by side. Do they want the rest?
Do they ask for anything else? Yes and no: the rest alone, and the talk isn't asked at all. Yes and yes: the talk, told
that the rest follows, without its words. This asks the second one of the same seventy lines, one call each. Given what
`one_teller.py` printed on the same day, it puts the two together, with that file's form "first" where the talk is asked.
Then only the lines are asked where the first question said yes: elsewhere this one's answer changes nothing.
"Lost" is a line that asks for something and gets the rest alone. Every answer is printed, to be read.
"""

import json
import os
import re
import sys

import one_teller
import rest

QUESTION = """A small robot, a desk lamp that talks, lives with a person. It was cut off in the middle of an answer.

They had said: {about}
They heard: {heard}
They have not heard yet: {unheard}
Somebody says now: {words}

The robot is about to go on with what they haven't heard yet, word for word as it stands above. Before it goes on: is there anything for it to change, do or answer first?
Yes, if they want something of it, also how it speaks as it goes on, or ask something. No, if they only show that they are listening, laugh, make a sound, or want it to go on as it was.
Your whole answer is one word: yes or no."""
ASKS = rest.ASKS | {"new question", "new wish", "wants quiet", "in another language", "in other words", "only how it sounds"}
# Said to somebody else, or that they have had enough: nothing is right or wrong here, as the first question says no.
OPEN = {"enough", "somebody else", "yes to something else"}


def main():
    first = {}
    if len(sys.argv) > 1:
        with open(sys.argv[1], encoding="utf-8") as printed:
            first = {(row["run"], row["id"]): row for row in map(json.loads, (line for line in printed if line.startswith("{")))}
    rest.QUESTION = QUESTION

    def play(one, row):
        body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": rest.question(one)}]}
        row["question"] = (rest.ask(body, "THINKS", '{"reasoning_effort": "low"}').get("content") or "").strip()
        word = re.search(r"\w+", row["question"])
        row["more"] = bool(word) and word.group(0).lower() == "yes"
        beside = first.get((row["run"], one["id"]), {})
        if "yes" in beside:
            row["then"] = "the talk" if not beside["yes"] else "the talk, then the rest" if row["more"] else "the rest alone"
            row["twice"] = row["then"] == "the talk, then the rest" and beside["first"]["told"]

    lines = [one for one in one_teller.LINES if first.get((0, one["id"]), {}).get("yes", True)]
    rows = rest.play_all(lines, play)
    print("\n| | played | asks for more | right | the rest alone | lost | the talk, then the rest | twice | failed |")
    print("|---|" + "---:|" * 8)
    for kind in [*dict.fromkeys(row["kind"] for row in rows), None]:
        some = [row for row in rows if kind in (None, row["kind"])]
        played = [row for row in some if "failed" not in row]
        count = lambda is_it: sum(bool(is_it(row)) for row in played)
        alone = lambda row: row.get("then") == "the rest alone"
        cells = [len(played), count(lambda row: row["more"]),
                 count(lambda row: row["kind"] in OPEN or row["more"] == (row["kind"] in ASKS)), count(alone),
                 count(lambda row: alone(row) and row["kind"] in ASKS),
                 count(lambda row: row.get("then") == "the talk, then the rest"), count(lambda row: row.get("twice")),
                 len(some) - len(played)]
        print(f"| {kind or '**all**'} | " + " | ".join(map(str, cells)) + " |")
    used = rest.USED
    print(f"\nUsed: {used['calls']} calls, {used['new']} tokens in that were new and {used['known']} known from before, {used['out']} out.")


if __name__ == "__main__":
    main()
