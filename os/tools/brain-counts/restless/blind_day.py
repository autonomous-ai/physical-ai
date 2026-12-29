#!/usr/bin/env python3
"""Independent readers for #13122. One complete day, in the same file order.

blind_day.py DAY              public context, no wording or outcomes
blind_day.py --holder DAY     private terminal only, paraphrase anonymously
blind_day.py --key DAY        only after both readers seal their grades

Take every opening in Mirror's a. Neither delivery nor the reason for silence
chooses the order. c is a subset revealed with the key. Never send --holder
to a file, the counts service or an issue. Use the same frozen input each time.
"""
from argparse import ArgumentParser
from bisect import bisect_left, bisect_right
import json
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a_word_in as mirror


def cohort(rows):
    cases = [m for m in mirror.matters(rows)
             if m["room"] and not m["turned"] and not m["before"]]
    random.Random(13080).shuffle(cases)
    return cases


def arrival(world, recent, elapsed):
    """Room presence uses host microseconds. A second person's stay is in seconds."""
    here = world.get("here") or {}
    for age_ms, person in recent:
        seconds = person.get("here_s")
        if type(seconds) is int and seconds >= 0 and seconds * 1000 + age_ms < 60_000:
            return "yes"
    now, since = world.get("at_ms"), here.get("since_us")
    if not here.get("someone") or type(now) is not int or type(since) is not int:
        return "unknown"
    age = (now + elapsed) * 1000 - since
    if age < 0 or here.get("unwatched"):
        return "unknown"
    if age < 60_000_000:
        return "yes"
    if any(type(p.get("here_s")) is not int for p in world.get("people") or []):
        return "unknown"
    return "no"


def wording(body):
    action = body.get("action") or {}
    if any(part.get("withheld") is not None or part.get("private_read")
           for part in (body, action)):
        return None
    text = action.get("what")
    return text if isinstance(text, str) and text.strip() else None


def repeated(text, at, lines, own):
    """Earlier voice/line in the supplied day. Exclude this matter's own playback."""
    if not text:
        return "unknown"
    words = mirror.bag(text)
    uncertain = False
    for when, line in lines:
        if when >= at:
            break
        if line.get("by") == "person" or line.get("ask") in own:
            continue
        old = line.get("text")
        if not isinstance(old, str) or not old.strip() or line.get("private_read") or line.get("withheld") is not None:
            uncertain = True
            continue
        # Two empty word sets are not evidence of a repeat.
        if (" ".join(text.casefold().split()) == " ".join(old.casefold().split())
                or words and mirror.like(words, mirror.bag(old))):
            if not line.get("cut"):
                return "yes"
            uncertain = True
    return "unknown" if uncertain else "no"


def render(rows, mode):
    cases = cohort(rows)
    if not cases:
        raise ValueError("no openings")
    times, worlds, lines, asks, children = [], [], [], {}, {}
    for at, topic, body in rows:
        if topic == "world/state":
            times.append(at)
            worlds.append(body)
        elif topic == "voice/line":
            lines.append((at, body))
        elif topic == "act/request" and body.get("id"):
            asks.setdefault(body["id"], (at, body))
        elif topic == "mind/decision":
            children.setdefault(body.get("cause_id"), set()).update(body.get("says") or [])
    output = []
    for n, m in enumerate(cases, 1):
        if mode == "key":
            group = "a+c" if mirror.KEPT.intersection(m["codes"]) else "a"
            output.append(f"{n:02d}  {group}  {'heard' if m['heard'] else 'unheard'}")
            continue
        opening = max(m["first"], m["room"])
        i = bisect_right(times, m["room"]) - 1
        if i < 0 or times[i] != m["room"]:
            raise ValueError("missing state")
        world = worlds[i]
        people = world.get("people") or []
        visible = world.get("people_in_view", len(people))
        visible = visible if type(visible) is int and visible >= 0 else "unknown"
        near = sum(bool(p.get("near")) for p in people)
        facing = sum(bool(p.get("facing")) for p in people)
        recent = ((opening - times[j], p)
                  for j in range(bisect_left(times, opening - 60_000), i + 1)
                  for p in worlds[j].get("people") or [])
        came = arrival(world, recent, opening - times[i])
        at, ask = max((asks[k] for k in sorted(m["asks"]) if asks[k][0] <= opening),
                      key=lambda pair: pair[0])
        text = wording(ask)
        own = set(m["asks"])
        for key in m["asks"]:
            own.update(children.get(key, ()))
        previous = repeated(text, opening, lines, own)
        line = (f"{n:02d}  {(opening-at)/1000:.1f} s  in view {visible}, near {near}, "
                f"facing {facing}  arrived last minute {came}  said before {previous}")
        if mode == "holder":
            line += "  " + json.dumps(text or "[unknown]", ensure_ascii=True)
        output.append(line)
    return output


def main():
    parser = ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--holder", action="store_true")
    mode.add_argument("--key", action="store_true")
    parser.add_argument("files", type=Path, nargs="+")
    args = parser.parse_args()
    if args.holder and not sys.stdout.isatty():
        parser.error("--holder needs a private terminal")
    try:
        paths = []
        for path in args.files:
            if path.is_dir():
                paths.extend(p for p in sorted(path.iterdir()) if ".jsonl" in p.name
                             and not p.name.startswith("day."))
            else:
                paths.append(path)
        view = "holder" if args.holder else "key" if args.key else "blind"
        print(*render(mirror.rows(paths), view), sep="\n")
    except (OSError, ValueError, TypeError, AttributeError, KeyError, IndexError):
        sys.exit("No complete blind table. Check the day and topics.")


if __name__ == "__main__":
    main()
