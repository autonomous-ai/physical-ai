#!/usr/bin/env python3
"""A line that called the lamp is read a second time, whole, and the answer waits for it. What does that bring, and what does it cost (PM, #13196, 8219789151, B)?

    python3 -B -I read_twice.py [--from HH:MM --to HH:MM] BUS ...      each BUS by itself and all together; no model, no word printed
    python3 -B -I read_twice.py --test

BUS: a play's folder, with its cases.jsonl where it has one, or a day's folder with a file for each topic. Topics: hearing/line, call/verdict.
By `pai-hear.md`, "The second reading": the final line says `again: coming`, then the same line once more `better`, `none` or `not_read`. Each is said every 100 ms till `pai-mind` has it, so the first of its kind counts.
  how it ended   and "never": a `coming` with no end within a minute, though the record goes on for as long
  how long       from the first `coming` to its end. That's what an answer waits at the most: the lamp may be thinking meanwhile
  other words    by letters and figures alone. "One word" is one put in, left out or changed
  its name       whether "lamp" stands in the one reading and not in the other
  whom for       the settled verdict before the second reading and the one that had it (`again: had`): did it turn?
  nearer         only for lines of a played list: how many words are wrong against what was played, in the first reading and in the second. A line that holds words of somebody else beside the played ones is told apart: there more words is no fault
  the turned     a row for each line that was the lamp's before and isn't after: what had called it, how sure the ear was of the name, how long and how loud the line was, whom it was said to then, and whether another line became the lamp's within 20 s behind it, as when somebody has to ask again
  gone           the lines with words at first and none after, the same facts summed up
Set before the run: never 0 times · an end within 2 s in 9 of 10 · on the lines that hold only what was played it's nearer at least three times as often as it's further off. If the last is missed, the wait isn't worth its while on these lists, and the laptop team should know."""
import argparse, collections, datetime, gzip, json, os, re, statistics, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "told_as_finished"))
import changed, second_lines, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict")
ENDS = ("better", "none", "not_read")
plain = second_lines.plain


def wrong(read, said):
    """How many words have to be put in, left out or changed."""
    row = list(range(len(said) + 1))
    for n, word in enumerate(read, 1):
        before, row = row, [n]
        for k, other in enumerate(said, 1):
            row.append(min(before[k] + 1, row[-1] + 1, before[k - 1] + (word != other)))
    return row[-1]


def lines_of(bus):
    lines, last = {}, 0
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        last, name = max(last, at), body.get("line")
        if not name:
            continue
        one = lines.setdefault(name, {"start": None, "opened": at, "until": at, "coming": None, "first": None, "end": None, "how": None, "second": None, "before": None, "after": None, "finals": 0, "why": None, "said_to": None, "score": None, "over": [], "sound": {}, "called_at": None})
        if topic == "hearing/line":
            one["start"] = body.get("start_us", 0) / 1000 if one["start"] is None else one["start"]
            again, words = body.get("again"), body.get("words") or ""
            one["until"] = at if one["end"] is None and one["coming"] is None else one["until"]
            one["sound"] = body.get("sound") or one["sound"]
            if not body.get("final"):
                continue
            one["finals"] += 1
            if again == "coming" and one["coming"] is None:
                one["coming"], one["first"] = at, words
            elif again in ENDS and one["end"] is None:
                one["end"], one["how"], one["second"] = at, again, words
        elif body.get("settled"):
            open_ = bool((body.get("called") or {}).get("open"))
            one["score"] = max((n for n in (one["score"], body.get("score")) if n is not None), default=None)
            one["called_at"] = at if open_ and one["called_at"] is None else one["called_at"]
            if body.get("again") == "had":
                one["after"] = open_ if one["after"] is None else one["after"]
                one["said_to"] = body.get("said_to") or one["said_to"]
            elif one["end"] is None or one["before"] is None:
                one["before"], one["why"], one["over"] = open_, (body.get("called") or {}).get("why"), body.get("over") or []
    return lines, last


