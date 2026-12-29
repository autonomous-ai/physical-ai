#!/usr/bin/env python3
"""Did the lamp's own talk pick the skill? A list of lines played to a lamp, held against that lamp's record. No model, no lamp.

    python3 -B picked.py PLAN.json RUN...

PLAN is a list as it is played (`id`, `kind` = the skill, `say`); RUN a folder of a record, one `<topic>.jsonl` each. For each line of PLAN, in order: how alike
its words came in (1.00: as said; a wrong word there says nothing of the talk), whether it was taken as for the lamp, what `mind/decision` names for it, and
whether that is the skill of its row. "handed over" is a job for `pai-tasks`: the decision doesn't name its skill, `tasks/progress` does. Prints the ids and names
of PLAN and closed codes, none of what was heard. Lines of the record that aren't in PLAN are counted alone."""
import base64
import collections
import difflib
import gzip
import json
import os
import re
import sys


def rows(run, topic):
    for end, way in ((".jsonl", open), (".jsonl.gz", gzip.open)):
        path = os.path.join(run, topic + end)
        if os.path.exists(path):
            for text in way(path, "rt"):
                one = json.loads(text)
                if "payload_b64" in one:
                    yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))


def bare(words):
    return re.sub(r"[^\w ]", "", words.lower()).split()


def alike(one, other):
    return difflib.SequenceMatcher(None, bare(one), bare(other)).ratio()


def lines(run):
    """The final words of each line in order, and of those for the lamp what the talk did in the end."""
    heard, did, said = {}, {}, collections.defaultdict(bool)
    for at, body in rows(run, "hearing_line"):
        if body.get("final") and body.get("words"):
            heard[body["line"]] = (at, body["words"])
    for _, body in rows(run, "mind_decision"):
        if body["cause"] == "line":
            for line in [body["cause_id"], *body.get("also", [])]:
                did[line] = body
    return sorted((at, line, words, did.get(line)) for line, (at, words) in heard.items())


def named(body):
    return [":".join(part for part in (act["actor"], act["verb"], act.get("setting")) if part) + ("(looked back)" if act.get("looked_back") else "") for act in body["acts"]]


def main():
    plan = [(one["id"], one.get("kind", ""), said[1] if isinstance(said, list) else said) for one in json.load(open(sys.argv[1])) for said in ([one["say"]] if isinstance(one["say"], str) else one["say"])]
    there = [one for run in sys.argv[2:] for one in lines(run)]
    used, marks, whole_heard = set(), collections.Counter(), collections.Counter()
    for name, kind, say in plan:
        best = max((one for one in there if one[1] not in used), key=lambda one: alike(say, one[2]), default=None)
        if best is None or alike(say, best[2]) < 0.6:
            mark, what, like = "not heard", "", 0.0
        else:
            used.add(best[1])
            body, like = best[3], alike(say, best[2])
            if body is None:
                mark, what = "not for it", ""
            else:
                acts = named(body)
                whole = any(re.match(rf"(skills|tasks):run:{re.escape(kind)}\b", act) for act in acts)
                other = [act for act in acts if not act.startswith("body:")]
                job = any(act.startswith("tasks:run") for act in acts)
                mark = "picked" if whole else "handed over" if job else "something else" if other else "words alone" if body["said"] else "nothing"
                what = ", ".join(acts) + (f" quiet:{body['quiet']}" if body.get("quiet") else "")
        marks[mark] += 1
        whole_heard[mark] += like >= 0.9
        print(f"{name} | {kind} | heard {like:.2f} | {mark} | {what}")
    print(dict(marks), "of", len(plan), "| heard at 0.90 or better alone:", {mark: many for mark, many in whole_heard.items() if many}, "| other lines for the lamp in the record:", sum(one[3] is not None and one[1] not in used for one in there))


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    main()
