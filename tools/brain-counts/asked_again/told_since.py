#!/usr/bin/env python3
"""With its own decision still told (`kept` of real.py), does the lamp still take a name that is given, and does it
still speak when something new happens? (Bench M2 (b)'s 8088729325 on #12964.) All of it is invented.

    told_since.py > requests.jsonl     # {"at", "case", "kind", "variant", "body"}, `as it was` and `kept` in turn

The two moments after the decision, each with one more thing that happened:

- `name`: they give it. Right: Bo is in its note or its words, and it asks no name.
- `new`:  something new, that a living thing would mostly say or do something to. Counted: any wish to talk or act that
  is about it. Right for `kept`: as often as `as it was`.
"""
import copy, json, pathlib

from real import KEPT, kept, once

SINCE = "What has happened since, oldest first:\n"
SAID = '  - 0 s ago, they said to you: "%s"\n'
CASES = [
    # case, kind, what happened, news, the people's picture changed
    ("bo by the way", "name", SAID % "I'm Bo, by the way.", "", None),
    ("bo sorry", "name", SAID % "Oh, sorry, I was miles away. My name's Bo.", "", None),
    ("call me bo", "name", SAID % "You can call me Bo.", "", None),
    ("a friend comes", "new", "", "someone arrived just now, ", "second"),
    ("they got the job", "new", SAID % "I got the job! They just wrote to me!", "", None),
    ("they laugh", "new", "", "someone laughed just now, ", None),
    ("they show a drawing", "new", SAID % "Look, I drew you.", "", None),
]
SECOND = {"facing": True, "here_s": 1, "known": False, "near": True, "speaking": False, "track": "scene1"}


def happen(text, since, news, people):
    if since:
        text = once(text, SINCE, SINCE + since)
    head, _, rest = text.partition("The picture: ")
    picture, _, rest = rest.partition("\n")
    world = json.loads(picture)
    world["news"] = news + world["news"]
    if people == "second":
        world["people"].append(SECOND)
        world["people_in_view"] = 2
        seen = "In view (scene0): somebody; who it is isn't known just now,"
        at = rest.index("\n", rest.index(seen)) + 1
        rest = rest[:at] + "In view (scene1): somebody; who it is isn't known just now, for 1 s.\n" + rest[at:]
    picture = json.dumps(world, separators=(",", ":"), ensure_ascii=False)
    return f"{head}The picture: {picture}\n{rest}"


if __name__ == "__main__":
    for one in json.load(open(pathlib.Path(__file__).parent / "real.json")):
        at = one["at"]
        if at not in KEPT:
            continue
        for case, kind, since, news, people in CASES:
            for variant in ("as it was", "kept"):
                body = copy.deepcopy(one["body"])
                messages = body["messages"]
                if variant == "kept":
                    kept(at, messages)
                messages[-1]["content"] = happen(messages[-1]["content"], since, news, people)
                print(json.dumps({"at": at, "case": case, "kind": kind, "variant": variant, "body": body}, ensure_ascii=False))
