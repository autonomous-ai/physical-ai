#!/usr/bin/env python3
"""Half a sentence that isn't finished is judged "to somebody else", and with that nobody waits for its end. How often, to whom, and what would it cost to wait?

    python3 -B -I given_away.py --journal FILE... --bus BUS... [--from HH:MM] [--to HH:MM] [--lines [--words]]      FILE and BUS as cut_in_two.py; BUS with world/state too
    python3 -B -I given_away.py --test

By `call.rs` a "not yet" about words that were said to somebody else is told as "not known": nobody is asked again, and how it sounded ends the line. For each line of which the
judge said whether they had finished *and* whom it was for, both at a pause, by the first word of each:
1. whom it was said to, of those not finished yet and of those finished, with a talk open or not. *If halves are given away more often than whole ones, the judge doesn't know that they
   aren't through.*
2. the price of waiting: the lines that ended with their "not yet" dropped, by whom they were said to: how many for each hour *that was recorded* (a gap of over a minute is none);
   in how many somebody went on, and after how long; how much longer each would have stood open; and how many calls by its name would have fallen into it.
"Longer" is an estimate, as nobody waited: with the next line beginning within 10 s of its last word it is one with that, and so on, up to the last word of the first of them that was
judged finished, or to nobody going on for 10 s. With nobody going on at all it is as long as the lamp waits today where a "not yet" is the lamp's own (told beside it).
`--lines` names each dropped one with a talk open, by its moment; `--words` with its words, for lists we played and nothing else."""
import argparse, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, cut_in_two, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TO = re.compile(r"pai-call: line (\S+) was said to: (\w+) \(asked")
NAMED = re.compile(r"pai-call: line (\S+) settled: called by Name\b")
ON_S = 10.0
# What the room's page says holds for so long (`world/state`).
PAGE_MS = 3_000
OPEN = {True: "a talk open", False: "no talk open", None: "not told"}


