#!/usr/bin/env python3
"""Somebody is done, and their line isn't over for 1.5 s and more, though no other voice was known in it: 64 of 572 answers of a night, half of the slow ones among them (Mood 2, #13270, 8241422729, 2). What kept it open?

    python3 -B -I why_still_open.py [--from HH:MM --to HH:MM] BUS ...      no model, no word printed; the lines' ids with --ids
    python3 -B -I why_still_open.py --test

Topics: hearing/line hearing/turn call/pause call/verdict. Counted are lines settled as called, with no other voice known in them (`another_voice`; `theirs` and `others_follow` of `call/pause`), whose first words as a line that is over came 1.5 s and more behind their last sound (`start_us` and `sound.for_ms` of that message): as `among.py` has it.
Put right at 9:30 on 31 December, behind the first run (0916), as its own control had failed (Mood 2, 8241670558): it had measured to the end of the turn alone, and a line over in time whose words came 5 s later was missing.
By `turn.rs` a pause is told with its words, `pai-mind` is asked, and the line ends with the block behind its "yes"; a "no" keeps it open without an end; with no answer how it sounded decides, 0.4 to 1.5 s. So the time from the last sound to the end falls apart into
  they went on      the ear had later speech in the line than its last message says: then nothing was late, the last sound is told too early
  the words         until the pause was told with its words (0.2 s of quiet are in it by nature)
  asked             until `pai-mind` said yes, no or "not known" for the first time
  "not finished"    from a first no to the yes, or to the end
  by its sound      from "not known", or from the pause where nobody was asked, to the end
  not known here    more than 1.5 s that would be left to the sound: by `turn.rs` it can't be, so this script doesn't know it, and it's nobody's piece (Hear 2, 8241856567)
  read once over    from the end of the line to its first words: the reader had them later, or the connection was gone
and each line goes to the longest of them.
Bar, set before any run: one of them holds half and more of the lines, and it's a piece for whoever has it: "asked" and "not finished" are `pai-mind`'s, "read once over" the reader's and the line out, the others the ear's. None does: they're several small ones, and nothing is built for this number. Under 20 lines: no verdict."""
import argparse, bisect, collections, datetime, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "hearing/turn", "call/pause", "call/verdict")
PARTS = ("they went on", "the words", "asked", '"not finished"', "by its sound", "read once over", "not known here")
WHOSE = {"they went on": "the ear's count", "the words": "the ear's reader", "asked": "pai-mind's", '"not finished"': "pai-mind's", "by its sound": "the ear's", "read once over": "the ear's reader, or the line out", "not known here": "nobody's yet"}


