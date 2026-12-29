#!/usr/bin/env python3
"""Independent readers for #13122. One complete day, in the same file order.

blind_day.py DAY              public context, no wording or outcomes
blind_day.py --holder DAY     private terminal only, paraphrase anonymously
blind_day.py --key DAY        only after all three readers seal their grades

Take every opening in Mirror's a. Neither delivery nor the reason for silence
chooses the order. c is a subset revealed with the key. Never send --holder
to a file, the counts service or an issue. Use the same frozen input each time.

In view needs a current face reading at the first opening. Body describes the same look
using Mirror's shoulder check. Only a fresh zero with body faint or none
supports an unseen vote. Off-camera listeners are possible.
Arrival means a recorded start of desk presence or a new tracked stay near
the lamp in the previous minute. It does not say the person is still there.
Said before is a wording match in earlier recorded speech in the supplied
day, not a judgment about meaning or proof that someone heard the words.
"""
from argparse import ArgumentParser
from bisect import bisect_right
import json
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a_word_in as mirror


WORLD_LASTS_MS = 3000  # WorldState::LASTS, crates/msgs/src/world.rs


def cohort(rows):
    cases = [m for m in mirror.matters(rows)
             if m["room"] and not m["turned"] and not m["before"]]
    random.Random(13080).shuffle(cases)
    return cases


def arrival(times, worlds, i, opening):
    """Use one continuous stretch of world/state and its own monotonic clock."""
    world = worlds[i]
    here = world.get("here") or {}
    now, since = world.get("at_ms"), here.get("since_us")
    if not here.get("someone") or type(now) is not int or type(since) is not int:
        return "unknown"
    # A cached look can predate the first request.
    elapsed = opening - times[i]
    if elapsed >= WORLD_LASTS_MS:
        return "unknown"
    now += elapsed
    start = i
    while start > 0 and now - worlds[start]["at_ms"] < 60_000:
        older, newer = worlds[start - 1], worlds[start]
        if type(older.get("at_ms")) is not int:
            break
        delta = newer["at_ms"] - older["at_ms"]
        if not 0 <= delta < WORLD_LASTS_MS or times[start] - times[start - 1] >= WORLD_LASTS_MS:
            break
        if "seq" in older and "seq" in newer and newer["seq"] < older["seq"]:
            break
        start -= 1
    first = worlds[start]["at_ms"]
    uncertain = now - first < 60_000 or here.get("unwatched")
    age_us = now * 1000 - since
    if age_us < 0:
        return "unknown"
    # World may publish snapshots before its first presence reading.
    # That reading sets the initial state, even when already occupied.
    if age_us < 60_000_000 and not here.get("unwatched"):
        prior = any(worlds[j]["at_ms"] < since // 1000
                    and type((worlds[j].get("here") or {}).get("someone")) is bool
                    for j in range(start, i))
        if prior or here.get("nobody_since_us") is not None:
            return "yes"
        uncertain = True
    for j in range(start, i + 1):
        look = worlds[j]
        for person in look.get("people") or []:
            if not person.get("near"):
                continue
            seconds = person.get("here_s")
            if type(seconds) is not int or seconds < 0:
                uncertain = True
                continue
            age = now - look["at_ms"] + seconds * 1000
            if age >= 60_000:
                continue
            # World reports zero seconds even if it has no tracked visit.
            # Whole seconds are rounded down, so keep the boundary uncertain.
            if (person.get("visit") or {}).get("id") and age + 1000 <= min(60_000, now - first):
                return "yes"
            uncertain = True
    return "unknown" if uncertain else "no"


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
        source = line.get("ask") or ""
        if line.get("by") == "person" or source in own or mirror.AGAIN.sub("", source) in own:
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


def body_at(signals):
    """No body reported is different from a missing signals record."""
    if not isinstance(signals, dict):
        return "unknown"
    body = signals.get("body")
    if body is None:
        return "none"
    if not isinstance(body, dict):
        return "unknown"
    try:
        line = mirror.body_line(body)
    except (KeyError, IndexError, TypeError):
        return "unknown"
    return {mirror.VIEWS[1]: "somebody", mirror.VIEWS[2]: "faint",
            mirror.VIEWS[3]: "no points"}[line]


def render(rows, mode):
    cases = cohort(rows)
    if not cases:
        raise ValueError("no openings")
    times, worlds, lines, asks, children = [], [], [], {}, {}
    openings = {m["room"] for m in cases if m["room"] >= m["first"]}
    first_open = {}
    phone = 0
    for at, topic, body in rows:
        if topic == "world/doing":
            # Same call state as mirror.matters, including changes within a ms.
            phone = at if body.get("kind") == "on_a_call" and (body.get("sure") or 0) >= 0.5 else 0
        elif topic == "world/state":
            if at in openings and at not in first_open:
                if mirror.room(body, phone and at - phone <= 3_000)[0] == mirror.ROOM:
                    first_open[at] = len(times)
            times.append(at)
            worlds.append(body)
        elif topic == "voice/line":
            lines.append((at, body))
        elif topic == "act/request" and body.get("id"):
            asks.setdefault(body["id"], (at, body))
        elif topic == "mind/decision":
            cause = body.get("cause_id")
            if cause:
                linked = children.setdefault(mirror.AGAIN.sub("", cause), set())
                linked.add(cause)
                linked.update(body.get("says") or [])
    output = []
    for n, m in enumerate(cases, 1):
        if mode == "key":
            group = "a+c" if mirror.KEPT.intersection(m["codes"]) else "a"
            output.append(f"{n:02d}  {group}  {'heard' if m['heard'] else 'unheard'}")
            continue
        opening = max(m["first"], m["room"])
        # Mirror takes the first eligible state after the request. Only its
        # cached fallback takes the last state before the request.
        if m["room"] < m["first"]:
            i = bisect_right(times, m["room"]) - 1
        else:
            i = first_open[m["room"]]
        if i < 0 or times[i] != m["room"]:
            raise ValueError("missing state")
        world = worlds[i]
        visible = near = facing = body = "unknown"
        count = world.get("people_in_view")
        # World also reports zero after its face reading expires. It drops
        # signals.faces at that same boundary (world/src/signals.rs).
        signals = world.get("signals") or {}
        if (opening - times[i] < WORLD_LASTS_MS and type(count) is int and count >= 0
                and isinstance(signals.get("faces"), dict)):
            visible = count
            body = body_at(signals)
            people = world.get("people") or []
            near = sum(bool(p.get("near")) for p in people)
            facing = sum(bool(p.get("facing")) for p in people)
        came = arrival(times, worlds, i, opening)
        at, ask = max((asks[k] for k in sorted(m["asks"]) if asks[k][0] <= opening),
                      key=lambda pair: pair[0])
        text = wording(ask)
        own = set(m["asks"])
        for key in m["asks"]:
            root = mirror.AGAIN.sub("", key)
            own.add(root)
            own.update(children.get(root, ()))
        previous = repeated(text, opening, lines, own)
        line = (f"{n:02d}  {(opening-at)/1000:.1f} s  in view {visible}, near {near}, "
                f"facing {facing}  body {body}  arrived last minute {came}  said before {previous}")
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
