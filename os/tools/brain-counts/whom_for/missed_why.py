#!/usr/bin/env python3
"""A line meant for the lamp, without its name, that it let go: where was it lost? (row 6, 31 December, #13331)

    python3 -B missed_why.py FOLDER [FOLDER ...]      # packed lists: cases.jsonl(.gz); no model, seconds
    python3 -B missed_why.py --test

One count for each sentence that was played to the lamp without its name (`begins-20`: the last one; `its-story20`: what came over its story; `friend24`: what followed its answer).

| | |
|---|---|
| not heard | no line of the ear's holds a word of it |
| misread | a line came, and fewer than 8 in 10 of its words are in what was read |
| cut in two | read right, and in more than one line |
| judged | read right, in one line, and let go |
| taken | one of its lines was settled as said to the lamp |

Beside each: whether the lamp was speaking as it was said, whether a talk stood open, whether anybody was in view. Codes and numbers only, no word of a line; `people in view` is None where the record doesn't say. `misread` and `cut in two` can both be so: then it counts as misread."""
import collections
import gzip
import json
import pathlib
import re
import sys

KINDS = ("not heard", "misread", "cut in two", "judged", "taken")


def words(text):
    return re.findall(r"[a-z0-9']+", text.lower())


def cases(folder):
    folder = pathlib.Path(folder)
    for name, opens in (("cases.jsonl.gz", gzip.open), ("cases.jsonl", open)):
        if (folder / name).exists():
            with opens(folder / name, "rt", encoding="utf-8") as lines:
                return [json.loads(line) for line in lines]
    sys.exit(f"{folder}: no cases")


def meant(case):
    """The sentences meant for the lamp without its name: [[part, ...], ...]."""
    said = case["said"]
    if case["kind"].startswith("begins"):
        return [said[-1:]]
    after = [one for one in said if not re.search(r"\blamp\b", one["words"], re.I)]
    return [after] if case["kind"] == "into" and after else [[one] for one in after]


def why(case, parts):
    text = " ".join(one["words"] for one in parts)
    want, begins, ends = words(text), parts[0]["from"], parts[-1]["to"]
    lines, opened, speaking, talk, seen = {}, {}, False, None, None
    for event in case["events"]:
        kind, at, body = event["t"], event["at"], event["b"]
        if kind == "hearing/line" and body.get("words") and begins < at < ends + 12_000 and (body.get("final") or body["line"] not in lines):
            lines[body["line"]] = body["words"]
        elif kind == "call/verdict" and body.get("settled"):
            opened[body["line"]] = opened.get(body["line"]) or bool(body["called"].get("open"))
        elif kind == "speaker/played" and begins - 300 < at < ends:
            speaking = True
        elif kind == "world/state" and at <= ends + 500:
            state = body.get("state", body)
            talk, seen = state.get("conversation_open", talk), len(state["people"]) if "people" in state else seen
    theirs = {line: said for line, said in lines.items() if len(set(words(said)) & set(want)) >= min(2, len(set(want))) and "lamp" not in words(said)}
    if not theirs:
        got = "not heard"
    elif any(opened.get(line) for line in theirs):
        got = "taken"
    else:
        have = collections.Counter(word for said in theirs.values() for word in words(said))
        right = sum((collections.Counter(want) & have).values()) / len(want)
        got = "misread" if right < 0.8 else "cut in two" if len(theirs) > 1 else "judged"
    return got, speaking, talk, seen, len(theirs)


def test():
    def case(lines, kind="into"):
        said = [{"words": "Hey Lamp, tell me a story.", "from": 0, "to": 900}, {"words": "Is that still true today?", "from": 5_000, "to": 7_000}]
        events = []
        for n, (text, taken) in enumerate(lines):
            events += [{"t": "hearing/line", "at": 8_000 + n, "b": {"line": f"l{n}", "final": True, "words": text}},
                       {"t": "call/verdict", "at": 9_000 + n, "b": {"line": f"l{n}", "settled": True, "called": {"open": taken}}}]
        return {"kind": kind, "said": said, "events": events}
    for lines, wanted in (([], "not heard"), ([("Is that steel through to day?", False)], "misread"), ([("Is that still", False), ("true today?", False)], "cut in two"),
                          ([("Is that still true today?", False)], "judged"), ([("Is that still", False), ("true today?", True)], "taken")):
        one = case(lines)
        assert why(one, meant(one)[0])[0] == wanted, (wanted, why(one, meant(one)[0]))


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        sys.exit(print("test: green"))
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    everything = collections.Counter()
    for folder in sys.argv[1:]:
        rows = [(case["id"], *why(case, parts)) for case in cases(folder) for parts in meant(case)]
        told = collections.Counter(row[1] for row in rows)
        everything += told
        print(f"\n{pathlib.Path(folder).name}: " + " · ".join(f"{kind} {told[kind]}" for kind in KINDS) + f" · of {len(rows)}")
        for name, got, speaking, talk, seen, n in rows:
            if got != "taken":
                print(f"    {name:12} {got:10} the lamp speaking: {speaking} · talk open: {talk} · people in view: {seen} · lines {n}")
    print("\nall: " + " · ".join(f"{kind} {everything[kind]}" for kind in KINDS))
