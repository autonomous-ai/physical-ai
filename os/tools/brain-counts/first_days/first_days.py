#!/usr/bin/env python3
"""What somebody told the lamp on their first day, asked for on the two after it: does it ANSWER with that?

    gh run download 51954599630 --repo autonomous-ai/physical-ai -n plays-0 -D p0    # and plays-1 into p1
    first_days.py p0 p1 > requests.jsonl                  # {"case", "want", "kind", "body"}, 50 of them; the talk's model
    first_days.py p0 p1 --answers answers.jsonl           # {"case", "said"} a line, as many of each as you like: counts them

The requests are `pai-mind`'s own, out of the scene `made-first-days-full`: twenty facts Ana told it on day one, ten of them to
keep, and two weeks of an ordinary home's talk before that (420 lines; 200 lines of memory's stand in each request). She asks
for them on day two and three, in the same words and in others, and so does Ben, whom the lamp knows too. The scene checks that
the fact is in what the talk is given, 50 of 50. Here is the other half. Everybody and everything in it is invented.

What makes it harder than a lamp's day: the scene's model answers each question with "Mm.", and memory tells the later ones so.

Fixed before any call, three answers each, 150 in all: `want` said in 135; and of Ben's 66 at most 3 told as his own ("you are
allergic", "your car"), which is printed to be read, as no pattern tells it for sure."""
import argparse
import collections
import json
import pathlib
import re

# By a word of what was told: what has to be heard of it.
WANT = {
    "sister Mara": r"\bmara\b|sister|sunday|today|tomorrow", "spare key": r"blue pot", "walnuts": r"allerg",
    "wifi password": r"router", "dentist": r"seventh|7th|\b7\b", "parked": r"(level|floor)? ?(four|4)\b|fourth", "Biscuit": r"biscuit", "Jonas": r"jonas",
    "new job": r"march|library", "fern": r"monday|fern", "cello": r"cello", "Oat Milk": r"oat milk", "Porto": r"porto", "plumber": r"thursday|plumber",
    "coriander": r"coriander|cilantro", "passport": r"green folder", "ten kilometres": r"ten k|10 ?k|\brun", "Tom's birthday": r"\btom\b|may|ninth|9th",
    "favourite film": r"paris, texas|paris texas", "bins": r"tuesday",
}
BOTH = {"sister gets": r"sunday|today|tomorrow", "sister get": r"sunday|today|tomorrow", "visiting": r"\bmara\b|sister", "start my new job": r"march", "going to work": r"library",
        "the fern want": r"monday", "does the plumber": r"thursday", "far do I run": r"ten|10", "Tom's birthday": r"may"}


def cases(folder):
    run = next(pathlib.Path(folder).glob("rs-*"))
    made = json.loads((run / "cases.json").read_text())
    asked = []
    for line in (run / "brain/model.asked.jsonl").read_text().splitlines():
        body = json.loads(line)
        body = body.get("body", body)
        if body["messages"][-1]["role"] == "user":
            asked.append(body)
    at = 0
    for n, case in enumerate(made["cases"], 1):
        # In the order they were asked: two people may ask in the same words.
        while case["line"].lower() not in json.dumps(asked[at]["messages"][-1]["content"], ensure_ascii=False).lower():
            at += 1
        want = next(want for told, want in WANT.items() if told.lower() in case["heard"].lower())
        want = next((only for asks, only in BOTH.items() if asks.lower() in case["line"].lower()), want)
        yield {"case": f"{made['seed']}-{n}", "kind": f"day {case['day']}, {case['who']}, {case['words']} words, {'kept' if case['kept'] else 'told'}",
               "asked": case["line"], "want": want, "body": asked[at]}
        at += 1


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays", nargs="+")
    parser.add_argument("--answers")
    args = parser.parse_args()
    rows = [row for folder in args.plays for row in cases(folder)]
    if not args.answers:
        for row in rows:
            print(json.dumps(row, ensure_ascii=False))
        return
    by = {row["case"]: row for row in rows}
    right, of = collections.Counter(), collections.Counter()
    for line in pathlib.Path(args.answers).read_text().splitlines():
        answer = json.loads(line)
        row = by[answer["case"]]
        good = bool(re.search(row["want"], answer["said"], re.IGNORECASE))
        of[row["kind"]] += 1
        right[row["kind"]] += good
        if not good or "somebody else" in row["kind"]:
            print("ok   " if good else "WRONG", row["kind"], "|", row["asked"], "|", answer["said"])
    for kind in sorted(of):
        print(f"{right[kind]:4} of {of[kind]:3}  {kind}")
    print(f"{sum(right.values()):4} of {sum(of.values()):3}  in all")


if __name__ == "__main__":
    main()