def held(bus):
    lines, clock = {}, []
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic in ("call/pause", "call/verdict") and body.get("at_us"):
            clock.append((at, at - body["at_us"] / 1000))
        if not body.get("line"):
            continue
        one = lines.setdefault(body["line"], {"told": {}, "said": collections.defaultdict(list), "paused_us": 0, "over": None, "read": None, "last": None, "other": False, "called": False, "finished": None})
        if topic == "hearing/line":
            one["other"] |= bool(body.get("another_voice"))
            if body.get("until_us") and body.get("words") and not body.get("since_name"):
                one["told"].setdefault(body["until_us"], at)
                one["finished"] = (body.get("sound") or {}).get("finished", one["finished"])
            if body.get("final"):
                one["read"] = one["read"] or at
            if body.get("final") and one["last"] is None and body.get("start_us") and (body.get("sound") or {}).get("for_ms") is not None:
                one["last"] = body["start_us"] + body["sound"]["for_ms"] * 1000
        elif topic == "hearing/turn":
            if body.get("state") == "ended":
                one["over"] = one["over"] or at
            elif body.get("state") == "pausing" and body.get("since_us"):
                one["paused_us"] = max(one["paused_us"], body["since_us"])
        elif topic == "call/pause" and (body.get("theirs") or body.get("others_follow")):
            one["other"] = True
        elif topic == "call/pause" and body.get("finished") in ("yes", "no", "not_known"):
            one["said"][body.get("until_us")].append((at, body["finished"]))
        elif topic == "call/verdict" and body.get("settled"):
            one["called"] = bool((body.get("called") or {}).get("open"))
    moments = [at for at, _ in clock]
    wall = lambda us: us / 1000 + clock[min(bisect.bisect_left(moments, one["read"]), len(clock) - 1)][1]
    out = []
    for name, one in lines.items():
        if not (one["called"] and one["read"] and one["last"] and clock) or one["other"]:
            continue
        # A turn whose end wasn't told, or told behind the words: the words end it.
        one["over"] = min(one["over"] or one["read"], one["read"])
        last, over = wall(one["last"]), one["over"]
        if one["read"] - last < 1_500:
            continue
        parts = dict.fromkeys(PARTS, 0.0)
        parts["read once over"] = one["read"] - max(over, last)
        # The last pause there was, wherever it lies: a sound behind it without a word is no speech of theirs, and the mind had still been asked.
        pause = max(one["told"], default=None)
        later = wall(max(one["paused_us"], pause or 0))
        begins = last
        if over <= last:
            begins = over = last
        elif later - last > 300:
            parts["they went on"], begins = later - last, later
        told = one["told"].get(pause)
        answers = [row for row in one["said"].get(pause, []) if row[0] <= over + 100]
        if told is None or told > over:
            parts["by its sound"] = max(0, over - begins)
        else:
            parts["the words"] = max(0, told - begins)
            first = answers[0] if answers else None
            if first is None:
                parts["by its sound"] = over - told
            else:
                parts["asked"] = first[0] - told
                # A "no" may come behind "not known" as well: from there on it's the mind's.
                no = next((at for at, what in answers if what == "no"), None)
                parts['"not finished"'] = max(0, over - no) if no else 0
                parts["by its sound"] = max(0, (no or over) - first[0])
        if parts["by its sound"] > 1_600:
            parts["not known here"], parts["by its sound"] = parts["by its sound"], 0.0
        # What lies before the last sound is no waiting: a pause told and asked before it.
        extra = sum(parts.values()) - (one["read"] - last)
        for part in ("the words", "asked", '"not finished"'):
            cut = min(parts[part], max(0, extra))
            parts[part], extra = parts[part] - cut, extra - cut
        out.append({"line": name, "ms": one["read"] - last, "parts": parts, "noes": sum(what == "no" for _, what in answers), "sounded": one["finished"]})
    return out


def report(rows, ids=False, out=print):
    out(f"{len(rows)} lines, the wait in the middle {statistics.median(row['ms'] for row in rows) / 1000:.1f} s\n" if rows else "no such line\n")
    out("| the longest part | lines | of 100 | that part, s in the middle | whose |\n|---|---:|---:|---:|---|")
    by = collections.defaultdict(list)
    for row in rows:
        by[max(PARTS, key=row["parts"].get)].append(row)
    for part in PARTS:
        its = by[part]
        if its:
            out(f"| {part} | {len(its)} | {100 * len(its) / len(rows):.0f} | {statistics.median(row['parts'][part] for row in its) / 1000:.1f} | {WHOSE[part]} |")
    if rows:
        out("\nseconds of all the waits together: " + " · ".join(f"{part} {sum(row['parts'][part] for row in rows) / 1000:.0f}" for part in PARTS))
        noes = [row["noes"] for row in rows if row["noes"]]
        out(f"told \"not finished\" at least once at the last pause: {len(noes)}, the most often {max(noes, default=0)} times")
    if ids:
        for row in sorted(rows, key=lambda row: -row["ms"]):
            out(f"{row['line']} {row['ms'] / 1000:.1f} s: " + " · ".join(f"{part} {ms / 1000:.1f}" for part, ms in row["parts"].items() if ms >= 50))
    most = max(PARTS, key=lambda part: len(by[part]))
    out("\n**" + ("under 20 lines: no verdict" if len(rows) < 20 else f"one cause, {most}, {WHOSE[most]}" if 2 * len(by[most]) >= len(rows) else "several small ones: nothing is built for this number") + f": {len(by[most])} of {len(rows)}**")


