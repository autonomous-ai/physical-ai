#!/usr/bin/env python3
"""Somebody speaks into the lamp's answer, the mind says after half a line "that's for somebody else", and the lamp talks on. Were half a line to a person not told so in an open talk, what would it win and cost?

    python3 -B -I silent_for_them.py --run BUS JOURNAL [--run BUS JOURNAL ...] [--from HH:MM] [--to HH:MM]      BUS as changed.py, JOURNAL as finished.py: pai-mind's of the same hours
    python3 -B -I silent_for_them.py --test

Builder 4's (#13165, 8199919946). Counted is each line that began over the lamp's own voice and of which `call/pause` said `to_others: true` before it was settled: at that word `pai-speak` goes on.
  reached      a talk was told as open, and the word before it was "to a person": the lines the step would keep quiet for, and no others (`Pause::is_let_go`)
  not reached  given to a radio, the phone or themselves, or no talk open
For each, by the record as it was:
  in the end   settled as the lamp's, or somebody else's
  longer       from that word to the settled verdict: for so long it would have stayed silent and didn't
  behind them  from their last sound to that verdict: the part of it in which nobody spoke any more
Bars, Builder 4's: of the four `Sounds` names at least 2 reached · where the line was somebody else's, no more than 0.5 s of silence behind them.
Said before the run: a whole sentence takes 0.58 s from its last sound to the line's end at the best (Touch, 8192210862), so 0.5 can't be held by any build. So 1 s stands beside it; whose bar it is says which.
A limit: these records are from before half a line was waited for (`cc6a036295`). Where the judge had last said "not yet", a line would be open longer than here, 1.1 s in the middle and 2.6 at the most by
Reviewer 6's count; those are marked."""
import argparse, bisect, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, finished, unread_before

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/pause", "call/verdict", "world/state", "speaker/played")
TO = re.compile(r"pai-call: line (\S+) was said to: (\w+) \(asked")
SOUNDS, PAGE_MS, VOICE_MS = 0.02, 3_000, 300


def lay_out(bus, journal):
    bus = sorted(bus, key=lambda row: row[0])
    way = unread_before.on_the_records_clock(bus)
    lines, pages, played = {}, [], []
    for at, topic, body in bus:
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("start_us"):
            its = way(at)
            one = lines.setdefault(name, {"start": body["start_us"] / 1000 + its, "last": None, "word": None, "settled": None, "lamp": None})
            if body.get("until_us"):
                one["last"] = max(one["last"] or 0, body["until_us"] / 1000 + its)
            elif body.get("final"):
                one["last"] = max(one["last"] or 0, body["start_us"] / 1000 + its + ((body.get("sound") or {}).get("for_ms") or 0))
        elif topic == "call/pause" and name in lines and body.get("to_others") is True and lines[name]["word"] is None and lines[name]["settled"] is None:
            lines[name]["word"] = at
        elif topic == "call/verdict" and name in lines and body.get("settled") and lines[name]["settled"] is None:
            lines[name].update(settled=at, lamp=bool((body.get("called") or {}).get("open")))
        elif topic == "world/state":
            pages.append((at, body.get("conversation_open")))
        elif topic == "speaker/played" and (body.get("level") or 0) > SOUNDS and (its := way(at)) is not None:
            played.append((body.get("start_us", 0) / 1000 + its, body.get("end_us", 0) / 1000 + its))
    whom, said = collections.defaultdict(list), collections.defaultdict(list)
    for at, text in journal:
        if found := TO.search(text):
            whom[found[1]].append((at, found[2]))
        elif found := finished.SAID.search(text):
            said[found[1]].append((at, found[3]))
    played.sort()
    begins, told = [one[0] for one in played], [at for at, _ in pages]
    out = []
    for name, one in sorted(lines.items(), key=lambda row: row[1]["start"]):
        if one["word"] is None or one["settled"] is None:
            continue
        near = played[max(0, bisect.bisect_right(begins, one["start"]) - 50):bisect.bisect_right(begins, one["start"])]
        if not any(ends >= one["start"] - VOICE_MS for _, ends in near):
            continue
        page = bisect.bisect_right(told, one["word"]) - 1
        talk = pages[page][1] if page >= 0 and one["word"] - told[page] <= PAGE_MS else None
        # The journal is written as the word goes out: give it a moment.
        to = next((word for at, word in reversed(whom[name]) if at <= one["word"] + 100), "not in the journal")
        last = next((word for _, word in reversed(said[name])), None)
        out.append({"at": one["start"], "to": to, "talk": talk, "reached": talk is True and to == "Person", "lamp": one["lamp"], "longer": one["settled"] - one["word"], "behind": max(0, one["settled"] - one["last"]), "open": last == "No"})
    return out


