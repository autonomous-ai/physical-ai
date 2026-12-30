#!/usr/bin/env python3
"""The ear holds a noise for a person's once it has turned it up. Held against what the same model hears of it as it is, which lines stay a person's? A second script for the PM's find
(#13165, 8200216396), written without looking into the first.

    python3 -B -I heard_unlifted.py [--alone BUS HH:MM HH:MM ...] [--said CASES BUS ...] [--day BUS HH:MM HH:MM ...]      each may stand more than once; no model, no word printed
    python3 -B -I heard_unlifted.py --sheet FILE --day BUS HH:MM HH:MM ...      writes FILE, for a person's eyes on this Mac alone: it holds words
    python3 -B -I heard_unlifted.py --marks LN?... --day BUS HH:MM HH:MM ...     the same lines with that person's marks
    python3 -B -I heard_unlifted.py --test

`person_sure` lifts each quiet second to -54 dBFS (`ears/src/somebody.rs`, without a limit since `5ac560f834`); `ears/classes` hears the room as it is, twice a second, `scores.speech`.
For each line, once, by its first end with words: `sure`, and `heard`, the highest speech of the windows that touch it and were told before that end was.
  today   nobody's under 50 by `sure`
  both    the odds of the two multiplied, nobody's under 50 (the PM's sum). A 100 stays a person's, as no odds bring it down. With no window it's as today: `ears/classes` says nothing over the lamp's voice
  heard   by `heard` alone, to see what the lift is there for
Groups: nobody there · said, where the words read are at least half of those played, so that a scrap beside our voice isn't counted for ours; those at 8 dB and less apart, and each list by itself ·
by day: called with "lamp" written, surely a person's · settled as the lamp's else · five words and more, near and far (under 8 dB).
**What the first script had no row for: the call by a real person, and the softest list alone.** The lift was built as 74 of 80 sentences at -65 dBFS were noises to the model without it.
**The sheet:** of the lines by day that the lamp took for its own without its name, those that this way would lose and today doesn't, and as many of the others, in the order of the day and not told apart. Each with
what was said in the minute before it, by whom. Whoever reads it marks each: L meant for the lamp, N not, ? can't tell. Builder 4 wants it read before this way is laid (8207229722): how many were rightly the lamp's.
Set before anybody reads: of the ones it would lose at most 1 L and it may be laid; 3 and more and not like this; between them ten says. More than a third "?" and there is no verdict.
Bars, the PM's, set before: nobody there, 95 of 100 nobody's · said, at most 1 in 200 lost that today keeps, none of them a call · by day from afar at most half of the five-word lines gone.
Mine beside them: no call with "lamp" written lost by day, and none of the softest list."""
import argparse, bisect, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, second_lines

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict", "ears/classes")
SOFT_DB = 8


def both(sure, heard):
    if heard is None or sure >= 1:
        return sure
    top = sure * heard
    return top / (top + (1 - sure) * (1 - heard)) if top else 0.0


