#!/usr/bin/env python3
"""It lay down and got up again out of a thought that was told "Something is new since you last chose what to do" (Light's print 3733, steps …-970 and …-1625). What was that?

    new_for_it.py RECORD STEP...
    new_for_it.py --test

No model, no word anybody said: the names of what happened alone. For each step: what stands in its `happened` by a number that no thought before it had which was itself asked what it wants to do and answered whole. Of a line: whether it was for the lamp.
*Nothing by name*: what was new stands in no event, as that music began, a hand let go, somebody was seen to stretch, a look-up was back, or a voice in an empty room (`weigh.rs`, `Stream::poll`)."""
import json
import pathlib
import sys
import tempfile

import what_is_new
from with_me import of, rows, told

WEIGHED = "You have weighed all that came"


def new(folder, wanted):
    """{step: [(name, how many s before the step)]}"""
    parts, worlds, asks, known, out = {}, {}, {}, None, {}
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1:
            entries = {}
            for entry in of(worlds.pop(name, {}), "happened", "entries") or []:
                text = parts.get(entry.get("part")) if "part" in entry else json.dumps(entry)
                one = json.loads(text) if text else {}
                if "n" in one:
                    entries[one["n"], one.get("to_the_lamp")] = one
            messages = of(row, "words", "messages") or []
            page = told(messages[-1].get("content"), parts) or "" if messages else ""
            if name in wanted:
                newest = max((one.get("at_us", 0) for one in entries.values()), default=0)
                out[name] = None if known is None else [(called(one), (newest - one.get("at_us", 0)) / 1e6) for key, one in sorted(entries.items(), key=lambda one: one[1].get("n", 0)) if key not in known]
            if WEIGHED not in page:
                asks[name] = set(entries)
        elif what == "answered" and name in asks:
            entries = asks.pop(name)
            if row["facts"].get("ended") == "whole":
                known = (known or set()) | entries
    return out


def called(one):
    kind = str(one.get("kind"))
    if kind in ("heard", "judged", "faced_line"):
        return f"{kind}, " + {True: "for the lamp", False: "not for the lamp"}.get(one.get("to_the_lamp"), "nobody knew yet for whom")
    return kind


def tell(out, wanted):
    print("| the step | new since it was last asked, oldest first, and how long before the newest of all |\n|---|---|")
    for name in wanted:
        its = out.get(name, "not in the record")
        print(f"| {name} | " + (its if isinstance(its, str) else "the first that was asked" if its is None else " · ".join(f"{kind} ({what_is_new.kind_of({'kind': kind.partition(',')[0], 'to_the_lamp': 'for the lamp' in kind and 'not' not in kind})}) {ago:.1f} s" for kind, ago in its) or "**nothing by name**") + " |")


def test():
    event = lambda n, kind, **more: json.dumps({"n": n, "kind": kind, "at_us": n * 1_000_000, **more})  # noqa: E731
    texts = {"a": event(1, "outcome"), "b": event(2, "hand_on"), "c": event(3, "heard", to_the_lamp=False, words="secret")}
    day = [{"what": "part", "is": name, "text": text} for name, text in texts.items()]
    # s-1 was only told that it had weighed all: what came then is new still for s-2. s-3 has nothing by name.
    for n, (entries, page) in enumerate((("a", "Now."), ("ab", f"{WEIGHED}, and"), ("abc", "Something is new"), ("abc", "Something is new"))):
        ask = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 * n}
        day += [{**ask, "what": "facts", "words": {"world": {"happened": {"entries": [{"part": part} for part in entries]}}}},
                {**ask, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": page}]}},
                {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "actions: none"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        out = new(folder, {"s-0", "s-2", "s-3"})
    assert out == {"s-0": None, "s-2": [("hand_on", 1.0), ("heard, not for the lamp", 0.0)], "s-3": []}, out
    tell(out, ["s-0", "s-2", "s-3", "s-9"])
    print("ok")


if __name__ == "__main__":
    test() if "--test" in sys.argv else tell(new(sys.argv[1], set(sys.argv[2:])), sys.argv[2:])
