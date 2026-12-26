"""#12992, 8103467154 and 8103570439. Paired rooms, invented lines.

Same six questions across all rooms. The separate 'other' row uses six
unambiguous requests to a person. Name scores follow the published order;
the association of 5 and 6 with the two corrected readings is provisional.
Defaults to offline. --run makes 60 requests in series per pair of judges.
"""
import argparse
import json
from pathlib import Path
import runpy

facts = runpy.run_path(str(Path(__file__).with_name("name-facts.py")))
base = facts["base"]
LINES = ["Hey, mom. How's the weather today?", "Hey, mom. What time is it?",
         "Hey, man. How long do eggs take?", "Hey, man. What's the capital of Peru?",
         "Are you away?", "Lynn, what day is it tomorrow?"]
OTHER = ["Hey, mom, have you seen my keys?", "Hey, mom, did you bring your coat?",
         "Hey, man, are you driving tonight?", "Hey, man, did you get my message?",
         "Are you away this weekend, Dad?", "Lynn, can I borrow your car?"]
ROOM = {
    "alone": "In view: one person.\nThe one who spoke was facing you before they spoke too.\n",
    "pair": "In view: two people.\nThe one who spoke is turned away from you.\n",
    "unseen": "In view: nobody.\n",
}


def told(who, words, score, offset):
    q = facts["question"]("often", words, score, offset)
    if who != "unseen":
        q = q.replace("Just now, somebody said:", "Just now, voice A said:")
    return ROOM[who] + q


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--lines", type=Path, help="six public synthetic reader outputs")
    parser.add_argument("--offsets", type=int, nargs=6, default=[0] * 6)
    args = parser.parse_args()
    lines = json.loads(args.lines.read_text()) if args.lines else LINES
    if len(lines) != 6 or any(not isinstance(w, str) or not w.strip() for w in lines):
        parser.error("six nonempty lines required")
    for kind in ("for_me", "for_me_yours"):
        system = (base["MIND"] / (kind + ".md")).read_text().rstrip()
        for label, room, readings, sound in [
            ("alone", "alone", lines, True), ("pair", "pair", lines, True),
            ("unseen", "unseen", lines, True), ("other", "pair", OTHER, True),
            ("other-no-name", "pair", OTHER, False),
        ]:
            answers = []
            for w, s, ms in zip(readings, base["SCORES"], args.offsets):
                text = told(room, w, s if sound else None, ms)
                answers.append(base["ask"](system, text) if args.run else text)
            print(kind, label, answers.count("lamp"), answers, flush=True)


if __name__ == "__main__":
    main()
