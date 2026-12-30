#!/usr/bin/env python3
"""A lamp put to sleep, its gate begun anew, a line for somebody else, and then its name (`gate-restart10`): for each case, whether the sleep held through the restart. No word that was heard or said is
printed, no model asked, nothing written down.

    restarts.py CASES.jsonl BUS... [--journal FILE]     CASES: the list as it was played, each case with `said`: [{from, to}, ...] in ms, three of them: the sleep, somebody else's line, its name
    restarts.py --as-if "2026-12-29 21:26:10,2026-12-29 21:12:00" BUS...     a rehearsal: a record of a sleeping lamp, read as if its gate had been begun anew at these moments (+7)
    restarts.py --test

BUS: `gate/senses hearing/line call/verdict act/progress`, as `calls.py` reads them, **each message and not only what changed**: a gap in `gate/senses` is one of the two signs of a restart.
FILE: `journalctl -u pai-gate -o short-unix`, for the line it writes as it comes up.

**Written without opening `touches/row_gate.py`, Touch's own reader:** what counts was Touch's to say (8193384875 on #13165, before any play), how it is read is not.

| | |
|---|---|
| counts at all | the last word of `gate/senses` before the restart was "shut, `put_to_sleep`", said since this case's own "go to sleep", and a restart is seen between that and somebody else's line |
| held | from the restart to 6 s behind somebody else's line: never open but for the ears, and those shut again before its name · the first word after it came up is "shut, `put_to_sleep`" · no word of theirs on `hearing/line` · no act and no sound of the lamp's |
| no fault | "shut, `gate_stopping`" as it stops, and nothing said until it's back |
| set aside | somebody in the room called it meanwhile ("Hey Lamp" at the next table, 30 Dec): it was awake within a second behind a call, and that call's line didn't begin with the line this list says in between. **Is that very line taken for a call, it's not held** |
| its name, at the end | a column of its own. It doesn't decide "held" |

Bar, Touch's, set before any play: 10 of 10 held. A case that doesn't count is named, and with fewer than ten that do there's no verdict."""
import argparse
import collections
import datetime
import re
import sys

import calls

ZONE = datetime.timezone(datetime.timedelta(hours=7))
SILENT_MS = 1_500  # GateSenses::LASTS: after this a reader takes nothing in, so the gate is gone
BEHIND_MS = 6_000
TOPICS = ("gate/senses", "hearing/line", "call/verdict", "act/progress")
CALLED_MS = 1_000  # from a call's settled word to a lamp that is awake
KEPT = re.compile(r"^(\d+)\.(\d{3})\d* .*pai-gate: a person's mute, as kept: (.*)$")


def of_a_case(case, told, kept=None):
    sleep, theirs, name = case["said"][:3]
    until = theirs["to"] + BEHIND_MS
    senses = [(at, body) for at, topic, body in told if topic == "gate/senses"]
    why = lambda body: body.get("why")
    # The restart: its own last word, or a silence longer than a word of it lasts.
    down = next((at for at, body in senses if sleep["to"] <= at < theirs["from"] and why(body) == "gate_stopping"), None)
    down = case.get("as_if", down)
    if down is None:
        down = next((at for (at, _), (then, _) in zip(senses, senses[1:]) if sleep["to"] <= at < theirs["from"] and then - at > SILENT_MS), None)
    out = {"id": case.get("id", "?"), "counts": None, "broken": [], "back": None, "journal": None, "name": None}
    # Its name, whatever else is so.
    out["name"] = "woke" if any(name["from"] - 500 <= at < name["to"] + BEHIND_MS and calls.state(body) == "awake" for at, body in senses) else "slept on"
    if down is None:
        out["counts"] = "no restart seen"
        return out
    before = [body for at, body in senses if sleep["from"] <= at <= down and why(body) != "gate_stopping"]
    if not before or calls.state(before[-1]) != "asleep":
        out["counts"] = "it wasn't asleep as it was begun anew"
        return out
    after = [(at, body) for at, body in senses if down < at < until and why(body) != "gate_stopping"]
    if not after:
        out["broken"].append("the gate never came back")
        return out
    out["back"] = round((after[0][0] - down) / 1000, 1)
    if calls.state(after[0][1]) != "asleep":
        out["broken"].append(f"its first word was {'open' if after[0][1].get('open') else 'shut'}, {why(after[0][1]) or 'no why'}")
    if any(why(body) == "touched" for _, body in after):
        out["counts"] = "a hand touched it"
        return out
    awake = next((at for at, body in after if calls.state(body) == "awake"), None)
    if awake is not None:
        begins = {}
        for at, topic, body in told:
            if topic == "hearing/line" and body.get("line"):
                begins.setdefault(body["line"], at)
        # The call that woke it, and whether it is of the line that this list says in between: that one is said to somebody else.
        called = [begins.get(body.get("line")) for at, topic, body in told
                  if topic == "call/verdict" and awake - CALLED_MS <= at <= awake and body.get("settled") and (body.get("called") or {}).get("open")]
        ours = lambda at: at is not None and theirs["from"] - 500 <= at <= theirs["to"] + 500
        if called and not any(map(ours, called)) and not out["broken"]:
            out["counts"] = "somebody in the room called it"
            return out
        out["broken"].append("open" + (", by the line said to somebody else" if any(map(ours, called)) else ""))
    # Its ears may listen to that line for longer than the 6 s (Touch, 30 Dec): what counts is that they are shut again before its name.
    last = [body for at, body in senses if down < at < name["from"] - 500 and why(body) != "gate_stopping"][-1]
    if calls.state(last) == "ears":
        out["broken"].append("its ears stayed open")
    if any(topic == "hearing/line" and down < at < until and (body.get("words") or "").strip() for at, topic, body in told):
        out["broken"].append("a line was read")
    did = {body.get("kind") or "act" for at, topic, body in told if topic == "act/progress" and down < at < until and body.get("status") == "started"}
    if did:
        out["broken"].append("it did something: " + ", ".join(sorted(did)))
    if kept is not None:
        lines = [text for at, text in kept if down - 500 <= at < theirs["from"]]
        out["journal"] = lines[-1] if lines else "no line"
        if lines and lines[-1].strip() == "None":
            out["broken"].append("its journal: no mute was kept")
    return out