def lines_of(bus):
    lines, windows, to = {}, [], {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "ears/classes" and body.get("status") == "scored":
            windows.append((body["window"]["start_us"], body["window"]["end_us"], at, body["scores"]["speech"]))
        elif topic == "hearing/line" and name and body.get("final") and body.get("words") and name not in lines:
            sound = body.get("sound") or {}
            lines[name] = {"at": at, "start": body["start_us"], "end": body["start_us"] + (sound.get("for_ms") or 0) * 1000, "words": body["words"], "sure": body.get("person_sure"), "db": sound.get("over_room_db"), "ms": sound.get("for_ms") or 0}
        elif topic == "call/verdict" and name and body.get("settled"):
            to[name] = bool((body.get("called") or {}).get("open"))
    # In the order they were told: the lamp's clock begins anew with it, so only windows told about then are looked at.
    windows.sort(key=lambda one: one[2])
    told = [one[2] for one in windows]
    out = []
    for name, one in lines.items():
        if one["sure"] is None:
            out.append({**one, "line": name, "heard": None, "lamp": to.get(name)})
            continue
        near = windows[bisect.bisect_left(told, one["at"] - one["ms"] - 15_000):bisect.bisect_right(told, one["at"])]
        its = [speech for start, end, _, speech in near if start < one["end"] and end > one["start"]]
        out.append({**one, "line": name, "heard": max(its, default=None), "lamp": to.get(name)})
    way = [one["at"] - one["end"] / 1000 for one in out]
    for one in out:
        one["began"] = one["start"] / 1000 + min(way, default=0)
    return out


def said_of(cases, bus):
    parts = [part for case in cases for part in case if part["words"]]
    out = []
    for line in lines_of(bus):
        its = [part for part in parts if part["from"] - 1500 <= line["began"] < part["to"]]
        read = second_lines.plain(line["words"])
        if its and read and 2 * max(second_lines.stands_in(read, second_lines.plain(part["words"])) for part in its) >= len(read):
            out.append({**line, "call": any("lamp" in second_lines.plain(part["words"]) for part in its)})
    return out


def row(name, its):
    have = [one for one in its if one["sure"] is not None]
    sure = lambda one: one["sure"] / 100
    today = sum(sure(one) < 0.5 for one in have)
    now = sum(both(sure(one), one["heard"]) < 0.5 for one in have)
    alone = [one for one in have if one["heard"] is not None]
    return f"| {name} | {len(have)} | {len(have) - len(alone)} | {today} | **{now}** | {sum(one['heard'] < 0.5 for one in alone)} of {len(alone)} |", have, today, now


def lost(its):
    return [one for one in its if one["sure"] is not None and one["sure"] >= 50 and both(one["sure"] / 100, one["heard"]) < 0.5]


def to_read(day):
    """Those it would lose, and as many of the others spread over the day, by the clock."""
    out = []
    for lines, _ in day:
        its = [one for one in lines if one["lamp"] and one["sure"] is not None and "lamp" not in second_lines.plain(one["words"])]
        gone = lost(its)
        rest = sorted((one for one in its if not any(one is other for other in gone)), key=lambda one: one["at"])
        many = min(len(gone), len(rest))
        out += [(one, True) for one in gone] + [(rest[(2 * n + 1) * len(rest) // (2 * many)], False) for n in range(many)]
    return sorted(out, key=lambda one: one[0]["at"])


def sheet(day):
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")
    said = sorted([(one["at"], "somebody", one["words"]) for lines, _ in day for one in lines] + [one for _, lamp in day for one in lamp])
    out = ["L: meant for the lamp. N: not. ?: can't tell. One mark for each number, in a row.", ""]
    for n, (one, _) in enumerate(to_read(day), 1):
        out += [f"   {clock(at)} {who}: {words}" for at, who, words in said if one["at"] - 60_000 <= at < one["at"]] + [f"{n:2} {clock(one['at'])} >>> {one['words']}", ""]
    return "\n".join(out)


def marked(day, marks):
    some = to_read(day)
    if len(marks) != len(some) or set(marks) - set("LN?"):
        sys.exit(f"**NO RESULT:** {len(some)} lines want {len(some)} marks of L, N or ?")
    out = ["| | lines | the lamp's | not | can't tell |", "|---|---:|---:|---:|---:|"]
    for name, which in (("it would lose", True), ("the others beside them", False)):
        its = [mark for mark, (_, gone) in zip(marks, some) if gone == which]
        out.append(f"| {name} | {len(its)} | {its.count('L')} | {its.count('N')} | {its.count('?')} |")
    its = [mark for mark, (_, gone) in zip(marks, some) if gone]
    out += ["", "NO VERDICT: too many can't be told" if 3 * its.count("?") > len(its) or not its else "HELD: it may be laid" if its.count("L") <= 1 else "MISSED: not like this" if its.count("L") >= 3 else "between: ten says"]
    return "\n".join(out)


def tell(alone, said, day):
    out = ["| lines, each once, with words | lines | no window | nobody's today | nobody's by both | nobody's by `heard` alone |", "|---|---:|---:|---:|---:|---:|"]
    verdicts = []
    for name, its in alone:
        text, have, _, now = row(f"nobody there, {name}", its)
        out.append(text)
        verdicts.append(f"nobody there, {name}: {now} of {len(have)}, " + ("HELD" if have and 100 * now >= 95 * len(have) else "MISSED"))
    every = [one for _, its in said for one in its]
    if every:
        for name, its in said:
            out.append(row(f"said, {name}", its)[0])
        text, have, _, _ = row("**said, all lists**", every)
        out += [text, row(f"… of them at {SOFT_DB} dB and less", [one for one in every if one["db"] is not None and one["db"] <= SOFT_DB])[0], row("… of them a call", [one for one in every if one["call"]])[0]]
        gone = lost(every)
        verdicts.append(f"said: {len(gone)} lost that today keeps, of {len(have)}, {sum(one['call'] for one in gone)} of them a call, " + ("HELD" if 200 * len(gone) <= len(have) and not any(one["call"] for one in gone) else "MISSED"))
    for name, its in day:
        named = [one for one in its if one["lamp"] and "lamp" in second_lines.plain(one["words"])]
        five = [one for one in its if len(one["words"].split()) >= 5]
        far = [one for one in five if one["db"] is not None and one["db"] < SOFT_DB]
        out += [row(f"by day, {name}: called, \"lamp\" written", named)[0], row("… settled as the lamp's else", [one for one in its if one["lamp"] and one not in named])[0], row("… five words and more", five)[0]]
        text, have, _, now = row("… of them from afar", far)
        out.append(text)
        verdicts += [f"by day, {name}, from afar: {now} of {len(have)}, " + ("HELD" if 2 * now <= len(have) else "MISSED"), f"by day, {name}, calls with \"lamp\" written: {len(lost(named))} of {len(named)} lost, " + ("HELD" if not lost(named) else "MISSED")]
    out += [""] + verdicts
    for one in lost(every):
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
        out.append(f"lost: {clock}, sure {one['sure']}, heard {one['heard']:.2f}, {one['ms']} ms, {one['db']} dB, {len(one['words'].split())} words{', a call' if one['call'] else ''}")
    return "\n".join(out)


def test():
    assert both(0.8, 0.02) < 0.1 and both(0.99, 0.9) > 0.99 and both(1.0, 0.0) == 1.0 and both(0.8, None) == 0.8 and both(0.8, 0.0) == 0.0 and abs(both(0.6, 0.5) - 0.6) < 1e-9
    base = 1_798_000_000_000

    def line(n, sure, speech, words, db=3, ms=400, lamp=False, late=False):
        at, name = n * 5_000 + 5_000, f"l{n}"
        window = (base + at + (900 if late else 100), "ears/classes", {"status": "scored", "window": {"start_us": (at - 500) * 1000, "end_us": (at + 460) * 1000}, "scores": {"speech": speech}})
        return ([window] if speech is not None else [(base + at, "ears/classes", {"status": "unavailable", "reason": "own_voice"})]) + [
            (base + at + ms + 300, "hearing/line", {"line": name, "start_us": at * 1000, "final": True, "words": words, "person_sure": sure, "sound": {"for_ms": ms, "over_room_db": db}}), (base + at + ms + 400, "call/verdict", {"line": name, "settled": True, "called": {"open": lamp}})]
    empty = [row for n in range(20) for row in line(n, 85, 0.01, "secret")] + line(20, 85, 0.01, "secret", late=True)
    alone = lines_of(empty)
    assert [one["heard"] for one in alone] == [0.01] * 20 + [None], [one["heard"] for one in alone]
    spoken = line(0, 99, 0.95, "Hey Lamp, a secret", 15) + line(1, 97, 0.01, "a secret soft one", 2) + line(2, 80, 0.01, "yeah") + line(3, 70, None, "over its voice")
    cases = [[{"from": base + n * 5_000 + 4_900, "to": base + n * 5_000 + 6_000, "words": words}] for n, words in enumerate(("Hey Lamp, a secret", "a secret soft one", "something else entirely", "over its voice"))]
    said = said_of(cases, spoken)
    assert [(one["sure"], one["call"]) for one in said] == [(99, True), (97, False), (70, False)], said
    text = tell([("tonight", alone)], [("soft", said)], [("morning", lines_of(line(0, 99, 0.9, "Hey Lamp now", 15, lamp=True) + line(1, 90, 0.02, "one two three four five", 3)))])
    assert "| nobody there, tonight | 21 | 1 | 0 | **20** | 20 of 20 |" in text and "nobody there, tonight: 20 of 21, HELD" in text and "said: 1 lost that today keeps, of 3, 0 of them a call, MISSED" in text and "sure 97, heard 0.01" in text, text
    assert "from afar: 1 of 1, MISSED" in text and "written: 0 of 1 lost, HELD" in text and "secret" not in text, text
    noon = [row for n in range(4) for row in line(n, 90, 0.02 if n % 2 else 0.95, f"secret {n}", lamp=True)] + line(4, 90, 0.02, "Hey Lamp", lamp=True) + line(5, 90, 0.02, "for others")
    noon = [(lines_of(noon), [(base + 9_000, "the lamp", "What was it?")])]
    assert [(one["words"], gone) for one, gone in to_read(noon)] == [("secret 0", False), ("secret 1", True), ("secret 2", False), ("secret 3", True)], to_read(noon)
    page = sheet(noon)
    assert " 2 " in page and ">>> secret 1" in page and "the lamp: What was it?" in page and "lose" not in page, page
    text = marked(noon, "LNNN")
    assert "| it would lose | 2 | 0 | 2 | 0 |" in text and "HELD" in text and "secret" not in text, text
    assert "NO VERDICT" in marked(noon, "LNN?")
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    for name, metavar in (("--alone", ("BUS", "FROM", "TO")), ("--said", ("CASES", "BUS")), ("--day", ("BUS", "FROM", "TO"))):
        asks.add_argument(name, nargs=len(metavar), action="append", default=[], metavar=metavar)
    asks.add_argument("--sheet", metavar="FILE")
    asks.add_argument("--marks")
    args = asks.parse_args()
    if args.test:
        return test()
    if not (args.alone or args.said or args.day):
        asks.error("at least one of the three")
    changed.WANTED = TOPICS
    if args.sheet or args.marks:
        if not args.day:
            asks.error("the sheet is of --day")
        changed.WANTED = (*TOPICS, "voice/line")
        day = []
        for bus, begins, ends in args.day:
            rows = [row for row in changed.rows(bus) if begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < ends]
            day.append((lines_of(rows), [(at, "the lamp", body["text"]) for at, topic, body in rows if topic == "voice/line" and body.get("text")]))
        if args.marks:
            return print(marked(day, args.marks))
        if os.path.exists(args.sheet):
            sys.exit(f"{args.sheet} is there already: nothing written")
        with open(os.open(args.sheet, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as file:
            file.write(sheet(day) + "\n")
        return print(f"{len(to_read(day))} lines to read, {sum(gone for _, gone in to_read(day))} of them this way would lose; the words are in the file alone")

    def between(bus, begins, ends):
        rows = [row for row in changed.rows(bus) if begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < ends]
        if not any(topic == "ears/classes" for _, topic, _ in rows):
            sys.exit(f"**NO RESULT:** no ears/classes in the record from {begins} to {ends}")
        return lines_of(rows)
    alone = [(f"{begins} to {ends}", between(bus, begins, ends)) for bus, begins, ends in args.alone]
    said = []
    for cases, bus in args.said:
        rows = list(changed.rows(bus))
        if not any(topic == "ears/classes" for _, topic, _ in rows):
            sys.exit(f"**NO RESULT:** no ears/classes in list {len(said) + 1}")
        said.append((os.path.basename(os.path.normpath(bus if os.path.isdir(bus) else os.path.dirname(bus))), said_of(second_lines.cases_of(cases), rows)))
    print(tell(alone, said, [(f"{begins} to {ends}", between(bus, begins, ends)) for bus, begins, ends in args.day]))


if __name__ == "__main__":
    main()
