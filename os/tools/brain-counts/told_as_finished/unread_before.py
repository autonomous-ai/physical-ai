#!/usr/bin/env python3
"""Somebody speaks and no word of it can be read; a moment later comes a line with words. The judge isn't told of the first. How often is that so, and whom was the second one for?

    python3 -B -I unread_before.py --journal FILE... --bus BUS... [--from HH:MM] [--to HH:MM]      FILE and BUS as given_away.py; no model, no word printed
    python3 -B -I unread_before.py --test

By `Heard::of` in `for_me.rs` a line without words is left out of "said before". Would one sentence about it help or harm? (#13165, 30 Dec; Hearing, Builder 4, Reviewer 6.)
Counted is each line that was read and settled, with a talk told as open as it began, and an unread one that ended within 5 s before it:
1. for each hour recorded, and whom it was settled as said to: by its name, for the lamp without it, for somebody else. The verdict is the lamp's own, so it isn't always right.
   Beside it the same of *all* lines in an open talk: only against that does it say whether an unread one stands before others' lines more than before the lamp's.
   Once for any unread line, once for those the ears held for a person's (80 of 100 and more), once for those begun over the lamp's own voice.
2. of the lines for the lamp that had three "not yet" and more: how many had an unread one before them (Reviewer 6's).
Set before the first run, on the lines without its name, the ears' 80: over 6 an hour, or a larger share before others' lines than before the lamp's, and nothing is told of it.
Under 10 lines for the lamp with one before them, the share is no verdict."""
import argparse, bisect, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict", "world/state", "speaker/played")
WITHIN_MS, PAGE_MS, SURE, SOUNDS, AROUND_MS = 5_000, 3_000, 80, 0.02, 600_000
TO = ("by its name", "for the lamp, no name", "for somebody else")
KINDS = ("any unread line", "held for a person's", "over its own voice")


def on_the_records_clock(bus):
    """A line's own times are the lamp's clock, and that begins anew with each start of the machine: so the way from it to the record's is taken from the messages around each one, the
    shortest within ten minutes. One for the whole day lost 54 of 69 lines of a morning (29 Dec, held against `given_away.py`)."""
    ways = [(at, at - body["start_us"] / 1000) for at, topic, body in bus if topic == "hearing/line" and body.get("start_us")]
    times = [at for at, _ in ways]

    def way(at):
        near = ways[bisect.bisect_left(times, at - AROUND_MS):bisect.bisect_right(times, at + AROUND_MS)]
        # A start of the machine in between: only those on this side of it, whose way is about this one's.
        own = min(near, key=lambda one: abs(one[0] - at))[1] if near else None
        return min((one for _, one in near if abs(one - own) <= AROUND_MS), default=None)
    return way


def lay_out(bus, journal):
    bus = sorted(bus, key=lambda row: row[0])
    way = on_the_records_clock(bus)
    heard, verdict, pages, played, hours, before = {}, {}, [], [], 0.0, None
    for at, topic, body in bus:
        hours += (at - before) / 3_600_000 if before is not None and at - before <= 60_000 else 0
        before = at
        if topic == "hearing/line" and body.get("line") and body.get("start_us"):
            if body.get("final"):
                start = body["start_us"] / 1000 + way(at)
                one = heard.setdefault(body["line"], {"start": start, "end": start + (body.get("sound") or {}).get("for_ms", 0), "words": False, "sure": None})
                one["words"] |= bool(body.get("words"))
                one["sure"] = body.get("person_sure", one["sure"])
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            called = body.get("called") or {}
            verdict[body["line"]] = TO[2] if not called.get("open") else TO[0] if called.get("why") == "name" else TO[1]
        elif topic == "world/state":
            pages.append((at, body.get("conversation_open")))
        elif topic == "speaker/played" and (body.get("level") or 0) > SOUNDS and (its := way(at)) is not None:
            played.append((body.get("start_us", 0) / 1000 + its, body.get("end_us", 0) / 1000 + its))
    noes = collections.Counter(found[1] for _, text in journal if (found := finished.SAID.search(text)) and found[3] == "No")
    played.sort()
    begins, told_at = [one[0] for one in played], [at for at, _ in pages]
    unread, out = [], []
    for name, one in sorted(heard.items(), key=lambda row: row[1]["start"]):
        if not one["words"]:
            some = played[max(0, bisect.bisect_right(begins, one["start"]) - 5):bisect.bisect_right(begins, one["start"])]
            unread.append((one["end"], (one["sure"] or 0) >= SURE, any(ends >= one["start"] for _, ends in some)))
            continue
        page = bisect.bisect_right(told_at, one["start"]) - 1
        fresh = page >= 0 and one["start"] - told_at[page] <= PAGE_MS
        near = [kind for kind in unread[-20:] if one["start"] - WITHIN_MS <= kind[0] <= one["start"]]
        if name in verdict and fresh and pages[page][1]:
            out.append({"to": verdict[name], "noes": noes[name], "near": (bool(near), any(sure for _, sure, _ in near), any(over for _, _, over in near))})
    return out, hours, len(unread)


