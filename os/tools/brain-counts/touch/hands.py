#!/usr/bin/env python3
"""Sixty hands on a real lamp, and whether each did what it should (#13392, row 1 of Wednesday's page; "stop" by a touch is its row 8).

    hands.py --walk MARKS.tsv             shows one row at a time to whoever stands at the lamp; Enter as the hand goes on. Writes when.
    hands.py --read MARKS.tsv RECORD...   holds the lamp's recording (`pai-bus record`, a file each or a folder; .gz too) against it
    hands.py --list | --test

MARKS has a row's number and the time it was done at, by this computer's clock; RECORD the lamp's. They may differ: --read looks for the shift at which most
rows have a touch beside them, and says it. Nobody's words are read, and none are printed."""
import base64, bisect, glob, gzip, json, os, sys, time

S = 1_000_000
# What is done, how often, what to do before, and what the lamp does. From `os/docs/controls.md`, "What a hand requests", and `os/docs/programs/pai-gate.md`.
KINDS = {
    "stop": (20, "Ask for a long story by name. While it SPEAKS: a hand on its head, as you'd do it. Change the hand: flat, two fingers, a tap, early, late", "it is quiet within a second, and stays so for 5 s"),
    "stop-dance": (6, "Ask it to dance. While it dances: a hand on its head", "the dance ends"),
    "stop-button": (4, "Ask for a long story. While it SPEAKS: press the button for a moment", "it is quiet within a second"),
    "stroke": (5, "It is quiet. Stroke its head to and fro for 5 s", "told as a stroke; it goes neither to sleep nor quiet"),
    "tap": (5, "It is quiet. Tap its head once, then say a question WITHOUT its name", "the touch is told, it stays awake, and your line may go without the name"),
    "sleep": (5, "It is awake and quiet. Keep a hand still on its head for 4 s", "asleep"),
    "wake-hand": (3, "It sleeps. Keep a hand on its head for 2 s", "awake"),
    "wake-button": (2, "It sleeps. Press the button for a moment", "awake"),
    "slide-shut": (5, "Close the slide, once while it speaks", "nothing is heard or seen within a second, and nothing said"),
    "slide-open": (5, "Open the slide", "awake within a second and a half"),
}
# Sleep and wake take turns, as shut and open do.
ORDER = (["stop"] * 5 + ["stroke", "tap", "sleep", "wake-hand", "stop-dance", "slide-shut", "slide-open"]
         + ["stop"] * 5 + ["stop-button", "stroke", "tap", "sleep", "wake-button", "stop-dance", "stop-dance", "slide-shut", "slide-open"]
         + ["stop"] * 5 + ["stop-button", "stroke", "tap", "sleep", "wake-hand", "stop-dance", "slide-shut", "slide-open"]
         + ["stop"] * 5 + ["stop-button", "stop-button", "stroke", "tap", "sleep", "wake-button", "stop-dance", "stop-dance", "slide-shut", "slide-open"]
         + ["stroke", "tap", "sleep", "wake-hand", "slide-shut", "slide-open"])
TOPICS = ("controls/touch", "controls/pet", "controls/state", "gate/muted", "gate/senses", "act/request", "act/now", "voice/state", "call/open")


def read(paths):
    """{topic: [(unix ms, payload)]} of the topics above, in order."""
    files = [f for p in paths for f in (sorted(glob.glob(os.path.join(p, "**", "*.jsonl*"), recursive=True)) if os.path.isdir(p) else [p])]
    told = {topic: [] for topic in TOPICS}
    for name in files:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", errors="replace") as lines:
            for line in lines:
                try:
                    row = json.loads(line)
                    head = row["header"]
                except (ValueError, KeyError, TypeError):
                    continue
                if head.get("topic") in told:
                    payload = row["payload"] if "payload" in row else json.loads(base64.b64decode(row["payload_b64"]))
                    told[head["topic"]].append((head["at_unix_ms"], payload))
    for rows in told.values():
        rows.sort(key=lambda row: row[0])
    return told


def at(rows, ms):
    """What was last told at that time."""
    low, high = 0, len(rows)
    while low < high:
        middle = (low + high) // 2
        low, high = (middle + 1, high) if rows[middle][0] <= ms else (low, middle)
    return rows[low - 1][1] if low else None


def between(rows, a, b):
    return [(ms, p) for ms, p in rows if a <= ms < b]


def contacts(told):
    """When each hand or press began: the slide's moves too."""
    seen, out = set(), []
    for ms, p in told["controls/touch"]:
        key = (p.get("session_id"), p.get("source"), p.get("contact_id"))
        if key not in seen:
            seen.add(key)
            out.append(ms)
    was = None
    for ms, p in told["controls/state"]:
        shut = (p.get("privacy") or {}).get("muted")
        # A lamp that hasn't told of its slide yet has it open.
        if shut is not None and shut != bool(was):
            out.append(ms)
        was = shut if shut is not None else was
    return sorted(out)


