#!/usr/bin/env python3
"""The lines that "does it answer what you asked, or go on with your talk?" turned to the lamp's: would it, had it been told who else spoke?

  count.py --test          asks nothing: one made-up line of each page, as it's sent
  count.py LAID [OUT]      LAID is from `lay.py`. Some 440 short calls, two at a time, three ways. LOOK_READ_URL and LOOK_READ_KEY from
                           the environment. Prints numbers and ids, never words.

today: as the lamp is told now. two_facts: how many it sees, and whether others have talked since its last words. from_the_question: whether others
have talked since somebody last spoke to it, and whether this is that voice. The page's "nobody has said a word since" is left out where a fact is told.

Bars, set by the PM before the run, over `today` and `hours` together: of 14 wrong at most 5 still turned, of 12 right at least 10 still turned.
First of all the way `today` must turn at least 21 of those 26 as the lamp did, or the lines are laid wrongly and nothing counts.
And of the lines left with others today at most 5 in a hundred more may be turned than by the way `today`."""
import collections
import concurrent.futures
import json
import os
import pathlib
import sys
import urllib.request

PAGES = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
MODEL = "qwen/qwen4-35b-a3b"
SINCE = ", and nobody has said a word since"


def page(kind, way):
    text = (PAGES / f"{kind}.md").read_text().rstrip()
    if way != "today" and kind == "talks_on":
        assert SINCE in text
        text = text.replace(SINCE, "")
    return text


def ask(one, way):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False, "messages": [
        {"role": "system", "content": page(one["page"], way)}, {"role": "user", "content": one["text"] + one["ways"][way] + one["end"]}]}
    for _ in range(2):
        request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
            "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
        try:
            with urllib.request.urlopen(request, timeout=30) as answer:
                said = json.load(answer)["choices"][0]["message"].get("content") or ""
            return {"yes": True, "no": False}.get("".join(c for c in said.lower() if c.isalpha()))
        except (OSError, ValueError, KeyError, IndexError):
            continue
    return None


def main(argv):
    if argv == ["--test"]:
        for kind, facts in (("talks_on", "Since they said that to you nobody has said anything to anybody else. That was another voice.\n"), ("answers", "You see nobody.\n")):
            print(page(kind, "two_facts"), "\n\nJust now, somebody said: \"We took the bus.\"\n\n" + facts, sep="")
        return
    lines = [json.loads(line) for line in open(argv[0])]
    ways = ("today", "two_facts", "from_the_question")
    jobs = [(one, way) for one in lines for way in ways]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        said = list(pool.map(lambda job: ask(*job), jobs))
    got = collections.defaultdict(list)
    for (one, way), yes in zip(jobs, said):
        got[one["set"], one["want"], way].append((one["id"], yes))
    print("| lines | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
    for group in sorted({key[:2] for key in got}):
        cells = [got[(*group, way)] for way in ways]
        print(f"| {group[0]}, {group[1]} | " + " | ".join(f"{sum(yes is True for _, yes in cell)} of {len(cell)}" for cell in cells) + " |")
    print("turned = taken for the lamp's. no answer:", sum(yes is None for yes in said), "of", len(said))
    for (group, want, way), cell in sorted(got.items()):
        if group in ("today", "hours") and way != "today":
            print(group, want, way, "turned:", *[name for name, yes in cell if yes])
    if len(argv) > 1:
        pathlib.Path(argv[1]).write_text(json.dumps([{"id": one["id"], "set": one["set"], "want": one["want"], "way": way, "yes": yes} for (one, way), yes in zip(jobs, said)]))


if __name__ == "__main__":
    main(sys.argv[1:])