def lay_out(journal, bus):
    first, yes, whom, states, named, waited = {}, {}, collections.defaultdict(list), [], set(), {}
    for at, text in journal:
        if found := finished.SAID.search(text):
            line, quiet, word, took = found.groups()
            if word in ("Yes", "No"):
                first.setdefault(line, (word == "Yes", at - int(took) - int(quiet)))
            if word == "Yes":
                yes[line] = at
                waited[line] = int(quiet) + int(took)
        elif found := TO.search(text):
            whom[found[1]].append(found[2])
        elif found := NAMED.search(text):
            named.add(found[1])
    finals, last = {}, {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic == "world/state":
            states.append((at, body.get("conversation_open")))
        elif topic == "hearing/line" and body.get("final") and body.get("words"):
            finals.setdefault(body["line"], (at, body))
        elif topic == "hearing/line" and body.get("until_us"):
            last[body["line"]] = body["until_us"]
    # A line can be over without a pause of its own; then its end is by its sound, and with none it isn't known.
    for name, (_, body) in finals.items():
        if name not in last and (body.get("sound") or {}).get("for_ms") is not None:
            last[name] = body.get("start_us", 0) + body["sound"]["for_ms"] * 1000
    begun = sorted((body.get("start_us", 0), name) for name, (_, body) in finals.items())
    times = sorted(row[0] for row in bus)
    hours = sum(b - a for a, b in zip(times, times[1:]) if b - a <= 60_000) / 3_600_000
    out, n, talk, told_at = [], 0, None, None

    def chain(name):
        """The lines that would have been one with `name`, and when the last of them had its last word, in seconds behind its own."""
        end, its = last[name], []
        while True:
            after = next(((start, other) for start, other in begun if end < start <= end + ON_S * 1e6 and other != name and other not in its), None)
            if after is None:
                return its, (end - last[name]) / 1e6
            its.append(after[1])
            if after[1] not in last:
                return its, None
            end = max(end, last[after[1]])
            if after[1] in yes:
                return its, (end - last[name]) / 1e6
    for name, (done, word_at) in sorted(first.items(), key=lambda one: one[1][1]):
        while n < len(states) and states[n][0] <= word_at:
            talk, told_at, n = states[n][1], states[n][0], n + 1
        if name not in whom:
            continue
        its, longer = chain(name) if name in last else ([], 0.0)
        on = finals[its[0]][1].get("start_us", 0) - last[name] if its else None
        next_words = finals[its[0]][1]["words"] if its else None
        out.append({"at": word_at, "done": done, "to": whom[name][0], "last_to": whom[name][-1], "talk": talk if told_at is not None and word_at - told_at <= PAGE_MS else None, "dropped": not done and name not in yes and whom[name][-1] != "Lamp", "on": on,
                    "longer": longer if its else None, "unknown": bool(its) and longer is None, "calls": sum(one in named for one in its), "waited": waited.get(name) if not done and whom[name][-1] == "Lamp" else None,
                    "words": finals.get(name, (0, {}))[1].get("words"), "next": next_words})
    return out, hours


def tell(some, hours, lines=False, words=False):
    tos = sorted({one["to"] for one in some}, key=lambda to: (to != "Lamp", to))
    out = [f"{len(some)} lines asked both", "", "| with | at the first look | lines | " + " | ".join(f"said to: {to}" for to in tos) + " |", "|---|---|---:|" + "---:|" * len(tos)]
    for talk, name in OPEN.items():
        for done in (False, True):
            its = [one for one in some if one["talk"] is talk and one["done"] is done]
            if its:
                out.append(f"| {name} | {'finished' if done else '**not yet**'} | {len(its)} | " + " | ".join(str(sum(one["to"] == to for one in its)) for to in tos) + " |")
    waits = sorted(one["waited"] / 1000 for one in some if one["waited"] is not None)
    today = waits[len(waits) // 2] if waits else None
    out += ["", f"\"Not yet\" dropped, over {hours:.2f} h recorded; where the lamp waits today, {len(waits)} lines, it is " + (f"{today:.1f} s in the middle, {waits[-1]:.1f} at the longest" if waits else "not known how long") + ":", "",
            "| with | said to | lines | an hour | somebody went on within 7 s · 10 s | longer, s: middle · longest | over 10 s | how long isn't known | calls by its name in it |", "|---|---|---:|---:|---:|---:|---:|---:|---:|"]
    for talk, name in OPEN.items():
        for to in sorted({one["last_to"] for one in some if one["dropped"] and one["talk"] is talk}):
            its = [one for one in some if one["dropped"] and one["talk"] is talk and one["last_to"] == to]
            longer = sorted(one["longer"] if one["longer"] is not None else today or 0.0 for one in its if not one["unknown"]) or [0.0]
            out.append(f"| {name} | {to} | {len(its)} | {f'{len(its) / hours:.1f}' if hours else 'not known'} | {sum(one['on'] is not None and one['on'] <= cut_in_two.WITHIN_S * 1e6 for one in its)} · "
                       f"{sum(one['on'] is not None for one in its)} | {longer[len(longer) // 2]:.1f} · {longer[-1]:.1f} | {sum(one > 10 for one in longer)} | {sum(one['unknown'] for one in its)} | {sum(one['calls'] for one in its)} |")
    if lines:
        out.append("")
        for one in (one for one in some if one["dropped"] and one["talk"] is not False):
            clock = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
            held = "nobody knows how long" if one["longer"] is None else f"{one['longer']:.1f} s longer"
            out.append(f"{clock} to {one['last_to']}, " + ("nobody went on within 10 s" if one["on"] is None else f"the next after {one['on'] / 1e6:.1f} s, {held}, {one['calls']} calls") + (f": {one['words']} -> {one['next'] or '-'}" if words else ""))
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    said = lambda ms, line, word: (base + ms, f"x pai-call: line {line}, quiet for 400 ms, finished: {word} (asked, 300 ms)")
    to = lambda ms, line, who: (base + ms, f"x pai-call: line {line} was said to: {who} (asked, 250 ms)")
    # a: half, given to a person; b: whole, the lamp's; c: half, first a person's, in the end the lamp's; d: half, nobody's, no talk; e: half and never judged.
    journal = [said(1000, "a", "No"), to(1001, "a", "Person"), said(8000, "b", "Yes"), to(8001, "b", "Lamp"), said(20_000, "c", "No"), to(20_001, "c", "Person"), to(21_000, "c", "Lamp"),
               said(40_000, "d", "No"), to(40_001, "d", "Nobody"), said(50_000, "e", "No")]
    state = lambda ms, talk: (base + ms, "world/state", {"conversation_open": talk})
    states = [state(ms, ms < 30_000) for ms in range(0, 60_000, 1_000)]
    line = lambda ms, name, start, until=None: (base + ms, "hearing/line", {"line": name, "words": f"secret {name}", "start_us": start, **({"until_us": until} if until else {"final": True})})
    bus = states + [line(1, "a", 1, 2_000_000), line(2, "a", 1), line(3, "b", 5_000_000, 6_000_000), line(4, "b", 5_000_000), line(5, "c", 20_000_000, 21_000_000),
           line(6, "c", 20_000_000), line(7, "d", 40_000_000, 41_000_000), line(8, "d", 40_000_000)]
    some, hours = lay_out(journal, bus)
    assert [(one["done"], one["to"], one["talk"], one["dropped"], one["on"]) for one in some] == [
        (False, "Person", True, True, 3_000_000), (True, "Lamp", True, False, None), (False, "Person", True, False, None), (False, "Nobody", False, True, None)], some
    text = tell(some, hours, lines=True)
    assert "| a talk open | **not yet** | 2 | 0 | 0 | 2 |" in text and "| a talk open | finished | 1 | 1 | 0 | 0 |" in text and "| no talk open | Nobody | 1 |" in text and "| a talk open | Person | 1 | " in text and "| 1 · 1 | 4.0 · 4.0 | 0 | 0 | 0 |" in text and "secret" not in text, text
    assert "to Person, the next after 3.0 s, 4.0 s longer, 0 calls: secret a -> secret b" in tell(some, hours, True, True)
    # Rooms 16's (8190422707): the hours are those recorded, a call in the next line is seen, and so is somebody who goes on after 8 s.
    room = [state(ms, True) for ms in range(0, 7_200_001, 1_000)] + [state(9_000_000, True)]
    seven, their = [], []
    for n in range(7):
        ms = 1_800_000 + n * 600_000
        seven += [said(ms, f"p{n}", "No"), to(ms + 1, f"p{n}", "Person"), (base + ms + 9_000, f"x pai-call: line q{n} settled: called by Name after 3 ms (best hearing none)")]
        their += [line(ms, f"p{n}", ms * 1000 - 9, ms * 1000), line(ms + 1, f"p{n}", ms * 1000 - 9), line(ms + 2, f"q{n}", ms * 1000 + 8_000_000, ms * 1000 + 12_000_000), line(ms + 3, f"q{n}", ms * 1000 + 8_000_000)]
    some, hours = lay_out(seven, sorted(room + their, key=lambda row: row[0]))
    text = tell(some, hours)
    assert abs(hours - 2) < 0.01 and "| a talk open | Person | 7 | 3.5 | 0 · 7 | 12.0 · 12.0 | 7 | 0 | 7 |" in text, (hours, text)
    # And his second (8191334757): the next line has no pause of its own, with how long it sounded and without; and a page that is four seconds old says nothing.
    bare = [row for row in their if not (row[2]["line"].startswith("q") and "until_us" in row[2])]
    long = [(at, topic, {**body, "sound": {"for_ms": 4000}} if body["line"].startswith("q") else body) for at, topic, body in bare]
    assert "| a talk open | Person | 7 | 3.5 | 0 · 7 | 12.0 · 12.0 | 7 | 0 | 7 |" in tell(*lay_out(seven, sorted(room + long, key=lambda row: row[0])))
    assert "| a talk open | Person | 7 | 3.5 | 0 · 7 | 0.0 · 0.0 | 0 | 7 | 7 |" in tell(*lay_out(seven, sorted(room + bare, key=lambda row: row[0])))
    old = [row for row in room if (row[0] - base) % 600_000 == 595_000]
    assert "| not told | Person | 7 |" in tell(*lay_out(seven, sorted(old + their, key=lambda row: row[0])))
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--journal", nargs="+", default=[])
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--lines", action="store_true")
    asks.add_argument("--words", action="store_true")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.journal or not args.bus:
        asks.error("a journal and the bus of the same hours")
    changed.WANTED = ("hearing/line", "world/state")
    inside = lambda row: args.begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < args.ends
    some, hours = lay_out(sorted((row for row in finished.rows(args.journal) if inside(row)), key=lambda row: row[0]), [row for run in args.bus for row in changed.rows(run) if inside(row)])
    print(tell(some, hours, args.lines, args.words) if some else "**NO RESULT:** no line was asked both in this journal")


if __name__ == "__main__":
    main()