def shift_of(marks, hands):
    """The shift in ms at which most marks have a hand within two seconds, and how many have."""
    best = (-1, 0, 0)
    for mark in marks:
        for hand in hands:
            shift = hand - mark
            near = [min((abs(h - m - shift) for h in hands[max(0, bisect.bisect(hands, m + shift) - 1):][:2]), default=9e9) for m in marks]
            best = max(best, (sum(gap <= 2000 for gap in near), -sum(min(gap, 2000) for gap in near), shift))
    return best[2], best[0]


def judge(kind, ms, until, told):
    """What is wrong with the row done at `ms`, the next one being at `until`; None if nothing is."""
    speaks = lambda t: (at(told["voice/state"], t) or {}).get("state") == "speaking"
    mute = lambda t: at(told["gate/muted"], t) or {}
    asleep = lambda t: mute(t).get("muted") is True and mute(t).get("reason") == "sleep"
    opened = lambda t: (at(told["gate/senses"], t) or {}).get("open")
    stops = [t for t, p in between(told["act/request"], ms - 300, ms + 2500) if (p.get("action") or {}).get("kind") == "stop"]
    end = min(until, ms + 8000)
    if kind in ("stop", "stop-button"):
        if not speaks(ms - 200):
            return "void: it wasn't speaking"
        quiet = next((t for t, p in between(told["voice/state"], ms, ms + 30000) if p.get("state") != "speaking"), None)
        if quiet is None or quiet - ms > 1000:
            return "it talked on" if quiet is None else f"quiet only after {(quiet - ms) / 1000:.1f} s"
        again = any(p.get("state") == "speaking" for _, p in between(told["voice/state"], quiet, min(end, quiet + 5000)))
        return "it spoke again by itself" if again else None
    if kind == "stop-dance":
        held = lambda t: {(queue.get("now") or {}).get("id") for queue in ((at(told["act/now"], t) or {}).get(k) or {} for k in ("head", "skills"))} - {None}
        dance = held(ms - 200)
        if not dance:
            return "void: nothing held the head"
        return "no stop was asked" if not stops else "it danced on" if dance & held(ms + 3000) else None
    if kind == "stroke":
        if not between(told["controls/pet"], ms - 300, end):
            return "not told as a stroke"
        return "it went to sleep" if asleep(end - 1) else None
    if kind == "tap":
        if not between(told["controls/touch"], ms - 1000, ms + 2500):
            return "no touch told"
        return "it was muted or asleep behind it" if mute(ms + 3000).get("muted") else None
    if kind == "sleep":
        return None if asleep(ms + 6000) else "not asleep 6 s later"
    if kind in ("wake-hand", "wake-button"):
        if not asleep(ms - 500):
            return "void: it wasn't asleep"
        return "not awake 4 s later" if mute(ms + 4000).get("muted") or not opened(ms + 4000) else None
    if kind == "slide-shut":
        later = [p for _, p in between(told["gate/senses"], ms + 1000, until - 1500)]
        if not later or any(p.get("open") for p in later):
            return "the senses weren't shut all the while"
        return "it spoke behind it" if any(p.get("state") == "speaking" for _, p in between(told["voice/state"], ms + 1000, until - 1500)) or speaks(ms + 1000) else None
    if kind == "slide-open":
        return None if opened(ms + 2000) and not mute(ms + 2000).get("muted") else "not awake two seconds later"
    raise ValueError(kind)


def verdicts(marks, told):
    """[(number, kind, what is wrong)] and the shift between the clocks, with how many rows it fits."""
    shift, fits = shift_of([ms for _, _, ms in marks], contacts(told))
    hands, out = contacts(told), []
    for n, (number, kind, ms) in enumerate(marks):
        near = min(hands, key=lambda h: abs(h - ms - shift), default=None)
        # The hand itself says when; the one at the lamp pressed Enter about then.
        when = near if near is not None and abs(near - ms - shift) <= 2000 else None
        until = marks[n + 1][2] + shift if n + 1 < len(marks) else ms + shift + 15000
        out.append((number, kind, "no hand was told at all" if when is None else judge(kind, when, until, told)))
    return out, shift, fits


def say(out, shift, fits):
    print(f"the two clocks are {shift / 1000:+.1f} s apart; {fits} of {len(out)} rows have a hand beside them")
    print("| what | right | void | wrong |\n|---|---:|---:|---|")
    right = counted = 0
    for kind in KINDS:
        its = [(n, wrong) for n, k, wrong in out if k == kind]
        void = [n for n, wrong in its if wrong and wrong.startswith("void")]
        bad = [f"{n}: {wrong}" for n, wrong in its if wrong and n not in void]
        if its:
            print(f"| {kind} | {len(its) - len(void) - len(bad)} of {len(its) - len(void)} | {len(void) or ''} | {' · '.join(bad)} |")
            right, counted = right + len(its) - len(void) - len(bad), counted + len(its) - len(void)
    print(f"\nall: {right} of {counted}; bar 57 of 60, `stop` 20 of 20. A void row says nothing of the lamp: do it once more.")


