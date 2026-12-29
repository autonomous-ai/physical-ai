#!/usr/bin/env python3
"""A lamp put to sleep and called 24 times (`asleep24`): for each call, one row of what the record says of it, and the door it stopped at. No word that was heard or said is printed, no model asked, nothing
written down.

    calls.py CASES.jsonl BUS...        CASES: the list as it was played, each case with `said`: [{from, to, voice}] in ms
    calls.py --test

BUS: `name/heard gate/senses hearing/turn hearing/line call/verdict act/progress`, each row `<arrival in ms> {header}{body}` or `{"t", "at", "b"}`.

**Written without looking at Welcome's `asleep_told.py` table of this night** (that one goes by openings, this one by calls): two readings that agree are worth more than one, and where they don't, the call is named.

The doors, in order; a call stands at the first it didn't get through:
  awake       it didn't sleep as it was called: not one of the 24
  no sound    `pai-name` said nothing of it at all
  too low     it did, and never as sure as opens the ears (0.6)
  ears shut   sure enough, and the ears stayed shut
  not read    the ears opened, and nobody had a word of it
  lost at its end  words of it were heard while it was still being said, and at its end there were none: the reading failed or came too late, as the line itself says
              (`words_unknown`) or as only its end shows
  not its name  it was read to its end, and the ear told nobody which, as its name wasn't among them: asleep it keeps such a line to itself (`hearing/turn`'s `words` as the line ends: while it is open that is a yes from the first word on, also where the whole is then
              never read; Touch, 29 Dec, 21:09)
  no words    the ears opened, no word came, and nothing says which of the two it was
  other words words, and never "lamp" among them
  slept on    "lamp" was written, and it slept on
  no answer   it woke, and no word of its own came within 15 s of the call's end
  answered    it did

**First over the morning's list** (`t1229c-asleep24`, 29 Dec, build `c3f5b7c908`), where it's known what it should say (hear-m2 and Welcome, #13080): 9 of 24 woken, the ears opened 14 times and stayed shut 10
times; there they opened from 0.9 on, so its seven of 0.82 to 0.89 stand at "ears shut". If it says otherwise the script is wrong, and tonight isn't read with it.

A call's own time runs from half a second before its sound to 6 s behind it, and never into the next call. Bar, the PM's: 22 of 24 woken."""
import argparse
import collections
import gzip
import json
import re
import statistics

OPENS = 0.6  # NameHeard::OPENS_EARS on `bdf4432363`
SURE = 0.9
TOPICS = ("name/heard", "gate/senses", "hearing/turn", "hearing/line", "call/verdict", "act/progress")
LAMP = re.compile(r"\blamp\b", re.I)
DOORS = ("awake", "no sound", "too low", "ears shut", "not read", "lost at its end", "not its name", "no words", "other words", "slept on", "no answer", "answered")
WOKEN = ("no answer", "answered")


def rows(path):
    read, marks = json.JSONDecoder(), [f'"{topic}"' for topic in TOPICS]
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if not any(mark in line[:900] for mark in marks):
                continue
            try:
                if line.startswith("{"):
                    row = json.loads(line)
                    if row.get("t") in TOPICS and isinstance(row["b"], dict):
                        yield int(row["at"]), row["t"], row["b"]
                    continue
                at, _, rest = line.partition(" ")
                rest = rest.lstrip()
                header, end = read.raw_decode(rest)
                body = read.raw_decode(rest[end:].lstrip())[0] if header.get("topic") in TOPICS else None
                if isinstance(body, dict):
                    yield int(at), header["topic"], body
            except (ValueError, AttributeError, KeyError, TypeError):
                continue


def played(path):
    """Each case's first sound's beginning, its last one's end, its voice and its kind."""
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as lines:
        for line in lines:
            case = json.loads(line)
            said = [one for one in case.get("said") or [] if one.get("from") and one.get("to")]
            if said:
                yield {"id": case.get("id", "?"), "kind": str(case.get("kind", "")).replace("asleep, ", ""), "voice": said[0].get("voice") or case.get("voice") or "?",
                       "from": said[0]["from"], "first_to": said[0]["to"], "to": said[-1]["to"]}


def state(body):
    if body.get("open"):
        return "ears" if body.get("why") == "like_its_name" else "awake"
    return "asleep" if body.get("why") == "put_to_sleep" else "shut"


