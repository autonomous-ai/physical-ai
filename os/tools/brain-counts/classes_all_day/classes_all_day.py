#!/usr/bin/env python3
"""ears/classes over a whole day: did a message get lost on its way, how long did it run without a break, and does what the ears heard reach the world?

    python3 -B -I classes_all_day.py [--from HH:MM] [--to HH:MM] RUN...  |  classes_all_day.py --try

RUN: a folder with bus.jsonl[.gz], day.*.jsonl[.gz] or a file a topic, or such a file; {"t": topic, "at": unix ms, "b": body} a line, or `pai-bus record`'s
own. It wants ears/classes, world/events, voice/state, act/progress. No model, no sound; it prints counts, clocks and reasons, and no word of anybody's.

How a loss is seen: pai-ears hears a window each half second of one stretch of sound (the same capture epoch), so two that follow each other
begin 0.5 s apart to the block. A window that is missing between two is one that was never sent, or one the recorder didn't get. Where the record
keeps the bus's own number of each message (`seq`), the two are told apart. What it says itself, "I can't", is no loss: it begins a new stretch.

The recorder is one reader. What another reader took it cannot show, but for the world: a laugh the ears heard is one the world tells
(`world/events`, `laughed`), by the world's own rule: over 0.05, none for 3 s before, the lamp quiet.

The bars, written before any run:
  1. windows missing: at most 1 in 1,000 of all
  2. the longest run without a loss and without 1.5 s of nothing (how long a message lasts): 8 hours, where the record is that long
  3. of the laughs, 19 of 20 told by the world within a second, and none told that the ears didn't hear"""
import argparse, base64, collections, datetime, glob, gzip, json, os, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("ears/classes", "world/events", "voice/state", "act/progress")
HOP, LASTS = 500_000, 1500
LAUGH, APART = 0.05, 3000


