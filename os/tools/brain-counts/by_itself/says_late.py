#!/usr/bin/env python3
"""What the lamp says of its own accord, long after the thought: what had changed by then? (#13006 8130965311: 8 of 20 came 3 to 25 s after it)

    python3 -IB says_late.py [--times] [--from HH:MM] [--to HH:MM] LIST.txt|BUS [...]

LIST.txt has lines as "03:25:17.34 topic {...}"; BUS is a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}. Read are act/request, mind/decision, voice/phrase, hearing/line, call/verdict and world/events.
It asks no model and prints counts alone, no words and no ids; with --times also when each late one was said, to look it up where the list lies.

A remark: a `talk` the thinking asked for (`act/request`, from thought) whose words the voice began (`voice/phrase` of an ask on its decision's `says`).
Its age: from the beginning of the step that chose it (`chosen_us`), which is all the step knew, to the first sound. Told apart by what came in between:
  a line to the lamp   `31b00662c0` lets these go unless somebody may be hurt; seen here on the builds before it, and none may be left after it
  another's line       settled as said to somebody else, or never settled: that piece doesn't look at them
  somebody came/left   the one it was meant for may be gone, or somebody else there
  its own words        the lamp said something else in between
  something happened   any other event of the world's that starts a step, as a touch or a bang
  nothing              only time has passed
Each remark counts once, under the first that fits."""
import collections
import datetime
import gzip
import json
import os
import statistics
import sys

TOPICS = {"act/request", "mind/decision", "voice/phrase", "hearing/line", "call/verdict", "world/events"}
WHAT = ("a line to the lamp", "another's line", "somebody came or left", "its own words", "something happened", "nothing")
PEOPLE = {"arrived", "left", "face_came", "face_gone", "known"}
NEWS = {"touch", "hand_on", "laughed", "hand_raised", "sudden_sound", "muted", "slide_shut", "facing_away"}


ZONE = datetime.timezone(datetime.timedelta(hours=7))
SEEN = collections.Counter()