def tell(some):
    middle = lambda values: f"{sorted(values)[len(values) // 2] / 1000:.1f} · {max(values) / 1000:.1f}" if values else "–"
    out = [f"{len(some)} lines begun over its voice and told as somebody else's before they were settled", "", "| | in the end | lines | longer silent, s: middle · longest | behind their last sound, s: middle · longest | over 0.5 s | over 1 s | last word \"not yet\" |", "|---|---|---:|---:|---:|---:|---:|---:|"]
    for reached in (True, False):
        for lamp in (True, False):
            its = [one for one in some if one["reached"] is reached and one["lamp"] is lamp]
            out.append(f"| {'reached' if reached else 'not reached'} | {'the lamp' if lamp else 'somebody else'} | {len(its)} | {middle([one['longer'] for one in its])} | {middle([one['behind'] for one in its])} | {sum(one['behind'] > 500 for one in its)} | {sum(one['behind'] > 1000 for one in its)} | {sum(one['open'] for one in its)} |")
    why = collections.Counter("no talk open" if one["talk"] is False else "talk not told" if one["talk"] is None else f"to: {one['to']}" for one in some if not one["reached"])
    out += ["", "not reached, why: " + (", ".join(f"{name} {n}" for name, n in why.most_common()) or "none"), ""]
    for one in some:
        if one["lamp"]:
            clock = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
            out.append(f"{clock}, the lamp's in the end: {'REACHED' if one['reached'] else 'not reached'}, to {one['to']}, a talk open: {({True: 'yes', False: 'no', None: 'not told'})[one['talk']]}, told for others {one['longer'] / 1000:.1f} s before it was settled")
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    row = lambda ms, topic, **body: (base + ms, topic, body)

    def line(n, talk, lamp, over=True):
        at, name = n * 20_000, f"l{n}"
        return [row(at - 1000, "world/state", conversation_open=talk), row(at + 1, "hearing/line", line=name, start_us=at * 1000 + 1000), *([row(at + 5, "speaker/played", start_us=(at - 900) * 1000, end_us=(at + 100) * 1000, level=0.4)] if over else []),
                row(at + 1000, "world/state", conversation_open=talk), row(at + 1500, "hearing/line", line=name, start_us=at * 1000 + 1000, until_us=(at + 1000) * 1000), row(at + 1800, "call/pause", line=name, to_others=True, finished="not_known"),
                row(at + 3000, "hearing/line", line=name, start_us=at * 1000 + 1000, final=True, sound={"for_ms": 2499}), row(at + 3200, "call/verdict", line=name, settled=True, called={"open": lamp})]
    bus = line(1, True, True) + line(2, True, False) + line(3, True, False) + line(4, False, False) + line(5, True, True, over=False)
    says = lambda n, who: (base + n * 20_000 + 1799, f"x pai-call: line l{n} was said to: {who} (asked, 300 ms)")
    journal = [says(1, "Person"), says(2, "Person"), says(3, "Radio"), says(4, "Person"), (base + 41_795, "x pai-call: line l2, quiet for 300 ms, finished: No (asked, 300 ms)")]
    some = lay_out(bus, journal)
    assert [(one["reached"], one["lamp"], one["longer"], one["open"]) for one in some] == [(True, True, 1400, False), (True, False, 1400, True), (False, False, 1400, False), (False, False, 1400, False)], some
    assert all(690 <= one["behind"] <= 710 for one in some), some
    text = tell(some)
    assert "| reached | somebody else | 1 | 1.4 · 1.4 | 0.7 · 0.7 | 1 | 0 | 1 |" in text and "to: Radio 1" in text and "no talk open 1" in text and "REACHED, to Person, a talk open: yes, told for others 1.4 s" in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--run", nargs=2, action="append", default=[], metavar=("BUS", "JOURNAL"))
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.run:
        asks.error("a list's bus and its journal, or a day's")
    changed.WANTED = TOPICS
    inside = lambda at: args.begins <= datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M") < args.ends
    some = []
    for n, (bus, journal) in enumerate(args.run, 1):
        rows = [row for row in changed.rows(bus) if inside(row[0])]
        words = sorted((row for row in finished.rows([journal]) if inside(row[0])), key=lambda row: row[0])
        # A record without one of them has no such line for that reason alone: 22 of 23 lists said 0 so (print 3624).
        seen = collections.Counter(topic for _, topic, _ in rows)
        missing = [topic for topic in TOPICS if not seen[topic]] + ([] if words else ["the journal"])
        if missing:
            print(f"run {n}: **NOT COUNTED**, missing: {', '.join(missing)}")
            continue
        its = lay_out(rows, words)
        lost = sum(one["to"] == "not in the journal" for one in its)
        print(f"run {n}: {len(its)} lines{f', {lost} not in the journal' if lost else ''} ({seen['speaker/played']} of its own voice, {sum(topic == 'call/pause' and body.get('to_others') is True for _, topic, body in rows)} words that they're for others)")
        some += its
    if not some or 2 * sum(one["to"] == "not in the journal" for one in some) > len(some):
        sys.exit("**NO RESULT:** no such line, or the journals don't fit the records")
    print()
    print(tell(some))


if __name__ == "__main__":
    main()
