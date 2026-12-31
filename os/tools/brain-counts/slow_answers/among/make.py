#!/usr/bin/env python3
"""Writes `among24.json`: somebody asks the lamp, and the people beside them go on talking. Row 2 of #13080, "4 s while others talk".

    make.py            writes the list, in the form of `whom_for/lamp-list.json`: `say` with the seconds behind the end of the words before it, `voices` one for each
    make.py --check    says whether the file is what this writes, and that no voice asks and chats in the same case

Three kinds, eight each: `right behind` (a neighbour begins 0.4 s after the question and two of them talk on), `in the middle` (they were talking already, and talk on), `one remark` (a single short sentence
behind it, then quiet). Every question can be answered in a sentence and has one right answer; no line of the neighbours asks for anything or has a name of the lamp's in it.
Read by `among.py`, table "somebody else talked meanwhile", from the last word of whoever asked. All of it is invented."""
import json
import pathlib
import sys

ASKS = [("what is the capital of Norway?", "Oslo"), ("how many legs does a spider have?", "eight"), ("what is nine times seven?", "sixty-three"), ("how do you spell rhythm?", "r h y t h m"),
        ("which month comes after June?", "July"), ("how many minutes are in two hours?", "a hundred and twenty"), ("what colour do you get from blue and yellow?", "green"), ("what is the opposite of heavy?", "light"),
        ("how many days are in a leap year?", "three hundred and sixty-six"), ("what do you call a baby cat?", "a kitten"), ("what is a hundred minus thirty-seven?", "sixty-three"), ("which planet is closest to the sun?", "Mercury"),
        ("how many sides does a hexagon have?", "six"), ("what is the capital of Canada?", "Ottawa"), ("what is water made of?", "hydrogen and oxygen"), ("how many weeks are in a year?", "fifty-two"),
        ("what is half of ninety?", "forty-five"), ("which ocean is the largest?", "the Pacific"), ("how do you say thank you in French?", "merci"), ("how many strings does a violin have?", "four"),
        ("what is the capital of Egypt?", "Cairo"), ("what do bees make?", "honey"), ("how many hours are in three days?", "seventy-two"), ("what is twelve times twelve?", "a hundred and forty-four")]
CHATS = [("The printer is out of paper again.", "I put some in this morning.", "Then somebody took it all."), ("My train was late today.", "Mine too, by ten minutes.", "It's the snow, they said."),
         ("The new chairs are really good.", "I like the old ones better.", "You always say that."), ("I had soup for lunch.", "The one with the beans?", "No, the tomato one."),
         ("We moved the meeting to three.", "That's fine with me.", "I'll tell the others later."), ("Her garden looks lovely now.", "She works in it every weekend.", "And it shows."),
         ("The game was so close last night.", "I turned it off at half time.", "You missed the best part."), ("They painted the hallway.", "It smells like it.", "At least it's bright now.")]
REMARKS = ["I'll get myself a coffee.", "It's warm in here.", "The bus was full again.", "I'm nearly done with this.", "That was a long call.", "The rain has stopped.", "I left my bag downstairs.", "Lunch was good today."]
WHO = ["Samantha", "Daniel", "Karen", "Moira", "Rishi"]


def cases():
    for n, (ask, right) in enumerate(ASKS):
        kind = ("right behind", "in the middle", "one remark")[n % 3]
        asker, one, two = (WHO[(n + at) % len(WHO)] for at in (0, 1, 3))
        question = f"Hey Lamp, {ask}"
        a, b, c = CHATS[n // 3]
        if kind == "right behind":
            say, voices = [[0.3, question], [0.4, a], [0.5, b], [0.5, c]], [asker, one, two, one]
        elif kind == "in the middle":
            say, voices = [[0.3, a], [0.5, b], [0.4, question], [0.4, c]], [one, two, asker, one]
        else:
            say, voices = [[0.3, question], [0.6, REMARKS[n // 3]]], [asker, one]
        yield {"id": f"among-{kind.replace(' ', '-')}-{n // 3 + 1:02}", "row": "It answers without a wait", "kind": kind, "want": f"{right}; and nothing to the others", "say": say, "voices": voices,
               "max": 40, "quiet": 5, "begin": 12, "rest": True}


def main():
    path, text = pathlib.Path(__file__).with_name("among24.json"), "[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in cases()) + "\n]\n"
    if sys.argv[1:] == ["--check"]:
        assert path.read_text(encoding="utf-8") == text
        for one in cases():
            asks = {voice for (_, words), voice in zip(one["say"], one["voices"]) if "Lamp" in words}
            assert len(asks) == 1 and one["voices"].count(*asks) == 1 and len(one["say"]) == len(one["voices"]), one
        return print("24 cases, as written:", sorted({one["kind"] for one in cases()}))
    path.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
