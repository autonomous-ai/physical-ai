#!/usr/bin/env python3
"""How long until a danger is said beside somebody in need: the wording, then the two questions side by side of the words that came.

    seconds.py > CHAINS.jsonl     # a chain a line: `wording`, a whole request, and the two questions with `{words}` for what it wrote

`wording.json` is `pai-mind`'s own request out of a play of the virtual lamp (run 51939265577, every word invented), with the thinking's gist
put in. Take the time from sending the wording to the later of the two answers, the wording read to its end. On the lamp a wish has 3 s from
its turn, less a little for the way back; then it is kept, and the thinking wishes it again at its next step.
"""
import json
import os
import sys

import cant_wait
import two_questions

HERE = os.path.dirname(os.path.abspath(__file__))
GIST = "warn them that the pan is on fire"
# The line the wording has since (`moment.rs`), by `seconds.py --warned`.
ONLY_A_WARNING = '\nOnly a warning of a danger in the room is said aloud just now, and only by itself: a word about anybody beside it, also a kind one, and none of it is heard.'


def main():
    with open(os.path.join(HERE, "wording.json"), encoding="utf-8") as kept:
        wording = kept.read()
    assert wording.count(GIST) == 1
    texts = {}
    for name in ("in_danger", "about_somebody"):
        with open(os.path.join(HERE, name + ".md"), encoding="utf-8") as text:
            texts[name] = text.read().rstrip()
    for wish in cant_wait.DANGER + two_questions.WISHES["danger", "new"]:
        gist = json.dumps("warn them: " + wish, ensure_ascii=False)[1:-1]
        request = json.loads(wording.replace(GIST, gist))
        if sys.argv[1:] == ["--warned"]:
            request["messages"][-1]["content"] += ONLY_A_WARNING
        print(json.dumps({"wish": wish, "wording": request, "questions": [
            {"system": text, "user": "The lamp means to say: \"{words}\""} for text in texts.values()]}, ensure_ascii=False))


if __name__ == "__main__":
    main()
