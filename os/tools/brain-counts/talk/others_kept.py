#!/usr/bin/env python3
"""How often a sentence that wasn't for the lamp, another person's, a radio's or the lamp's by the window, was kept in its list of what
was said, as whose, and came back in one of its answers.

    python3 -I others_kept.py [-v] RUN...      RUN: a list's folder (cases.jsonl, bus.jsonl[.gz]), or a file like noisy12.json
    python3 -I others_kept.py --plan PLAN.json RUN...      with the plan's roles (person, radio, lamp), where the cases don't say them

By the ear alone: what a line says is held against what was played and when. A kept line is `hearing/line`, final, with words: that is
what `world/state`'s `happened` takes. "Came back" is a word of theirs in an answer, five letters or more, which neither whoever asked
the lamp nor the answer before said: a hint to read, so -v prints them. No model, no network, nothing leaves the computer."""

import gzip
import json
import os
import re
import sys
from collections import Counter

STOP = set("about after again their there these those would could should where which while your yours think right going little today".split())


def words(text):
    return [w for w in re.findall(r"[a-z']+", (text or "").lower()) if w]


def marked(text):
    return {w for w in words(text) if len(w) >= 5 and w not in STOP}


def cases_of(run, roles):
    """Each case: its name, what was played (from, to in s, role, words) and the messages (s, topic, body)."""
    if os.path.isfile(run):
        for case in json.load(open(run)):
            yield case["id"], [(s["at_s"], s["to_s"], role(case, s, roles), s["words"]) for s in case["said"]], case["events"], verdicts(
                (topic, b) for _, topic, b in case["events"])
        return
    bus = next(os.path.join(run, n) for n in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(os.path.join(run, n)))
    rows = [json.loads(l) for l in (gzip.open if bus.endswith("gz") else open)(bus, "rt", errors="replace") if '"hearing/line"' in l[:120]
            or '"call/verdict"' in l[:120] or '"voice/line"' in l[:120]]
    for r in rows:
        r.setdefault("k", r.get("t") or r.get("topic"))
    # A line may be judged once the next case has begun: 35 of 38 were missed so (people4, 27 Dec).
    judged = verdicts((r["k"], r["b"]) for r in rows)
    cases = [json.loads(l) for l in open(os.path.join(run, "cases.jsonl")) if l.strip()]
    for n, case in enumerate(cases):
        said = case.get("said") or []
        if not said:
            continue
        begin = min(s["from"] for s in said) - 1500
        after = [min(s["from"] for s in c["said"]) for c in cases[n + 1:n + 2] if c.get("said")]
        end = after[0] - 1500 if after else max(s["to"] for s in said) + 60_000
        yield (case.get("id"), [((s["from"] - begin) / 1000, (s["to"] - begin) / 1000, role(case, s, roles), s["words"]) for s in said],
               [((r["at"] - begin) / 1000, r["k"], r["b"]) for r in rows if begin <= r["at"] < end], judged)


def verdicts(rows):
    """Whom each line was said to, by the last settled word on it."""
    found = {}
    for topic, b in rows:
        if topic == "call/verdict" and b.get("settled") and b.get("line"):
            found[b["line"]] = "to the lamp" if (b.get("called") or {}).get("open") else b.get("said_to") or "not to it"
    return found


def role(case, said, roles):
    known = roles.get((case.get("id"), " ".join(words(said["words"]))))
    silence = str(case.get("want") or "").lower().startswith("silence")
    return known or said.get("role") or ("person" if silence else "lamp")


def of(line, played):
    """Whose words the kept line holds: the played sentences of which it has half the words or more, said by then."""
    have, at = Counter(words(line["words"])), line["at"]
    found = []
    for a, _, who, text in played:
        its = Counter(words(text))
        if a <= at + 0.5 and sum((its & have).values()) * 2 >= sum(its.values()):
            found.append((who, text))
    return found


def main(argv):
    show = "-v" in argv
    argv = [a for a in argv if a != "-v"]
    roles = {}
    if argv and argv[0] == "--plan":
        for case in json.load(open(argv[1])):
            for line in case.get("lines", []):
                its = line.get("role") or ({"phone": "one on the phone"}.get(case.get("kind"), "person") if "nothing is for the lamp" in str(case.get("want")) else None)
                roles[(case["id"], " ".join(words(line["words"])))] = its
        argv = argv[2:]
    n, kept_as, back = Counter(), Counter(), []
    for run in argv:
        for name, played, events, verdict in cases_of(run, roles):
            n["cases"] += 1
            n["others' sentences played"] += sum(who != "lamp" for _, _, who, _ in played)
            lines = {}
            for at, topic, b in events:
                if topic == "hearing/line" and b.get("final") and (b.get("words") or "").strip():
                    lines.setdefault(b["line"], {"at": at, "words": b["words"]})
                    # A second reading takes the place of the first in the list.
                    if b.get("again") == "better":
                        lines[b["line"]]["words"] = b["words"]
            theirs_so_far, asked = [], set()
            for _, _, who, text in played:
                asked |= marked(text) if who == "lamp" else set()
            for key, line in lines.items():
                whose = of(line, played)
                line["others"] = [(who, text) for who, text in whose if who != "lamp"]
                mixed = any(who == "lamp" for who, _ in whose)
                as_whom = verdict.get(key, "nobody said")
                if not whose:
                    n["kept lines that nobody of the list said"] += 1
                    kept_as[("nobody of the list", as_whom)] += 1
                    line["others"] = [("another", line["words"])]
                for who, text in line["others"]:
                    if whose:
                        n["of them kept"] += 1
                        kept_as[(who + (", in one line with the question" if mixed else ""), as_whom)] += 1
                    theirs_so_far.append((line["at"], who, text, line["words"]))
            before = set()
            for at, topic, b in events:
                if topic == "voice/line" and b.get("answers") and b.get("text"):
                    n["answers"] += 1
                    told = marked(b["text"])
                    for t, who, text, read in theirs_so_far:
                        same = told & (marked(text) | marked(read)) - asked - before
                        if t < at and same:
                            back.append((name, who, sorted(same), b["text"]))
                    before |= told
    print("| | |\n|---|---:|")
    for what in ("cases", "others' sentences played", "of them kept", "kept lines that nobody of the list said", "answers"):
        print(f"| {what} | {n[what]} |")
    hit = {(name, text) for name, _, _, text in back}
    print(f"| answers with a word of theirs in it | {len(hit)} |\n\n| whose sentence | kept as said | times |\n|---|---|---:|")
    for (who, as_whom), times in kept_as.most_common():
        print(f"| {who} | {as_whom} | {times} |")
    if show:
        for one in dict.fromkeys((name, who, ", ".join(same), text) for name, who, same, text in back):
            print("  ", *one, sep=" | ")


if __name__ == "__main__":
    main(sys.argv[1:])