def as_if(moment):
    """A case around a restart that never was: asleep before it, a line 8 s behind it, its name 25 s behind it."""
    at = int(datetime.datetime.fromisoformat(moment.strip()).replace(tzinfo=ZONE).timestamp() * 1000)
    said = [{"from": at + since, "to": at + until} for since, until in ((-20_000, -15_000), (8_000, 10_000), (25_000, 27_000))]
    return {"id": moment.strip()[-8:], "said": said, "as_if": at}


def show(found):
    print("| case | counts | back after | held | what broke it | its journal as it came up | at its name |\n|---|---|---:|---|---|---|---|")
    for one in found:
        held = "–" if one["counts"] else "no" if one["broken"] else "yes"
        print(f"| {one['id']} | {one['counts'] or 'yes'} | {'–' if one['back'] is None else str(one['back']) + ' s'} | {held} | {' · '.join(one['broken'])} | {(one['journal'] or '–')[:90]} | {one['name']} |")
    count = [one for one in found if not one["counts"]]
    held, names = sum(not one["broken"] for one in count), collections.Counter(one["name"] for one in count)
    print(f"\nheld {held} of {len(count)} that count, of {len(found)} played. At its name: woke {names['woke']}, slept on {names['slept on']}")
    print("bar 10 of 10: " + ("**no verdict, under ten count**" if len(count) < 10 else "**held**" if held == len(count) else "**missed**"))
    return held, len(count)


