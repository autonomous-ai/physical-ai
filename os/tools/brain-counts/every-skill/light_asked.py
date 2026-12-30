#!/usr/bin/env python3
"""Asked for another light, is it the one people get? Reads what a lamp recorded, one folder for each list; no model, seconds.

    light_asked.py FOLDER [FOLDER ...]      hearing/line act/request light/show
    light_asked.py --check                  its own test, no recording

For each line that asks for another light: was a light of their own set, and did a light the lamp marked in its own words
(`pai-act-said`) lie over it within 30 s, looking otherwise? Bar (#13165): in 9 of 10 asks what was set is what shows.
Beside it: how many lights it marked at all other lines, which are to stay as many as before."""
import base64
import gzip
import json
import pathlib
import re
import sys

ASKS = re.compile(
    r"(?i)\b(your |the )?lights?\b.*\b(warm|warmer|cooler|dim|dimmer|bright|brighter|down|up|blue|red|green|purple|orange|white|cosy|"
    r"cozy|off|on|softer|much|lower)\b|\b(warm|dim|brighten|turn|make|put|switch|set)\b.*\blights?\b"
    r"|^\W*(a (bit|little) )?(even )?(warmer|dimmer|brighter|darker|cooler)\b"
)
NO_ASK = re.compile(r"(?i)\b(traffic|why|did you|was|were|what('s| is)|how|is your|sunlight|light year|speed of)\b")
SAID, WITHIN, FOR = "pai-act-said", 15_000, 30_000


def read(folder, topic):
    for path in (folder / f"{topic}.jsonl.gz", folder / f"{topic}.jsonl"):
        if path.exists():
            with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as lines:
                for line in lines:
                    try:
                        row = json.loads(line)
                        yield row["header"]["at_unix_ms"], json.loads(base64.b64decode(row["payload_b64"]))
                    except (ValueError, KeyError):
                        continue
            return


def look(light):
    return (light.get("on"), light.get("colour"), light.get("level")) if light else None


def asks(lines, show, heard=()):
    """Each ask: its words, the light that was set for them, and what of the lamp's own lay over it until the next line `heard`:
    a light marked in the answer to that one is no fault of this."""
    show = sorted(show, key=lambda one: one[0])
    out = []
    for at, words in lines:
        before = [body.get("person_at_ms") for t, body in show if t <= at]
        before = before[-1] if before else None
        new = [(t, body) for t, body in show if at < t < at + WITHIN and body.get("person_at_ms") not in (None, before)]
        if not new:
            out.append((words, None, []))
            continue
        since, over = new[0][0], []
        until = min([since + FOR, *(t for t in heard if t > since)])
        for t, body in show:
            claim = (body.get("request") or {}).get("claim") or {}
            if since <= t < until and claim.get("source") == SAID:
                its, theirs = look(body["request"]["light"]), look(body.get("person"))
                if its != theirs and (its, theirs) not in over:
                    over.append((its, theirs))
        out.append((words, look(new[-1][1]["person"]), over))
    return out


def of(folders):
    found, marks, others, seen = [], 0, 0, set()
    for folder in folders:
        folder = pathlib.Path(folder)
        folder = folder / "lamp" if (folder / "lamp").is_dir() else folder
        show = list(read(folder, "light_show"))
        if not show:
            print(f"{folder}: no light/show there")
            continue
        first, last = min(t for t, _ in show), max(t for t, _ in show)
        lines, words = [], {}
        for at, body in read(folder, "hearing_line"):
            words[body.get("line") or body.get("id")] = (at, body.get("text") or body.get("words") or "")
        mine = set()
        for name, (at, said) in words.items():
            if name in seen or not first - 60_000 < at < last:
                continue
            seen.add(name)
            if ASKS.search(said) and not NO_ASK.search(said):
                mine.add(name)
                lines.append((at, said))
            else:
                others += bool(said)
        for _, body in read(folder, "act_request"):
            light = (body.get("action") or {}).get("kind") == "light" and body.get("from") == "talk" and body.get("when")
            marks += bool(light and body.get("cause") in words and body.get("cause") not in mine)
        found += asks(lines, show, [at for at, said in words.values() if said])
    return found, marks, others


def told(found, marks, others):
    was_set = [one for one in found if one[1]]
    hidden = [one for one in was_set if one[2]]
    for words, theirs, over in found:
        what = "not set" if not theirs else f"set {theirs}" + "".join(f", over it for a while {its}" for its, _ in over)
        print(f"  {words[:70]!r}: {what}")
    right = len(was_set) - len(hidden)
    print(f"\n{len(found)} asks for another light, {len(was_set)} set, {len(hidden)} of those hidden by a light of its own")
    print(f"what was set is what showed: {right} of {len(was_set)}")
    print(f"lights marked at {others} other lines: {marks}")
    if len(was_set) < 10:
        print("fewer than ten set: IT CAN'T TELL")
    else:
        print("HELD" if right * 10 >= len(was_set) * 9 else "MISSED")


def check():
    warm = {"on": True, "colour": "warm", "level": 3}
    orange = {"on": True, "colour": "orange", "level": 1}
    said = {"light": warm, "claim": {"source": SAID}}
    old, new = {"person": warm, "person_at_ms": 1}, {"person": orange, "person_at_ms": 2}
    rows = [
        ("hidden behind the call", [(0, old), (2_000, new), (3_000, {**new, "request": said})], 1),
        ("the same light over it is no other", [(0, old), (2_000, {"person": warm, "person_at_ms": 2, "request": said})], 0),
        ("a mark before theirs", [(0, old), (1_500, {**old, "request": said}), (2_000, new)], 0),
        ("long after", [(0, old), (2_000, new), (40_000, {**new, "request": said})], 0),
        ("nobody set one", [(0, old), (3_000, {**old, "request": said})], None),
        (
            "somebody else's light over it",
            [(0, old), (2_000, {**new, "request": {"light": warm, "claim": {"source": "expression-called"}}})],
            0,
        ),
    ]
    for name, show, over in rows:
        ((_, theirs, lay),) = asks([(1_000, "warmer")], show)
        assert (None if theirs is None else len(lay)) == over, name
    rows = [(0, old), (2_000, new), (9_000, {**new, "request": said})]
    assert len(asks([(1_000, "warmer")], rows, [1_000, 8_000])[0][2]) == 0, "the next line's own mark"
    assert len(asks([(1_000, "warmer")], rows, [1_000, 9_500])[0][2]) == 1, "a line behind it"
    for words, is_ask in [
        ("Hey Lamp, make your light a bit warmer.", True),
        ("Warmer.", True),
        ("Your light is a bit much for the film.", True),
        ("Why is your light so dim?", False),
        ("What's the speed of light?", False),
        ("Tell me a story about a lighthouse.", False),
    ]:
        assert bool(ASKS.search(words) and not NO_ASK.search(words)) == is_ask, words
    print("check: ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--check"]:
        check()
    elif len(sys.argv) > 1:
        told(*of(sys.argv[1:]))
    else:
        sys.exit(__doc__)