def of_the_calls(cases, told):
    told = sorted(told, key=lambda row: row[0])
    senses = [(at, state(body)) for at, topic, body in told if topic == "gate/senses"]
    begins = {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("line") and body.get("opened") != "typed":
            begins.setdefault(body["line"], at)
    out = []
    for n, case in enumerate(cases):
        since, after = case["from"] - 500, cases[n + 1]["from"] - 500 if n + 1 < len(cases) else float("inf")
        until, answers = min(case["to"] + 6_000, after), min(case["to"] + 15_000, after)
        before = [new for at, new in senses if at < since]
        came = lambda which: next((at for at, new in senses if since <= at < until and new == which), None)
        scores = [body.get("score") or 0 for at, topic, body in told if topic == "name/heard" and since <= at < until]
        ears, woke = came("ears"), came("awake")
        lines = {line for line, at in begins.items() if since <= at < until}
        turns = {body.get("line") for at, topic, body in told if topic == "hearing/turn" and since <= at < until}
        words = [(at, body["words"]) for at, topic, body in told if topic == "hearing/line" and body.get("line") in lines and (body.get("words") or "").strip() and at < after]
        named = next((at for at, text in words if LAMP.search(text)), None)
        # The settled word alone: the first one comes from the sound, as the line begins, and the gate doesn't go by it (Touch, 29 Dec, 21:09).
        verdicts = [body for at, topic, body in told if topic == "call/verdict" and body.get("line") in lines | turns and body.get("settled") and since <= at < after]
        spoke = next((at for at, topic, body in told if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started" and case["first_to"] <= at < answers), None)
        best = max(scores, default=None)
        if not before or before[-1] not in ("asleep", "ears"):
            door = "awake"
        elif woke is not None:
            door = "answered" if spoke is not None and spoke >= woke else "no answer"
        elif ears is None:
            door = "no sound" if best is None else "too low" if best < OPENS else "ears shut"
        elif not words:
            had = [(body.get("state") == "ended", body["words"]) for at, topic, body in told if topic == "hearing/turn" and since <= at < after and body.get("line") in turns and body.get("words") is not None]
            whole = [words for ended, words in had if ended]
            # Since `bdf4432363` a line whose reader failed says so itself.
            failed = any(topic == "hearing/line" and body.get("words_unknown") and body.get("line") in lines | turns and since <= at < after for at, topic, body in told)
            door = "not its name" if any(whole) else "lost at its end" if failed or any(words for _, words in had) else "not read" if whole else "no words"
        else:
            door = "other words" if named is None else "slept on"
        second = lambda at, zero: None if at is None else round((at - zero) / 1000, 1)
        out.append({**case, "door": door, "best": best, "ears": second(ears, case["from"]), "read": second(words[0][0], ears) if words and ears else None, "named": named is not None,
                    "lines": len(lines), "called": any((one.get("called") or {}).get("open") for one in verdicts), "woke": second(woke, case["from"]), "spoke": second(spoke, case["to"])})
    return out


def show(calls):
    say = lambda value: "–" if value is None else "yes" if value is True else "no" if value is False else f"{value:.2f}" if isinstance(value, float) and value <= 1 else str(value)
    print("| call | voice | kind | how sure | ears open after | first words after that | \"lamp\" written | settled as a call | awake after | first sound, from the call's end | door |\n|---|---|---|---:|---:|---:|---|---|---:|---:|---|")
    for one in calls:
        seconds = lambda name: "–" if one[name] is None else f"{one[name]} s"
        print(f"| {one['id']} | {one['voice']} | {one['kind']} | {say(one['best'])} | {seconds('ears')} | {seconds('read')} | {say(one['named'])} | {say(one['called'])} | {seconds('woke')} | {seconds('spoke')} | {one['door']} |")
    slept = [one for one in calls if one["door"] != "awake"]
    print(f"\n{len(calls)} calls, {len(calls) - len(slept)} of them to a lamp that was awake already\n\n| | calls | woken | answered | stopped at |\n|---|---:|---:|---:|---|")

    def line(name, some):
        doors = collections.Counter(one["door"] for one in some if one["door"] != "answered")
        print(f"| {name} | {len(some)} | {sum(one['door'] in WOKEN for one in some)} | {sum(one['door'] == 'answered' for one in some)} | " + " · ".join(f"{door} {doors[door]}" for door in DOORS if doors[door]) + " |")
    line("**all**", slept)
    for what in ("voice", "kind"):
        for name in dict.fromkeys(one[what] for one in slept):
            line(name, [one for one in slept if one[what] == name])
    for name, some in (("sure, 0.9 and more", [one for one in slept if (one["best"] or 0) >= SURE]), ("0.6 to 0.9", [one for one in slept if OPENS <= (one["best"] or 0) < SURE]),
                       ("less, or nothing", [one for one in slept if (one["best"] or 0) < OPENS])):
        line(name, some)
    waits = [one["spoke"] for one in slept if one["door"] == "answered"]
    if waits:
        print(f"\nfrom a call's end to its first sound: {statistics.median(waits):.1f} s in the middle, {max(waits)} s the longest, of {len(waits)}")
    woken = sum(one["door"] in WOKEN for one in slept)
    print(f"\nbar 22 of 24 woken: {woken} of {len(slept)}" + (", **held**" if len(slept) == 24 and woken >= 22 else ", **missed**" if len(slept) == 24 else ", *not 24: no verdict*"))


def test():
    base, cases, told = 1_000_000, [], []
    # What each call finds: how sure, the ears, words, awake, a voice.
    plan = [("answered", 0.95, True, "hey lamp what", True, True), ("too low", 0.4, False, None, False, False), ("no sound", None, False, None, False, False), ("ears shut", 0.7, False, None, False, False),
            ("no words", 0.8, True, None, False, False), ("not read", 0.8, True, None, False, False), ("not its name", 0.8, True, None, False, False), ("lost at its end", 0.8, True, None, False, False), ("reader failed", 0.8, True, None, False, False), ("other words", 0.8, True, "hey mom", False, False), ("slept on", 0.9, True, "Hey, Lamp.", False, False), ("no answer", 0.9, True, "lamp", True, False),
            ("awake", 0.9, False, "lamp", False, True)]
    for n, (door, sure, ears, words, wakes, speaks) in enumerate(plan):
        at = base + n * 40_000
        cases.append({"id": door, "kind": "one breath", "voice": "Moira", "from": at, "first_to": at + 2_000, "to": at + 2_000})
        told.append((at - 5_000, "gate/senses", {"open": door == "awake", **({} if door == "awake" else {"why": "put_to_sleep"})}))
        if sure is not None:
            told.append((at + 600, "name/heard", {"score": sure}))
        if ears:
            told.append((at + 650, "gate/senses", {"open": True, "why": "like_its_name"}))
        if words:
            told += [(at + 700, "hearing/line", {"line": f"l-{n}"}), (at + 1_500, "hearing/line", {"line": f"l-{n}", "words": words})]
        if door in ("not read", "not its name", "lost at its end"):
            told += [(at + 700, "hearing/turn", {"line": f"l-{n}", "state": "speaking", **({"words": True} if door != "not read" else {})}), (at + 750, "call/verdict", {"line": f"l-{n}", "called": {"open": True}}),
                     (at + 2_600, "hearing/turn", {"line": f"l-{n}", "state": "ended", "words": door == "not its name"}), (at + 2_700, "call/verdict", {"line": f"l-{n}", "called": {"open": False}, "settled": True})]
        if door == "reader failed":
            told += [(at + 700, "hearing/turn", {"line": f"l-{n}", "state": "speaking"}), (at + 3_000, "hearing/line", {"line": f"l-{n}", "final": True, "words_unknown": True})]
        if wakes:
            told += [(at + 1_600, "call/verdict", {"line": f"l-{n}", "called": {"open": True}, "settled": True}), (at + 1_700, "gate/senses", {"open": True})]
        if speaks:
            told.append((at + 4_000, "act/progress", {"kind": "speech", "status": "started"}))
    calls = of_the_calls(cases, told)
    assert [one["door"] for one in calls] == [one[0].replace("reader failed", "lost at its end") for one in plan], [(one["id"], one["door"]) for one in calls]
    assert not any(one["called"] for one in calls if one["id"] in ("not read", "not its name", "lost at its end")), "an early sign is no call"
    first = calls[0]
    assert (first["ears"], first["read"], first["woke"], first["spoke"], first["called"]) == (0.7, 0.8, 1.7, 2.0, True), first
    # What the next call brings is never this one's.
    late = of_the_calls([{**cases[1], "to": base + 79_000}, cases[2]], [*told, (base + 80_100, "gate/senses", {"open": True})])
    assert late[0]["door"] == "too low", late[0]
    show(calls)
    print("ok")


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument("--test", action="store_true")
    parse.add_argument("cases", nargs="?")
    parse.add_argument("bus", nargs="*")
    args = parse.parse_args()
    if args.test:
        return test()
    told = [row for path in args.bus for row in rows(path)]
    seen = collections.Counter(topic for _, topic, _ in told)
    print(", ".join(f"{seen[topic]} {topic}" for topic in TOPICS) + "\n")
    missing = [topic for topic in TOPICS if not seen[topic]]
    if missing:
        raise SystemExit(f"NOT COUNTED, not in it: {', '.join(missing)}")
    show(of_the_calls(sorted(played(args.cases), key=lambda one: one["from"]), told))


if __name__ == "__main__":
    main()