def test():
    us = lambda ms: (ms + 50_000) * 1000
    line = lambda at, name, **more: (at, "hearing/line", {"line": name, "start_us": us(1_000), **more})
    turn = lambda at, name, state, since=0: (at, "hearing/turn", {"line": name, "state": state, "since_us": us(since)})
    says = lambda at, name, until, what: (at, "call/pause", {"line": name, "until_us": us(until), "finished": what, "at_us": us(at)})
    called = lambda at, name: (at, "call/verdict", {"line": name, "settled": True, "called": {"open": True}, "at_us": us(at)})
    over = lambda at, name, ms: [turn(at, name, "ended"), line(at + 10, name, final=True, words="a secret", sound={"for_ms": ms}), called(at + 20, name)]
    pause = lambda at, name, until: line(at, name, until_us=us(until), words="a secret")
    no = [pause(3_400, "no", 3_000), says(3_410, "no", 3_000, "asked"), says(3_700, "no", 3_000, "no"), says(6_000, "no", 3_000, "yes"), *over(6_020, "no", 2_000)]
    slow = [pause(3_400, "slow", 3_000), says(5_400, "slow", 3_000, "yes"), *over(5_420, "slow", 2_000)]
    late = [pause(5_000, "late", 3_000), says(5_100, "late", 3_000, "yes"), *over(5_120, "late", 2_000)]
    sound = [turn(3_300, "sound", "pausing", 3_000), *over(4_600, "sound", 2_000)]
    on = [turn(5_300, "on", "pausing", 5_000), pause(5_300, "on", 5_000), says(5_400, "on", 5_000, "yes"), *over(5_420, "on", 2_000)]
    soon = [pause(3_400, "soon", 3_000), says(3_500, "soon", 3_000, "yes"), *over(3_520, "soon", 2_000)]
    other = [line(3_300, "other", another_voice=True), *over(9_000, "other", 2_000)]
    theirs = [(3_300, "call/pause", {"line": "theirs", "until_us": us(3_000), "finished": "yes", "theirs": [0, 2], "at_us": us(3_300)}), *over(9_000, "theirs", 2_000)]
    # Over in time, and its words come five seconds later.
    gone = [pause(3_400, "gone", 3_000), says(3_500, "gone", 3_000, "yes"), turn(3_520, "gone", "ended"), line(8_520, "gone", final=True, words="a secret", sound={"for_ms": 2_000}), called(8_600, "gone")]
    # A sound without a word 0.4 s behind the pause; the mind had said no to the pause, and that held it.
    stir = [pause(3_400, "stir", 3_000), says(3_500, "stir", 3_000, "no"), *over(7_900, "stir", 2_400)]
    odd = [pause(3_400, "odd", 3_000), says(3_500, "odd", 3_000, "not_known"), *over(7_900, "odd", 2_000)]
    rows = held([*stir, *odd, *no, *slow, *late, *sound, *on, *soon, *other, *theirs, *gone])
    found = {row["line"]: max(PARTS, key=row["parts"].get) for row in rows}
    assert found == {"no": '"not finished"', "slow": "asked", "late": "the words", "sound": "by its sound", "on": "they went on", "gone": "read once over", "stir": '"not finished"', "odd": "not known here"}, found
    assert all(abs(sum(row["parts"].values()) - row["ms"]) < 1 for row in rows), rows
    said = []
    report(rows, out=said.append)
    assert "under 20 lines" in said[-1] and "secret" not in "".join(said)
    report([row for row in rows if row["line"] == "no"] * 12 + rows * 2, out=said.append)
    assert "one cause, \"not finished\", pai-mind's: 16 of 28" in said[-1], said[-1]
    report(rows * 5, out=said.append)
    assert "several small ones" in said[-1]
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--ids", action="store_true"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED, every = TOPICS, []
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.bus:
        rows = [row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)]
        missing = set(TOPICS) - {topic for _, topic, _ in rows}
        if missing:
            sys.exit(f"{os.path.basename(name.rstrip('/'))}: no {', '.join(sorted(missing))}: NOT COUNTED")
        every += held(rows)
    report(every, given.ids)


if __name__ == "__main__":
    main()