def walk(path):
    with open(path, "a") as out:
        for n, kind in enumerate(ORDER, 1):
            _, what, wanted = KINDS[kind]
            input(f"\n{n} of {len(ORDER)}  {kind}\n  {what}.\n  Should be: {wanted}.\n  Enter AS your hand goes on ")
            out.write(f"{n}\t{kind}\t{int(time.time() * 1000)}\n")
            out.flush()


def marks_of(path):
    """The last mark of each row: one done again counts once."""
    rows = {}
    for line in open(path):
        number, kind, ms = line.rstrip("\n").split("\t")
        rows[int(number)] = (int(number), kind, int(ms))
    return sorted(rows.values(), key=lambda row: row[2])


def test():
    assert {k: ORDER.count(k) for k in KINDS} == {k: v[0] for k, v in KINDS.items()} and len(ORDER) == 60
    def lamp(*rows):
        told = {topic: [] for topic in TOPICS}
        for topic, ms, payload in rows:
            told[topic].append((ms, payload))
        return {k: sorted(v, key=lambda r: r[0]) for k, v in told.items()}
    hand = lambda n, ms, source="head": ("controls/touch", ms, {"session_id": "s", "source": source, "contact_id": n})
    voice = lambda ms, state: ("voice/state", ms, {"state": state})
    def one(kind, *rows, until=20_000):
        return judge(kind, 10_000, until, lamp(*rows))
    assert one("stop", voice(0, "speaking"), voice(10_600, "listening")) is None
    assert one("stop", voice(0, "speaking"), voice(11_200, "listening")) == "quiet only after 1.2 s"
    assert one("stop", voice(0, "speaking")) == "it talked on"
    assert one("stop", voice(0, "speaking"), voice(10_300, "idle"), voice(12_000, "speaking")) == "it spoke again by itself"
    assert one("stop", voice(0, "idle")).startswith("void")
    sleep, awake = {"muted": True, "reason": "sleep"}, {"muted": False}
    assert one("sleep", ("gate/muted", 0, awake), ("gate/muted", 13_100, sleep)) is None
    assert one("sleep", ("gate/muted", 0, awake)) == "not asleep 6 s later"
    assert one("wake-hand", ("gate/muted", 0, sleep), ("gate/muted", 11_000, awake), ("gate/senses", 11_000, {"open": True})) is None
    assert one("wake-hand", ("gate/muted", 0, awake)).startswith("void")
    assert one("stroke", ("controls/pet", 10_500, {}), ("gate/muted", 0, awake)) is None
    assert one("stroke", ("controls/pet", 10_500, {}), ("gate/muted", 13_000, sleep)) == "it went to sleep"
    stop = ("act/request", 10_100, {"from": "gate", "action": {"kind": "stop"}})
    dance = lambda ms, which: ("act/now", ms, {"head": {"now": which and {"id": which}}, "skills": {}})
    assert one("stop-dance", stop, dance(0, "a"), dance(10_400, None)) is None and one("stop-dance", dance(0, "a")) == "no stop was asked"
    assert one("stop-dance", stop, dance(0, "a")) == "it danced on" and one("stop-dance", stop).startswith("void")
    shut = [("gate/senses", ms, {"open": False}) for ms in range(10_200, 20_000, 500)]
    assert one("slide-shut", *shut) is None
    assert one("slide-shut", *shut, ("gate/senses", 15_000, {"open": True})) == "the senses weren't shut all the while"
    # Two clocks a minute apart, one row whose hand nobody told.
    told = lamp(*(hand(n, 70_000 + n * 17_000 + n * n * 900) for n in (1, 2, 3, 5)), voice(0, "idle"))
    assert contacts(lamp(("controls/state", 1, {"privacy": None}), ("controls/state", 2, {"privacy": {"muted": True}}), ("controls/state", 3, {"privacy": {"muted": False}}))) == [2, 3]
    marks = [(n, "tap", 10_000 + n * 17_000 + n * n * 900) for n in range(1, 6)]
    out, shift, fits = verdicts(marks, told)
    assert (shift, fits) == (60_000, 4) and [n for n, _, wrong in out if wrong] == [4], (out, shift, fits)
    print("ok")


if __name__ == "__main__":
    what, args = (sys.argv[1:2] or [""])[0], sys.argv[2:]
    if what == "--test":
        test()
    elif what == "--list":
        for n, kind in enumerate(ORDER, 1):
            print(f"{n}\t{kind}\t{KINDS[kind][1]}\t{KINDS[kind][2]}")
    elif what == "--walk" and len(args) == 1:
        walk(args[0])
    elif what == "--read" and len(args) >= 2:
        say(*verdicts(marks_of(args[0]), read(args[1:])))
    else:
        sys.exit(__doc__)