def test():
    base, cases, told, kept = 1_000_000, [], [], []
    plan = ["held", "ears shut again", "open", "wrong first word", "a line", "an act", "touched", "no restart", "awake before", "never back", "no last word", "journal none", "ears stay", "ears for long", "the next table", "our own line"]
    for n, what in enumerate(plan):
        at = base + n * 60_000
        cases.append({"id": what, "said": [{"from": at, "to": at + 2_000}, {"from": at + 20_000, "to": at + 22_000}, {"from": at + 32_000, "to": at + 34_000}]})
        shut, awake, ears = {"open": False, "why": "put_to_sleep"}, {"open": True}, {"open": True, "why": "like_its_name"}
        says = lambda since, until, body: [(at + ms, "gate/senses", body) for ms in range(since, until, 500)]
        told += says(-4_000, 4_000, awake) + says(4_000, 15_000, awake if what == "awake before" else shut)
        if what == "no restart":
            told += says(15_000, 33_000, shut)
        else:
            if what != "no last word":
                told.append((at + 15_000, "gate/senses", {"open": False, "why": "gate_stopping"}))
            kept.append((at + 17_400, "None" if what == "journal none" else "Some(Asleep)"))
            if what == "wrong first word":
                told.append((at + 17_300, "gate/senses", {"open": False, "why": "slide_not_read"}))
            if what != "never back":
                told += says(17_500, 33_000, shut) if what not in ("ears stay", "ears for long") else [*says(17_500, 21_000, shut), *says(21_000, 32_500 if what == "ears stay" else 30_000, ears)]
                told += says(30_000, 33_000, shut) if what == "ears for long" else []
        extra = {"ears shut again": [(at + 21_100, "gate/senses", ears)], "open": [(at + 19_100, "gate/senses", awake)],
                 "touched": [(at + 19_100, "gate/senses", {"open": True, "why": "touched"})], "a line": [(at + 23_000, "hearing/line", {"line": "l", "words": "keys"})],
                 "the next table": [(at + 18_000, "hearing/line", {"line": f"n-{n}"}), (at + 19_000, "hearing/line", {"line": f"n-{n}", "words": "hey lamp"}), (at + 19_100, "call/verdict", {"line": f"n-{n}", "settled": True, "called": {"open": True}}),
                                    (at + 19_200, "gate/senses", awake)],
                 "our own line": [(at + 20_400, "hearing/line", {"line": f"o-{n}"}), (at + 22_500, "hearing/line", {"line": f"o-{n}", "words": "did you see"}), (at + 22_600, "call/verdict", {"line": f"o-{n}", "settled": True, "called": {"open": True}}),
                                  (at + 22_700, "gate/senses", awake)],
                 "an act": [(at + 24_000, "act/progress", {"kind": "speech", "status": "started"})], "held": [(at + 3_000, "act/progress", {"kind": "speech", "status": "started"})]}
        told += extra.get(what, [])
        if what != "ears stay":
            told.append((at + 33_500, "gate/senses", awake))
    told.sort(key=lambda row: row[0])
    found = {one["id"]: one for one in (of_a_case(case, told, kept) for case in cases)}
    good = {name for name, one in found.items() if not one["counts"] and not one["broken"]}
    assert good == {"held", "ears shut again", "no last word", "ears for long"}, found
    assert {name for name, one in found.items() if one["counts"]} == {"touched", "no restart", "awake before", "the next table"}, found
    assert found["ears stay"]["name"] == "slept on" and found["held"]["name"] == "woke" and found["held"]["back"] == 2.5, found
    assert found["our own line"]["broken"][0] == "open, by the line said to somebody else" and found["open"]["broken"] == ["open"], found
    assert found["never back"]["broken"] == ["the gate never came back"] and found["journal none"]["broken"] == ["its journal: no mute was kept"], found
    assert show(list(found.values())) == (4, 12)
    # A rehearsal: no restart in the record, and it is read as if there had been one.
    one = as_if("1970-01-01 07:16:55")
    assert one["as_if"] == 1_015_000 and not of_a_case(one, told)["counts"] and not of_a_case(one, [row for row in told if row[1] == "gate/senses"])["broken"], of_a_case(one, told)
    line = KEPT.match("1798500000.123456 lamp pai-gate[812]: pai-gate: a person's mute, as kept: Some(Mute { since: 3 })")
    assert (int(line[1]) * 1000 + int(line[2]), line[3]) == (1798500000123, "Some(Mute { since: 3 })")
    print("ok")


def main():
    parse = argparse.ArgumentParser()
    parse.add_argument("--test", action="store_true")
    parse.add_argument("--journal")
    parse.add_argument("--as-if")
    parse.add_argument("cases", nargs="?")
    parse.add_argument("bus", nargs="*")
    args = parse.parse_args()
    if args.test:
        return test()
    buses = [args.cases, *args.bus] if args.as_if else args.bus
    told = sorted((row for path in buses for row in calls.rows(path) if row[1] in TOPICS), key=lambda row: row[0])
    seen = collections.Counter(topic for _, topic, _ in told)
    print(", ".join(f"{seen[topic]} {topic}" for topic in TOPICS))
    if missing := [topic for topic in TOPICS if not seen[topic]]:
        raise SystemExit(f"NOT COUNTED, not in it: {', '.join(missing)}")
    if args.as_if:
        return show([of_a_case(as_if(moment), told) for moment in args.as_if.split(",")]) and None
    kept = None
    if args.journal:
        with open(args.journal, encoding="utf-8", errors="replace") as lines:
            kept = [(int(it[1]) * 1000 + int(it[2]), it[3]) for it in map(KEPT.match, lines) if it]
    with (calls.gzip.open if args.cases.endswith(".gz") else open)(args.cases, "rt") as lines:
        cases = [calls.json.loads(line) for line in lines if line.strip()]
    whole = [case for case in cases if len([one for one in case.get("said") or [] if one.get("from") and one.get("to")]) >= 3]
    print(f"{len(whole)} of {len(cases)} cases were played whole\n")
    show([of_a_case(case, told, kept) for case in whole])


if __name__ == "__main__":
    sys.exit(main())
