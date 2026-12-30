#!/usr/bin/env python3
"""It lay down and got up again out of a thought that was told "Something is new since you last chose what to do" (Light's print 3733, steps …-970 and …-1625). What was that?

    new_for_it.py RECORD STEP...
    new_for_it.py --test

No model, no word anybody said: the names of what happened alone. For each step: what stands in its `happened` by a number that no thought before it had which was itself asked what it wants to do and answered whole. Of a line: whether it was for the lamp.
**Read, 30 Dec (print 3743): nothing by name in either.** Then it stands in no event, and `Stream::poll` has six more things that are new. Beside the events, of every thought since the last that was asked, so *that thought and those that were only told they had weighed all*:
- *a voice with nobody there*: a line that isn't known to be nobody's, or the lamp's own, while the world says nobody is there and the room isn't busy
- *a line for the lamp*, and *a look-up is back*, and *a routine is due* that wasn't
- *who is in its picture changed*, in a room that isn't busy
- *somebody was seen to do something*, music, or a hand that let go
- *its eyes were shut* before, and are open
None of these either: it isn't in the record."""
import collections
import json
import pathlib
import re
import sys
import tempfile

import what_is_new
from with_me import of, rows, told

WEIGHED = "You have weighed all that came"


WEB = re.compile(r"\bon the web\b")
DUE = re.compile(r"^A routine due now[^\n]*", re.M)
HEARD = re.compile(r"^Heard since the last moment:\n((?:  .*\n?)*)", re.M)
NOBODYS = ("nobody spoke", "your own voice")


def facts(world, page):
    """What stands there now that a change of would be new."""
    desk = of(world, "signals", "desk", "seen_more") or of(world, "desk", "seen_more") or {}
    return {"due": tuple(DUE.findall(page)), "who": (world.get("people_in_view") or 0, len(world.get("people") or [])), "deeds": tuple(desk.get(name) for name in ("yawned_us", "stretched_us", "celebrated_us", "drank_times", "ate_times")),
            "music": of(world, "heard", "music_playing_s") is not None, "let go": of(world, "signals", "head", "left_us"), "shut": of(world, "signals", "eyes_shut") is not None}


def beside(world, page, before):
    """The names of what is new on this page by no event."""
    busy, now, out = world.get("room") == "busy", facts(world, page), []
    part = HEARD.search(page)
    for line in part[1].splitlines() if part else []:
        if '"open":true' in line.replace(" ", ""):
            out.append("a line for the lamp")
        elif line.strip().startswith("- ") and not any(word in line for word in NOBODYS) and of(world, "here", "someone") is False and not world.get("people_in_view") and not busy:
            out.append("a voice with nobody there")
    out += ["a look-up is back"] * bool(WEB.search(page.rpartition("What has happened since")[2]) and "What has happened since" in page)
    if before is None:
        return out, now
    out += ["a routine is due"] * bool(set(now["due"]) - set(before["due"])) + ["who is in its picture changed"] * (now["who"] != before["who"] and not busy)
    out += ["somebody was seen to do something"] * (now["deeds"] != before["deeds"]) + ["music"] * (now["music"] != before["music"]) + ["a hand let go"] * (now["let go"] != before["let go"] and now["let go"] is not None)
    return out + ["its eyes were shut"] * (before["shut"] and not now["shut"]), now


def new(folder, wanted):
    """{step: [(name, how many s before the step)]}"""
    parts, worlds, asks, known, out, since, last = {}, {}, {}, None, {}, [], None
    new.beside = {}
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
            world = worlds.pop(name, {})
            for entry in of(world, "happened", "entries") or []:
                text = parts.get(entry.get("part")) if "part" in entry else json.dumps(entry)
                one = json.loads(text) if text else {}
                if "n" in one:
                    entries[one["n"], one.get("to_the_lamp")] = one
            messages = of(row, "words", "messages") or []
            page = told(messages[-1].get("content"), parts) or "" if messages else ""
            more, last = beside(world, page, last)
            since += more
            if name in wanted:
                new.beside[name] = list(since)
                newest = max((one.get("at_us", 0) for one in entries.values()), default=0)
                out[name] = None if known is None else [(called(one), (newest - one.get("at_us", 0)) / 1e6) for key, one in sorted(entries.items(), key=lambda one: one[1].get("n", 0)) if key not in known]
            if WEIGHED not in page:
                asks[name] = set(entries)
        elif what == "answered" and name in asks:
            entries = asks.pop(name)
            if row["facts"].get("ended") == "whole":
                known = (known or set()) | entries
                since = []
    return out


def called(one):
    kind = str(one.get("kind"))
    if kind in ("heard", "judged", "faced_line"):
        return f"{kind}, " + {True: "for the lamp", False: "not for the lamp"}.get(one.get("to_the_lamp"), "nobody knew yet for whom")
    return kind


def tell(out, wanted):
    print("| the step | new since it was last asked, oldest first, and how long before the newest of all | and by no event |\n|---|---|---|")
    for name in wanted:
        its = out.get(name, "not in the record")
        print(f"| {name} | " + (its if isinstance(its, str) else "the first that was asked" if its is None else " · ".join(f"{kind} ({what_is_new.kind_of({'kind': kind.partition(',')[0], 'to_the_lamp': 'for the lamp' in kind and 'not' not in kind})}) {ago:.1f} s" for kind, ago in its) or "**nothing by name**") + " | " + (" · ".join(f"{what} {n}" for what, n in collections.Counter(new.beside.get(name, [])).most_common()) or "**none of these**") + " |")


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
    empty = {"here": {"someone": False}, "people_in_view": 0, "room": "quiet"}
    page = lambda *lines, rest="": "Heard since the last moment:\n" + "\n".join(f"  - 0 s ago: {line}" for line in lines) + "\nNow.\n" + rest  # noqa: E731
    scrap, nobodys = '{"words": "x", "said_to": "said to somebody else"}', '{"words": "x", "said_to": "nobody spoke"}'
    first = beside(empty, page(nobodys), None)
    assert first[0] == [] and beside(empty, page(scrap, nobodys), first[1])[0] == ["a voice with nobody there"] and beside({**empty, "room": "busy"}, page(scrap), first[1])[0] == []
    assert beside(empty, page('{"called": {"open": true}}'), first[1])[0] == ["a line for the lamp"]
    assert beside({**empty, "people_in_view": 1}, page(rest="A routine due now, from their page: tea\nWhat has happened since, oldest first:\n  - you looked up \"x\" on the web. y"), first[1])[0] == ["a look-up is back", "a routine is due", "who is in its picture changed"]
    shut = beside({**empty, "signals": {"eyes_shut": "slide"}}, page(), None)[1]
    assert beside({**empty, "signals": {"head": {"left_us": 5}}}, page(), shut)[0] == ["a hand let go", "its eyes were shut"]
    tell(out, ["s-0", "s-2", "s-3", "s-9"])
    print("ok")


if __name__ == "__main__":
    test() if "--test" in sys.argv else tell(new(sys.argv[1], set(sys.argv[2:])), sys.argv[2:])