def tell(some, hours, unread):
    out = [f"{len(some)} lines read and settled with a talk open, {unread} without a word, {hours:.2f} h recorded", "", "| an unread one within 5 s before it | " + " | ".join(TO) + " | without its name, an hour |", "|---|" + "---:|" * 4]
    every = {to: sum(one["to"] == to for one in some) for to in TO}
    out.append("| *all lines* | " + " | ".join(str(every[to]) for to in TO) + f" | {(every[TO[1]] + every[TO[2]]) / hours if hours else 0:.1f} |")
    share = lambda n, of: f"{n} ({100 * n / of:.0f} of 100)" if of else str(n)
    its = {}
    for n, kind in enumerate(KINDS):
        its[n] = {to: sum(one["to"] == to and one["near"][n] for one in some) for to in TO}
        out.append(f"| {kind} | " + " | ".join(share(its[n][to], every[to]) for to in TO) + f" | {(its[n][TO[1]] + its[n][TO[2]]) / hours if hours else 0:.1f} |")
    lamps, others = its[1][TO[1]], its[1][TO[2]]
    rate = (lamps + others) / hours if hours else 0
    if rate > 6:
        word = f"MISSED: {rate:.1f} an hour, over 6: nothing is told of it"
    elif lamps < 10:
        word = f"NO VERDICT on the share: {lamps} lines for the lamp, under 10; {rate:.1f} an hour, at most 6"
    else:
        word = "HELD" if lamps * every[TO[2]] >= others * every[TO[1]] else "MISSED: it stands before others' lines more often than before the lamp's"
    long = [one for one in some if one["to"] != TO[2] and one["noes"] >= 3]
    return "\n".join(out + ["", word, "", f"for the lamp, with three \"not yet\" and more: {len(long)}, an unread one before {sum(one['near'][0] for one in long)} of them; with fewer: "
                            f"{sum(one['to'] != TO[2] and one['noes'] < 3 for one in some)}, before {sum(one['to'] != TO[2] and one['noes'] < 3 and one['near'][0] for one in some)}"])


def test():
    base = 1_798_000_000_000
    line = lambda ms, name, start, words=None, sure=90: (base + ms, "hearing/line", {"line": name, "final": True, "start_us": start * 1000, "words": words, "person_sure": sure, "sound": {"for_ms": 1000}})
    says = lambda ms, name, why: (base + ms, "call/verdict", {"line": name, "settled": True, "called": {"open": why is not None, "why": why}})
    bus = [(base + ms, "world/state", {"conversation_open": ms < 60_000}) for ms in range(0, 3_600_001, 1000)] + [(base, "speaker/played", {"start_us": 9_000_000, "end_us": 10_500_000, "level": 0.5})]
    bus += [line(1, "clock", 1, None, 10), line(11_000, "u", 10_000), line(14_000, "a", 13_000, "secret"), says(14_500, "a", "for_me"), line(21_500, "b", 20_500, "secret"), says(22_000, "b", None),
            line(31_000, "v", 30_000, None, 40), line(33_000, "c", 32_000, "secret"), says(33_500, "c", None), line(41_000, "d", 40_000, "secret"), says(41_500, "d", "name"),
            line(101_000, "w", 100_000), line(103_000, "e", 102_000, "secret"), says(103_500, "e", None)]
    journal = [(base + 14_000 + n, f"x pai-call: line a, quiet for {n} ms, finished: No (asked, 300 ms)") for n in range(3)]
    some, hours, unread = lay_out(bus, journal)
    assert [(one["to"], one["near"], one["noes"]) for one in some] == [(TO[1], (True, True, True), 3), (TO[2], (False,) * 3, 0), (TO[2], (True, False, False), 0), (TO[0], (False,) * 3, 0)], some
    text = tell(some, hours, unread)
    assert "| *all lines* | 1 | 1 | 2 | 3.0 |" in text and "| any unread line | 0 (0 of 100) | 1 (100 of 100) | 1 (50 of 100) | 2.0 |" in text and "NO VERDICT" in text and "secret" not in text, text
    assert "three \"not yet\" and more: 1, an unread one before 1 of them; with fewer: 1, before 0" in text, text
    assert "MISSED: 7.0 an hour" in tell(some * 7, hours, 1) and "\nHELD\n" in tell(some * 12, hours * 12, 1), tell(some * 12, hours * 12, 1)
    assert "stands before others' lines" in tell(some * 10 + [{"to": TO[1], "near": (False,) * 3, "noes": 0}] * 200 + [{"to": TO[2], "near": (True,) * 3, "noes": 0}] * 20, 10, 1)
    # The machine began anew in the middle of the day: its clock runs from nought again, and both halves still count.
    anew = [(at + 3_600_000, topic, body) for at, topic, body in bus]
    aside = lambda body: {**body, **{key: body[key] + 7_200_000_000 for key in ("start_us", "end_us") if key in body}, **({"line": body["line"] + "0"} if "line" in body else {})}
    both, hours, _ = lay_out([(at, topic, aside(body)) for at, topic, body in bus] + anew, journal)
    assert (len(both), sum(one["near"][0] for one in both), round(hours)) == (2 * len(some), 2 * sum(one["near"][0] for one in some), 2), both
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--journal", nargs="+", default=[])
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.journal or not args.bus:
        asks.error("a journal and the bus of the same hours")
    changed.WANTED = TOPICS
    inside = lambda row: args.begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < args.ends
    bus = [row for run in args.bus for row in changed.rows(run) if inside(row)]
    seen = collections.Counter(topic for _, topic, _ in bus)
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in TOPICS))
    if not all(seen[topic] for topic in TOPICS):
        sys.exit("**NO RESULT:** one of the topics isn't in the record")
    print(tell(*lay_out(bus, [row for row in finished.rows(args.journal) if inside(row)])))


if __name__ == "__main__":
    main()