def recorded(folder):
    """The rows of a day's recording, in seconds of the wall clock as those of a list are."""
    for name in ("bus.jsonl", "bus.jsonl.gz"):
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            continue
        with (gzip.open if name.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as lines:
            for line in lines:
                if not any(topic in line[:300] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(line)
                    body = json.loads(one["b"]) if isinstance(one["b"], str) else one["b"]
                    if one["t"] in TOPICS:
                        yield one["at"] / 1000, f"{datetime.datetime.fromtimestamp(one['at'] / 1000, ZONE):%H:%M:%S}", one["t"], body
                except (ValueError, KeyError, TypeError):
                    continue


def read(path):
    if os.path.isdir(path):
        yield from recorded(path)
        return
    with open(path, encoding="utf-8", errors="replace") as lines:
        for line in lines:
            parts = line.rstrip("\n").split(None, 2)
            if len(parts) == 3 and parts[1] in TOPICS:
                try:
                    hour, minute, second = parts[0].split(":")
                    told = json.loads(parts[2])
                    yield int(hour) * 3600 + int(minute) * 60 + float(second), parts[0], parts[1], told
                except ValueError:
                    continue


def remarks(path, since="00:00", until="99:99"):
    """(its age in seconds, what came in between, when it was said) of each remark in the list."""
    rows = [row for row in read(path) if isinstance(row[3], dict) and since <= row[1][:5] < until]
    rows.sort(key=lambda row: row[0])
    SEEN.update(row[2] for row in rows)
    # The list's clock is the wall's, what the programs say is the lamp's own: one offset for the whole list.
    apart = [at - told["at_us"] / 1e6 for at, _, topic, told in rows if topic in ("act/request", "world/events") and told.get("at_us")]
    if not apart:
        return
    apart = statistics.median(apart)
    chosen, asks, sounds, lines, to_it, events = {}, {}, {}, {}, {}, []
    for at, clock, topic, told in rows:
        now = at - apart
        if topic == "act/request" and told.get("from") == "thought" and (told.get("action") or {}).get("kind") == "talk":
            args = told["action"].get("args") or {}
            if not args.get("asked"):   # What somebody asked to be told once is as true later.
                chosen[told["id"]] = (args.get("chosen_us") or told["at_us"]) / 1e6
        elif topic == "mind/decision" and told.get("said"):
            for ask in told.get("says") or []:
                asks.setdefault(ask, told.get("cause_id"))
        elif topic == "voice/phrase" and told.get("of") and not told.get("ended"):
            sounds.setdefault(told["of"], (told["at_us"] / 1e6, clock))
        elif topic == "hearing/line" and told.get("final") and (told.get("words") or told.get("text")):
            lines.setdefault(told["line"], told["until_us"] / 1e6 if told.get("until_us") else now)
        elif topic == "call/verdict" and told.get("settled"):
            to_it[told["line"]] = bool((told.get("called") or {}).get("open"))
        elif topic == "world/events":
            events.append((told["at_us"] / 1e6, told.get("kind")))
    first = {}
    for ask, (at, clock) in sounds.items():
        cause = asks.get(ask)
        if cause in chosen and (cause not in first or at < first[cause][0]):
            first[cause] = (at, clock)
    for cause, (at, clock) in first.items():
        began = chosen[cause]
        between = lambda when: began < when < at
        said = [line for line, over in lines.items() if between(over)]
        kinds = {kind for when, kind in events if between(when)}
        own = any(between(when) and asks.get(ask) != cause for ask, (when, _) in sounds.items())
        fits = (any(to_it.get(line) for line in said), bool(said), bool(kinds & PEOPLE), own, bool(kinds & NEWS), True)
        yield at - began, WHAT[fits.index(True)], clock


def main(argv):
    times, argv = "--times" in argv, [one for one in argv if one != "--times"]
    bounds = {"--from": "00:00", "--to": "99:99"}
    while argv and argv[0] in bounds:
        bounds[argv[0]], argv = argv[1], argv[2:]
    all_of, count = [], collections.Counter()
    for path in argv:
        some = list(remarks(path, bounds["--from"], bounds["--to"]))
        all_of += some
        if times:
            for age, what, clock in some:
                if age >= 3:
                    print(f"{path.rsplit('/', 1)[-1]} {clock}: {age:.1f} s after its thought, in between: {what}")
    for age, what, _ in all_of:
        count[what, "under 3 s" if age < 3 else "3 to 10 s" if age < 10 else "10 s and more"] += 1
    ages = ("under 3 s", "3 to 10 s", "10 s and more")
    print("read: " + ", ".join(f"{topic} {SEEN[topic]}" for topic in sorted(TOPICS)))
    if missing := [topic for topic in ("act/request", "mind/decision", "voice/phrase", "hearing/line", "call/verdict") if not SEEN[topic]]:
        sys.exit(f"not in the record: {', '.join(missing)}. Nothing can be told")
    print(f"\n{len(all_of)} remarks of its own were heard\n\n| in between | " + " | ".join(ages) + " |\n|---|" + "---:|" * 3)
    for what in WHAT:
        print(f"| {what} | " + " | ".join(str(count[what, age]) for age in ages) + " |")
    if all_of:
        old = sorted(age for age, *_ in all_of)
        print(f"\nits age: middle {statistics.median(old):.1f} s, longest {old[-1]:.1f} s")


def test():
    import tempfile
    S, told = 1_000_000, []
    def say(at, topic, **what):
        told.append(f"03:{at // 60:02d}:{at % 60:05.2f} {topic} {json.dumps(what)}\n")
    def remark(n, chosen, sound, asked=False):
        args = {"chosen_us": chosen * S, **({"asked": "x"} if asked else {})}
        say(chosen + 1, "act/request", id=f"s-{n}", at_us=(chosen + 1) * S, **{"from": "thought"}, action={"kind": "talk", "what": "-", "args": args})
        say(sound, "mind/decision", id=f"d-{n}", cause="moment", cause_id=f"s-{n}", said=True, says=[f"d-{n}-s1"])
        say(sound, "voice/phrase", of=f"d-{n}-s1", at_us=sound * S)
    remark(1, 10, 12)
    remark(2, 20, 40)
    say(30, "hearing/line", line="l-1", final=True, words="-")
    say(31, "call/verdict", line="l-1", settled=True, called={"open": True})
    remark(3, 50, 58)
    say(54, "hearing/line", line="l-2", final=True, words="-")
    say(55, "call/verdict", line="l-2", settled=True, called={"open": False})
    remark(4, 60, 75)
    say(70, "world/events", kind="left", at_us=70 * S)
    remark(5, 80, 95)
    remark(6, 90, 92)
    remark(7, 100, 105)
    say(102, "world/events", kind="sudden_sound", at_us=102 * S)
    remark(8, 110, 120)
    remark(9, 130, 170, asked=True)
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as out:
        out.writelines(sorted(told))
    got = [(round(age), what) for age, what, _ in sorted(remarks(out.name), key=lambda one: one[2])]
    # The same as a day's recording has it.
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as bus:
            for row in read(out.name):
                bus.write(json.dumps({"t": row[2], "at": 1_798_400_000_000 + round(row[0] * 1000), "b": row[3]}) + "\n")
        packed = sorted((round(age), what) for age, what, _ in remarks(folder))
    os.unlink(out.name)
    assert packed == sorted(got), packed
    want = [(2, "nothing"), (20, WHAT[0]), (8, WHAT[1]), (15, WHAT[2]), (2, "nothing"), (15, WHAT[3]), (5, WHAT[4]), (10, "nothing")]
    assert got == want, got
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