def told(bus, cases):
    lines, last = lines_of(bus)
    lag = min((one["opened"] - one["start"] for one in lines.values() if one["start"]), default=0)
    parts = sorted((part for case in cases for part in case), key=lambda part: part["from"])
    out = []
    for one in lines.values():
        if one["coming"] is None:
            continue
        if one["end"] is None:
            out.append({"how": "never" if last - one["coming"] >= 60_000 else "the record ends"})
            continue
        first, second = plain(one["first"]), plain(one["second"])
        row = {"how": one["how"], "ms": one["end"] - one["coming"], "off": wrong(second, first), "before": bool(first), "after": bool(second), "name": ("lamp" in first, "lamp" in second), "whom": (one["before"], one["after"])}
        row.update(at=one["coming"], why=one["why"], said_to=one["said_to"], score=one["score"], over=one["over"], long=(one["sound"].get("for_ms") or 0) / 1000, loud=one["sound"].get("over_room_db"), count=(len(first), len(second)),
                   again=any(other is not one and other["called_at"] and one["end"] < other["called_at"] <= one["end"] + 20_000 for other in lines.values()))
        start = (one["start"] or 0) + lag
        its = [part for part in parts if start < part["to"] - 200 and one["until"] > part["from"] + 200 and part.get("words")]
        if its and one["how"] == "better" and first:
            said = [word for part in its for word in plain(part["words"])]
            stands = lambda read: second_lines.stands_in(read, said)
            # Twice as many words as were played, or words before and behind: others talk in it too.
            alone = max(len(first), len(second)) - max(stands(first), stands(second)) <= max(2, len(said) // 4)
            row["played"] = {"alone": alone, "of": len(said), "first": wrong(first, said) if alone else len(said) - stands(first), "second": wrong(second, said) if alone else len(said) - stands(second)}
        out.append(row)
    return out


def report(rows, out=print):
    many, share = len(rows), lambda n, of: f"{n} of {of}"
    ended = [row for row in rows if "ms" in row]
    out(f"{many} lines read a second time")
    if not ended:
        return
    how = collections.Counter(row["how"] for row in rows)
    out("| it ended as | " + " | ".join(name for name, _ in how.most_common()) + " |\n|---|" + "---:|" * len(how) + "\n| lines | " + " | ".join(str(n) for _, n in how.most_common()) + " |")
    ms = sorted(row["ms"] for row in ended)
    out(f"\nhow long: {statistics.median(ms) / 1000:.2f} s in the middle, nine in ten {ms[min(len(ms) - 1, int(.9 * len(ms)))] / 1000:.2f}, the longest {ms[-1] / 1000:.1f}; within 2 s {share(sum(one <= 2000 for one in ms), len(ms))}")
    both = [row for row in ended if row["how"] == "better" and row["before"]]
    out("\n| the words | lines |\n|---|---:|")
    for name, n in (("none could be read at first, some the second time", sum(row["how"] == "better" and not row["before"] for row in ended)), ("some at first, and there were none", sum(row["how"] == "none" and row["before"] for row in ended)),
                    ("the same", sum(row["off"] == 0 for row in both)), ("one word other", sum(row["off"] == 1 for row in both)), ("two or three", sum(2 <= row["off"] <= 3 for row in both)), ("four and more", sum(row["off"] > 3 for row in both)),
                    ("*its name only in the second*", sum(row["name"] == (False, True) for row in ended)), ("*its name only in the first*", sum(row["name"] == (True, False) for row in ended))):
        out(f"| {name} | {n} |")
    whom = collections.Counter(row["whom"] for row in ended)
    to = {True: "the lamp", False: "not the lamp", None: "no verdict"}
    out("\n| settled before it | once it was had | lines |\n|---|---|---:|")
    for (a, b), n in sorted(whom.items(), key=lambda row: -row[1]):
        turned = " **turned**" if None not in (a, b) and a != b else ""
        out(f"| {to[a]} | {to[b]}{turned} | {n} |")
    turned = [row for row in ended if row["whom"] == (True, False)]
    if turned:
        out("\nthe turned ones\n| at | had called it | the name, by the ear | seconds | dB over the room | the lamp was at | words, first and second | its name in them | read again | said to | another call within 20 s |\n|---|---|---:|---:|---:|---|---|---|---|---|---|")
        for row in turned:
            when = datetime.datetime.fromtimestamp(row["at"] / 1000, ZONE).strftime("%H:%M")
            named = {(True, True): "both", (True, False): "first", (False, True): "second", (False, False): ""}[row["name"]]
            out(f"| {when} | {row['why'] or ''} | {'' if row['score'] is None else format(row['score'], '.2f')} | {row['long']:.1f} | {'' if row['loud'] is None else row['loud']} | {', '.join(map(str, row['over']))} | {row['count'][0]}, {row['count'][1]} | {named} | {row['how']} | {row['said_to'] or ''} | {'yes' if row['again'] else ''} |")
    gone = [row for row in ended if row["how"] == "none" and row["before"]]
    if gone:
        of = len(gone)
        out(f"\nwords at first and none after, {of} lines: under a second long {share(sum(row['long'] < 1 for row in gone), of)}, three seconds and more {share(sum(row['long'] >= 3 for row in gone), of)}; one or two words {share(sum(row['count'][0] <= 2 for row in gone), of)}, six and more {share(sum(row['count'][0] >= 6 for row in gone), of)}; "
            f"its name among them {share(sum(row['name'][0] for row in gone), of)}; the ear sure of the name {share(sum((row['score'] or 0) >= .9 for row in gone), of)}; the lamp's before {share(sum(row['whom'][0] is True for row in gone), of)}; while the lamp was at something {share(sum(bool(row['over']) for row in gone), of)}; another call within 20 s {share(sum(row['again'] for row in gone), of)}")
    for alone, name in ((True, "lines that hold only what was played"), (False, "lines with others' words in them, too: of the played ones, how many are missing")):
        its = [row["played"] for row in both if row.get("played") and row["played"]["alone"] == alone]
        if its:
            words = sum(one["of"] for one in its)
            out(f"\n{name}: {len(its)}, {words} words. Wrong in the first reading {sum(one['first'] for one in its)}, in the second {sum(one['second'] for one in its)}. "
                f"Nearer {sum(one['second'] < one['first'] for one in its)}, as near {sum(one['second'] == one['first'] for one in its)}, further off {sum(one['second'] > one['first'] for one in its)}")


def test():
    line = lambda at, name, words, again=None, start=None, final=True: (at, "hearing/line", {"line": name, "start_us": (start or 0) * 1000, "final": final, "words": words, "again": again})
    settled = lambda at, name, open_, again=None: (at, "call/verdict", {"line": name, "settled": True, "called": {"open": open_}, "again": again})
    opens = lambda name, start: line(start + 300, name, None, None, start, False)
    bus = [opens("a", 1_000), line(3_000, "a", "Hey Lamb, what time is", "coming", 1_000), line(3_100, "a", "Hey Lamb, what time is", "coming", 1_000), settled(3_200, "a", True), line(4_200, "a", "Hey Lamp, what time is it?", "better", 1_000), line(4_300, "a", "Hey Lamp, what time is it?", "better", 1_000), settled(4_400, "a", True, "had"),
           line(13_000, "b", "Click", "coming", 12_000), settled(13_100, "b", True), line(16_000, "b", None, "none", 12_000), settled(16_100, "b", False, "had"),
           line(21_000, "c", "secret words", "coming", 20_000), line(31_000, "d", None, "coming", 30_000), line(31_900, "d", "One more", "better", 30_000), line(41_000, "e", "never asked again", None, 40_000), line(95_000, "f", "x", "coming", 94_000)]
    cases = [[{"from": 1_000, "to": 2_900, "words": "Hey Lamp, what time is it?"}]]
    rows = told(bus, cases)
    assert [row["how"] for row in rows] == ["better", "none", "never", "better", "the record ends"], rows
    assert rows[0]["ms"] == 1_200 and rows[0]["off"] == 2 and rows[0]["name"] == (False, True) and rows[0]["whom"] == (True, True) and rows[0]["played"] == {"alone": True, "of": 6, "first": 2, "second": 0}, rows[0]
    assert rows[1]["whom"] == (True, False) and not rows[3]["before"] and "played" not in rows[3]
    beside = told([opens("a", 1_000), line(3_000, "a", "so then he said what time is it and we all went home after that", "coming", 1_000), line(4_000, "a", "so then he said what time and we all went home after that", "better", 1_000)], cases)
    assert beside[0]["played"] == {"alone": False, "of": 6, "first": 2, "second": 4}, beside
    assert rows[1]["long"] == 0 and rows[1]["count"] == (1, 0) and not rows[1]["again"], rows[1]
    more = told(bus + [settled(20_000, "z", True), (12_500, "hearing/line", {"line": "b", "start_us": 12_000_000, "sound": {"for_ms": 800, "over_room_db": 9}})], cases)[1]
    assert more["again"] and more["long"] == .8 and more["loud"] == 9, more
    said = []
    report(rows, said.append)
    text = "\n".join(said)
    assert "secret" not in text and "| the lamp | not the lamp **turned** | 1 |" in text and "| 07:00 |" in text and "words at first and none after, 1 lines" in text and "within 2 s 2 of 3" in text and "Nearer 1, as near 0, further off 0" in text, text
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED = TOPICS
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    every = []
    for name in given.bus:
        bus = [row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)]
        missing = [topic for topic in TOPICS if not any(row[1] == topic for row in bus)]
        if missing:
            print(f"\n## {os.path.basename(name.rstrip('/'))}\nnot in this record, so not counted: {', '.join(missing)}")
            continue
        path = next((os.path.join(name, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(name, one))), None)
        rows = told(bus, second_lines.cases_of(path) if path else [])
        every += rows
        print(f"\n## {os.path.basename(name.rstrip('/'))}{'' if path else ' (no list beside it)'}")
        report(rows)
    if len(given.bus) > 1:
        print("\n## all together")
        report(every)


if __name__ == "__main__":
    main()