def rows(names):
    files = []
    for name in names:
        files += sorted(glob.glob(os.path.join(name, "*.jsonl*"))) if os.path.isdir(name) else [name]
    for name in files:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
            for text in file:
                if not any(topic in text[:600] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic not in TOPICS:
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                    if isinstance(body, dict):
                        yield at, topic, body, (head.get("boot"), head.get("seq")) if head else None
                except (ValueError, KeyError, TypeError):
                    continue


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")


def within(spans, at):
    return any(a <= at <= b for a, b in spans)


def speaks(told):
    """When the lamp's voice spoke, by its own word."""
    out, since = [], None
    for at, body in told:
        now = "speaking" in json.dumps(body)
        if now and since is None:
            since = at
        if not now and since is not None:
            out.append((since, at)); since = None
    if since is not None:
        out.append((since, told[-1][0]))
    return out


def count(all_rows, say=print):
    by = collections.defaultdict(list)
    seen = set()
    for at, topic, body, number in sorted(all_rows, key=lambda row: row[0]):
        key = (topic, number) if number and number[1] is not None else (topic, at, json.dumps(body, sort_keys=True))
        if key not in seen:  # A day kept in two files has some of its lines in both.
            seen.add(key); by[topic].append((at, body, number))
    heard = by["ears/classes"]
    if not heard:
        say("no ears/classes in it"); return None
    talk = speaks([(at, body) for at, body, _ in by["voice/state"]])
    acts = [at for at, body, _ in by["act/progress"]]
    why, windows, missing, unsent, runs, gaps = collections.Counter(), 0, 0, 0, [], []
    lost_while = collections.Counter()
    begun, before = heard[0][0], None
    for at, body, number in heard:
        if body.get("status") == "scored":
            windows += 1
        else:
            why[body.get("reason")] += 1
        if before:
            at0, body0, number0 = before
            lost = 0
            w0, w = body0.get("window"), body.get("window")
            if w0 and w and w0["capture_epoch"] == w["capture_epoch"] and w["start_us"] > w0["start_us"]:
                lost = max(0, round((w["start_us"] - w0["start_us"]) / HOP) - 1)
                if lost and number and number0 and number[0] == number0[0] and number[1] == number0[1] + 1:
                    unsent += lost
            still = at - at0
            if lost:
                missing += lost
                lost_while["while it talked" if within(talk, at0) else "while it did something" if any(at0 - 3000 <= a <= at for a in acts) else "quiet"] += lost
            if lost or still > LASTS:
                gaps.append((at0, still, lost, body.get("reason") or "it goes on")); runs.append((at0 - begun, begun)); begun = at
        before = (at, body, number)
    runs.append((heard[-1][0] - begun, begun))
    hours = (heard[-1][0] - heard[0][0]) / 3.6e6
    longest = max(runs)
    say(f"from {clock(heard[0][0])} to {clock(heard[-1][0])}, {hours:.1f} h: {len(heard)} messages, {windows} windows with scores; "
        f"it said it can't: {dict(why) or 'never'}; the record keeps the bus's numbers: {'yes' if heard[0][2] else 'no'}")
    say(f"1. windows missing: {missing} of {windows + missing} ({'held' if missing * 1000 <= windows + missing else 'MISSED'}, bar 1 in 1,000); "
        f"never sent, by the bus's numbers: {unsent}; {dict(lost_while)}")
    say(f"2. longest without a break: {longest[0] / 3.6e6:.2f} h from {clock(longest[1])} "
        f"({'held' if longest[0] >= 8 * 3.6e6 else 'MISSED' if hours >= 8 else 'the record is too short'}, bar 8 h); breaks: {len(gaps)}")
    for at, still, lost, reason in sorted(gaps, key=lambda gap: -gap[1])[:12]:
        say(f"   {clock(at)}  nothing for {still / 1000:.1f} s, windows missing {lost}, then: {reason}")
    # The world's half. Where the lamp spoke close by, whose laugh it was the world alone can say: left out, and counted.
    told = [at for at, body, _ in by["world/events"] if '"laughed"' in json.dumps(body)]
    near = [(a - 1000, b + 3500) for a, b in talk]
    laughs, unsure, last, sound = [], 0, None, []
    for at, body, _ in heard:
        if (body.get("scores") or {}).get("laughter", 0) > LAUGH:
            sound.append(at)
            if within(near, at) or body.get("own_voice") == "present":
                unsure += 1; last = at; continue
            if last is None or at - last > APART:
                laughs.append(at)
            last = at
    if not by["world/events"]:
        say("3. no world/events in it"); reached = None
    else:
        reached = sum(any(-300 <= t - at <= 1000 for t in told) for at in laughs)
        false = sum(not any(-1000 <= t - at <= 1000 for at in sound) for t in told)
        say(f"3. laughs the ears heard while the lamp was quiet: {len(laughs)}, told by the world within 1 s: {reached} "
            f"({'none to count' if not laughs else 'held' if reached * 20 >= len(laughs) * 19 and not false else 'MISSED'}, bar 19 of 20); "
            f"told with none heard: {false} of {len(told)}; windows left out, the lamp spoke near them: {unsure}")
    return missing, len(gaps), longest[0], len(laughs), reached


def trying():
    def window(n, at, laughter=0.0, epoch=1):
        return at, "ears/classes", {"status": "scored", "window": {"start_us": n * HOP, "end_us": n * HOP + 1, "capture_epoch": epoch}, "scores": {"laughter": laughter}, "own_voice": "unknown"}, ("b", n)
    quiet = lambda *_: None
    day = [window(n, n * 500) for n in range(40)]
    assert count(day, quiet)[:3] == (0, 0, 19_500)
    assert count(day[:10] + day[12:], quiet)[:2] == (2, 1)
    assert count(day + day[5:9], quiet)[:2] == (0, 0), "a line kept twice is one"
    # It said it can't, and begins a new stretch: no loss.
    shut = day[:10] + [(5000, "ears/classes", {"status": "unavailable", "reason": "privacy"}, ("b", 10))] + [window(n, n * 500, epoch=2) for n in range(12, 20)]
    assert count(shut, quiet)[:2] == (0, 0)
    laugh = [window(n, n * 500, 0.9 if n in (10, 11, 30) else 0.0) for n in range(40)]
    event = lambda at: (at, "world/events", {"kind": "laughed"}, ("w", at))
    assert count(laugh + [event(5100), event(15100)], quiet)[3:] == (2, 2)
    assert count(laugh + [event(5100)], quiet)[3:] == (2, 1)
    talk = [(0, "voice/state", {"state": "idle"}, ("v", 0)), (14_500, "voice/state", {"state": "speaking"}, ("v", 1)), (16_000, "voice/state", {"state": "idle"}, ("v", 2))]
    assert count(laugh + talk + [event(5100)], quiet)[3:] == (1, 1), "whose laugh it was isn't ours to say while it speaks"
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("runs", nargs="*"); ask.add_argument("--from", dest="since"); ask.add_argument("--to", dest="until"); ask.add_argument("--try", dest="trying", action="store_true")
    given = ask.parse_args()
    if given.trying:
        trying(); sys.exit()
    inside = lambda at: (not given.since or clock(at)[:5] >= given.since) and (not given.until or clock(at)[:5] < given.until)
    count(row for row in rows(given.runs) if inside(row[0]))
