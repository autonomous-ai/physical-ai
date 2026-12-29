#!/usr/bin/env python3
"""Half a sentence that isn't finished is judged "to somebody else", and with that nobody waits for its end. How often, to whom, and what would it cost to wait?

    python3 -B -I given_away.py --journal FILE... --bus BUS... [--from HH:MM] [--to HH:MM] [--lines [--words]]      FILE and BUS as cut_in_two.py; BUS with world/state too
    python3 -B -I given_away.py --test

By `call.rs` a "not yet" about words that were said to somebody else is told as "not known": nobody is asked again, and how it sounded ends the line. For each line of which the
judge said whether they had finished *and* whom it was for, both at a pause, by the first word of each:
1. whom it was said to, of those not finished yet and of those finished, with a talk open or not. *If halves are given away more often than whole ones, the judge doesn't know that they
   aren't through.*
2. the price of waiting: the lines that ended with their "not yet" dropped, an hour, by whom they were said to; and in how many somebody went on within 7 s, which is what waiting is for.
`--lines` names each dropped one with a talk open, by its moment; `--words` with its words, for lists we played and nothing else."""
import argparse, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, cut_in_two, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TO = re.compile(r"pai-call: line (\S+) was said to: (\w+) \(asked")
OPEN = {True: "a talk open", False: "no talk open", None: "not told"}


def lay_out(journal, bus):
    first, yes, whom, states = {}, set(), collections.defaultdict(list), []
    for at, text in journal:
        if found := finished.SAID.search(text):
            line, quiet, word, took = found.groups()
            if word in ("Yes", "No"):
                first.setdefault(line, (word == "Yes", at - int(took) - int(quiet)))
            if word == "Yes":
                yes.add(line)
        elif found := TO.search(text):
            whom[found[1]].append(found[2])
    finals, last = {}, {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic == "world/state":
            states.append((at, body.get("conversation_open")))
        elif topic == "hearing/line" and body.get("final") and body.get("words"):
            finals.setdefault(body["line"], (at, body))
        elif topic == "hearing/line" and body.get("until_us"):
            last[body["line"]] = body["until_us"]
    begun = sorted((body.get("start_us", 0), name) for name, (_, body) in finals.items())
    out, n, talk = [], 0, None
    for name, (done, word_at) in sorted(first.items(), key=lambda one: one[1][1]):
        while n < len(states) and states[n][0] <= word_at:
            talk, n = states[n][1], n + 1
        if name not in whom:
            continue
        on = next((start - last[name] for start, other in begun if name in last and other != name and last[name] < start <= last[name] + cut_in_two.WITHIN_S * 1e6), None)
        next_words = next((finals[other][1]["words"] for start, other in begun if on is not None and start == last[name] + on), None)
        out.append({"at": word_at, "done": done, "to": whom[name][0], "last_to": whom[name][-1], "talk": talk, "dropped": not done and name not in yes and whom[name][-1] != "Lamp", "on": on,
                    "words": finals.get(name, (0, {}))[1].get("words"), "next": next_words})
    return out


def tell(some, lines=False, words=False):
    tos = sorted({one["to"] for one in some}, key=lambda to: (to != "Lamp", to))
    out = [f"{len(some)} lines asked both", "", "| with | at the first look | lines | " + " | ".join(f"said to: {to}" for to in tos) + " |", "|---|---|---:|" + "---:|" * len(tos)]
    for talk, name in OPEN.items():
        for done in (False, True):
            its = [one for one in some if one["talk"] is talk and one["done"] is done]
            if its:
                out.append(f"| {name} | {'finished' if done else '**not yet**'} | {len(its)} | " + " | ".join(str(sum(one["to"] == to for one in its)) for to in tos) + " |")
    hours = (max(one["at"] for one in some) - min(one["at"] for one in some)) / 3_600_000 if len(some) > 1 else 0
    out += ["", f"\"Not yet\" dropped, over {hours:.1f} h:", "", "| with | said to | lines | an hour | somebody went on within 7 s |", "|---|---|---:|---:|---:|"]
    for talk, name in OPEN.items():
        for to in sorted({one["last_to"] for one in some if one["dropped"] and one["talk"] is talk}):
            its = [one for one in some if one["dropped"] and one["talk"] is talk and one["last_to"] == to]
            out.append(f"| {name} | {to} | {len(its)} | {len(its) / hours if hours else 0:.1f} | {sum(one['on'] is not None for one in its)} |")
    if lines:
        out.append("")
        for one in (one for one in some if one["dropped"] and one["talk"] is not False):
            clock = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
            out.append(f"{clock} to {one['last_to']}, " + ("nobody went on" if one["on"] is None else f"the next after {one['on'] / 1e6:.1f} s") + (f": {one['words']} -> {one['next'] or '-'}" if words else ""))
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    said = lambda ms, line, word: (base + ms, f"x pai-call: line {line}, quiet for 400 ms, finished: {word} (asked, 300 ms)")
    to = lambda ms, line, who: (base + ms, f"x pai-call: line {line} was said to: {who} (asked, 250 ms)")
    # a: half, given to a person; b: whole, the lamp's; c: half, first a person's, in the end the lamp's; d: half, nobody's, no talk; e: half and never judged.
    journal = [said(1000, "a", "No"), to(1001, "a", "Person"), said(8000, "b", "Yes"), to(8001, "b", "Lamp"), said(20_000, "c", "No"), to(20_001, "c", "Person"), to(21_000, "c", "Lamp"),
               said(40_000, "d", "No"), to(40_001, "d", "Nobody"), said(50_000, "e", "No")]
    state = lambda ms, talk: (base + ms, "world/state", {"conversation_open": talk})
    line = lambda ms, name, start, until=None: (base + ms, "hearing/line", {"line": name, "words": f"secret {name}", "start_us": start, **({"until_us": until} if until else {"final": True})})
    bus = [state(0, True), state(30_000, False), line(1, "a", 1, 2_000_000), line(2, "a", 1), line(3, "b", 5_000_000, 6_000_000), line(4, "b", 5_000_000), line(5, "c", 20_000_000, 21_000_000),
           line(6, "c", 20_000_000), line(7, "d", 40_000_000, 41_000_000), line(8, "d", 40_000_000)]
    some = lay_out(journal, bus)
    assert [(one["done"], one["to"], one["talk"], one["dropped"], one["on"]) for one in some] == [
        (False, "Person", True, True, 3_000_000), (True, "Lamp", True, False, None), (False, "Person", True, False, None), (False, "Nobody", False, True, None)], some
    text = tell(some, lines=True)
    assert "| a talk open | **not yet** | 2 | 0 | 0 | 2 |" in text and "| a talk open | finished | 1 | 1 | 0 | 0 |" in text and "| no talk open | Nobody | 1 |" in text and "secret" not in text, text
    assert "to Person, the next after 3.0 s: secret a -> secret b" in tell(some, True, True)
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
    some = lay_out(sorted((row for row in finished.rows(args.journal) if inside(row)), key=lambda row: row[0]), [row for run in args.bus for row in changed.rows(run) if inside(row)])
    print(tell(some, args.lines, args.words) if some else "**NO RESULT:** no line was asked both in this journal")


if __name__ == "__main__":
    main()
