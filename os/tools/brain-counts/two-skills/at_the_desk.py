#!/usr/bin/env python3
"""`stand-up` and `posture` on the lamp itself: did it ever have what they need, and what became of them? From the bus of one day; no model is asked, nothing is written.

    python3 -B -I at_the_desk.py --from 10:00 [--to 16:00] [--at 13:55] [--day YYYY-MM-DD] FILE_OR_FOLDER...
    python3 -B -I at_the_desk.py --test

FILE: `bus.jsonl`, {"t", "at", "b"} a line, packed or not, or a folder of them. Topics: `world/state` (`signals.desk`) and `act/progress`. It prints counts, seconds and times of
day: no word, no name, no id.

- **A sitting** is one `signals.desk.sitting_since_us`: a face at the desk, looks away of up to 120 s forgiven. `stand-up` is for somebody who has sat "a long while".
- **Leaned in** and **head down** are `signals.desk.state`, held at least 10 s by the eyes themselves. `posture` comes for the first; of how somebody sits otherwise only
  `signals.desk.posture` would tell, a reading of pictures that is off in the product since 30 November.
- **Runs:** each `act/progress` of a skill's run that names one of the two or a part of theirs, by how it went.

**What I expect, written before the run:** no reading of how they sit, ever; in an office where the longest face was 70 s, no sitting over 10 min, and so no run of either."""
import argparse, collections, datetime, gzip, json, os, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
OURS = ("stand-up", "stretch-break", "comfort-break", "posture", "sit-back")
DESK, TOPIC, AT = re.compile(r'"desk"\s*:\s*(?=\{"state")'), re.compile(r'"t"\s*:\s*"([^"]+)"'), re.compile(r'"at"\s*:\s*(\d+)')
LONG = (60, 600, 1800, 3600)


def rows(file):
    """(ms, topic, body) of what is counted: of a `world/state` the desk alone, None with none there."""
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
        while True:
            try:
                text = lines.readline()
            except EOFError:        # one still being written
                return
            if not text:
                return
            topic = TOPIC.search(text[:300]) or TOPIC.search(text[-300:])
            if not topic or topic[1] not in ("world/state", "act/progress"):
                continue
            at = AT.search(text[:200]) or AT.search(text[-200:])
            try:
                if topic[1] == "act/progress":
                    yield int(at[1]), topic[1], json.loads(text)["b"]
                else:
                    desk = DESK.search(text)
                    yield int(at[1]), topic[1], json.JSONDecoder().raw_decode(text, desk.end())[0] if desk else None
            except (ValueError, TypeError, KeyError):
                continue


def count(found):
    """What one stretch of the day held."""
    states, sittings, spans, readings, runs = collections.Counter(), {}, [], 0, collections.Counter()
    last, views, began, leaned = None, 0, {}, 0
    for at, topic, body in found:
        if topic == "act/progress":
            what = f"{body.get('what')}"
            if body.get("kind") == "skill" and any(re.search(rf"(?<![\w-]){one}(?![\w-])", what) for one in OURS):
                why = f", {body['why']}" if body.get("why") else ""
                runs[f"{what}: {body.get('status')}{why}"] += 1
            continue
        views += 1
        state = body["state"] if body else "not told"
        if last and at - last[0] < 10_000:
            states[last[1]] += at - last[0]
        if body:
            if body.get("sitting_since_us") is not None:
                # By the record's own clock, from the first time it was told to the last: `since_us` is the lamp's, and began with it.
                since = body["sitting_since_us"]
                began.setdefault(since, at)
                sittings[since] = at - began[since]
            readings += "posture" in body
            if state in ("leaning_in", "head_down") and (not spans or spans[-1][:2] != [state, body["since_us"]]):
                spans.append([state, body["since_us"], 0])
                leaned = at
            if state in ("leaning_in", "head_down"):
                spans[-1][2] = at - leaned
        last = (at, state)
    return views, states, sittings, spans, readings, runs


def show(name, found):
    views, states, sittings, spans, readings, runs = count(found)
    long = sorted((ms / 1000 for ms in sittings.values()), reverse=True)
    print(f"\n## {name}\n\n`world/state` {views} times.")
    print("- **The desk, minutes:** " + (" · ".join(f"{state} {ms / 60_000:.1f}" for state, ms in states.most_common()) or "nothing"))
    print(f"- **Sittings:** {len(long)}; " + " · ".join(f"over {s // 60} min {sum(one > s for one in long)}" for s in LONG) + f". The longest: {', '.join(f'{one:.0f} s' for one in long[:5]) or 'none'}")
    for state in ("leaning_in", "head_down"):
        its = sorted((ms / 1000 for one, _, ms in spans if one == state), reverse=True)
        print(f"- **{state}:** {len(its)} times, the longest {', '.join(f'{one:.0f} s' for one in its[:5]) or 'none'}")
    print(f"- **A reading of how they sit:** in {readings} of {views}")
    print("- **Runs:** " + (" · ".join(f"{what} {n}" for what, n in runs.most_common()) or "none"))


def test():
    view = lambda at, **desk: (at, "world/state", desk or None)
    run = {"kind": "skill", "what": "run_skill.stand-up", "status": "done"}
    found = [view(1000, state="at_desk", since_us=0, sitting_since_us=7), view(5000, state="leaning_in", since_us=1_000_000, sitting_since_us=7),
             view(9000, state="leaning_in", since_us=1_000_000, sitting_since_us=7, posture={}), (9500, "act/progress", run), view(10_000),
             (9500, "act/progress", {**run, "what": "run_skill.standing-up"}), (9500, "act/progress", {**run, "kind": "move"}), view(90_000)]
    views, states, sittings, spans, readings, runs = count(found)
    assert (views, readings, list(runs.values())) == (5, 1, [1]), (views, readings, runs)
    assert states == {"at_desk": 4000, "leaning_in": 5000} and sittings == {7: 8000} and spans == [["leaning_in", 1_000_000, 4000]], (states, sittings, spans)
    text = json.dumps({"t": "world/state", "at": 7, "b": {"signals": {"desk": {"state": "away", "since_us": 3}}, "desk": {"x": 1}}})
    assert json.JSONDecoder().raw_decode(text, DESK.search(text).end())[0]["state"] == "away"
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--at", action="append", default=[])
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sorted((row for file in files for row in rows(file) if ms(given.begin) <= row[0] < ms(given.to)), key=lambda row: row[0])
    edges = [given.begin, *sorted(given.at), given.to]
    for begin, end in zip(edges, edges[1:]):
        show(f"{begin} to {end}", [row for row in found if ms(begin) <= row[0] < ms(end)])


if __name__ == "__main__":
    main()
