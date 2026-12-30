#!/usr/bin/env python3
"""The ear was sure of the lamp's name, and no reader wrote a "lamp" in the line: called by the sound alone. How often is that right, and how many real calls hang on it?

    python3 -B -I by_its_sound_alone.py [--said CASES BUS] ... [--day BUS HH:MM HH:MM] ...      each may stand more than once; no model, no word printed
    python3 -B -I by_its_sound_alone.py --test

Of the 18 lines of 29 Dec that two people read (`by_which_door.py`, prints 3928 and 3929), six had come in by the name's sound alone, at 0.90 to 0.99, and none of the six was said to the lamp.
A line is called by its sound alone where `call/verdict` settles it with `why: name` and no words of it, in any reading, have a "lamp".
  said   every played call (a part whose words have "lamp"): called, by its sound alone, by the words too, not called. A line belongs to the part that sounded as it began, whatever was read of it: a name read wrong is the case we look for.
         One called into other people's words has a line that began before it: that line is the call's too, if it was first taken for a call while the part sounded or up to 4 s behind it
         and beside them lines that began while something without the name was played, or nothing
         "its name after all": of those by the sound alone, `confirm_name` said that the misread word was the name ("Hey Liam"), so more than the sound speaks for them
  day    how many such lines, and for how many hours: which of them were meant, only a person can read
Set before the run: of all played calls at most 1 in 20 hang on the sound alone, and it's worth a count whether the judge should be asked there too; more, and the ear's word stays a call, and what's wrong with it is the ear's to mend."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, second_lines, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict")


def named(words):
    return "lamp" in second_lines.plain(words)


def lines_of(bus):
    lines, lag = {}, None
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if not name:
            continue
        one = lines.setdefault(name, {"line": name, "start": None, "words": False, "written": False, "how": None, "called": None, "after_all": False})
        if topic == "hearing/line" and body.get("start_us"):
            one["start"] = body["start_us"] / 1000
            lag = at - one["start"] if lag is None else min(lag, at - one["start"])
            other = (body.get("other_reading") or {}).get("words")
            one["words"] |= bool(body.get("words"))
            one["written"] |= named(body.get("words")) or named(other)
        elif topic == "call/verdict":
            called = body.get("called") or {}
            if called.get("open") and one["called"] is None:
                one["called"] = at
            one["after_all"] |= bool(body.get("name_confirmed"))
            if not body.get("settled"):
                continue
            one["how"] = called.get("why") if called.get("open") else "not called"
    return [{**one, "began": one["start"] + lag} for one in lines.values() if one["start"] is not None and one["how"] not in (None, "typed")]


def kind(one):
    if one["how"] == "not called":
        return "not called"
    if one["written"]:
        return "by the words too"
    return "by its sound alone" if one["how"] == "name" else "by the judge, no name written"


def said(cases, bus):
    """Each played call once, by the best that came of it; and the lines that no played call stands behind."""
    order = ("by the words too", "by its sound alone", "by the judge, no name written", "not called")
    lines, out, used, after_all = lines_of(bus), collections.Counter(), set(), 0
    for case in cases:
        for part in case:
            if not named(part["words"]):
                continue
            its = [one for one in lines if part["from"] - 1500 <= one["began"] < part["to"] or one["began"] < part["from"] <= (one["called"] or 0) < part["to"] + 4000]
            used |= {one["line"] for one in its}
            best = min((kind(one) for one in its), key=order.index, default="no line at all")
            out[best] += 1
            if best == "by its sound alone" and any(one["after_all"] for one in its):
                after_all += 1
    rest = collections.Counter(kind(one) for one in lines if one["line"] not in used and one["words"])
    return out, rest, after_all


def report(lists, days, out=print):
    calls, others = collections.Counter(), collections.Counter()
    out("| played | calls | by the words too | **by its sound alone** | by the judge, no name written | not called | no line at all | other lines called by the sound alone |")
    out("|---|---:|---:|---:|---:|---:|---:|---:|")
    row = lambda name, its, rest: out(f"| {name} | {sum(its.values())} | {its['by the words too']} | **{its['by its sound alone']}** | {its['by the judge, no name written']} | {its['not called']} | {its['no line at all']} | {rest['by its sound alone']} |")
    confirmed = sum(after_all for *_, after_all in lists)
    for name, its, rest, _ in lists:
        row(name, its, rest)
        calls, others = calls + its, others + rest
    row("**all**", calls, others)
    out(f"of the played calls by the sound alone, its name after all, by `confirm_name`: {confirmed}")
    out("")
    for name, hours, lines in days:
        kinds = collections.Counter(kind(one) for one in lines if one["words"])
        out(f"by day, {name}, {hours:.1f} h: {sum(kinds.values())} lines with words; called by its sound alone {kinds['by its sound alone']}, by the words too {kinds['by the words too']}, by the judge with no name written {kinds['by the judge, no name written']}; of those by the sound alone, its name after all {sum(one['after_all'] for one in lines if one['words'] and kind(one) == 'by its sound alone')}")
    if calls:
        many, alone = sum(calls.values()), calls["by its sound alone"]
        out(f"played calls that hang on the sound alone: {alone} of {many}: " + ("AT MOST 1 IN 20, worth the judge's count" if 20 * alone <= many else "MORE THAN 1 IN 20, the ear's word stays a call"))
    return calls


def test():
    base, bus = 1_798_509_600_000, []

    def line(name, at, words, why=None, other=None):
        bus.append((base + at + 700, "hearing/line", {"line": name, "start_us": at * 1000, "final": True, "words": words, **({"other_reading": {"language": "vi", "words": other}} if other else {})}))
        bus.append((base + at + 800, "call/verdict", {"line": name, "settled": True, "called": {"open": why is not None, **({"why": why} if why else {})}}))
    line("a", 10_000, "Hey Lamp, a secret", "name")
    line("b", 20_000, "Hey man, a secret", "name")
    line("c", 30_000, "Hey man", "for_me")
    line("d", 40_000, "Hey ma'am")
    line("e", 60_000, "a secret of others", "name")
    line("f", 70_000, "secret", "name", other="Lamp ơi")
    line("g", 80_000, "", "name")
    parts = [(10_000, "Hey Lamp, a secret"), (20_000, "Hey Lamp, a secret"), (30_000, "Hey Lamp"), (40_000, "Hey Lamp"), (50_000, "Hey Lamp"), (60_000, "a secret of others"), (70_000, "Hey Lamp")]
    cases = [[{"from": base + at - 100 + 700, "to": base + at + 1500 + 700, "words": words}] for at, words in parts]
    its, rest, _ = said(cases, bus)
    assert its == {"by the words too": 2, "by its sound alone": 1, "by the judge, no name written": 1, "not called": 1, "no line at all": 1}, its
    assert rest == {"by its sound alone": 1}, rest
    lines = []
    report([("one", its, rest, 0)], [("morning", 2.0, lines_of(bus))], lines.append)
    text = "\n".join(lines)
    assert "1 of 6: MORE THAN 1 IN 20" in text and "called by its sound alone 2, by the words too 2" in text and "secret" not in text, text
    # Called into other people's words: the line began 6 s before it. And one before it, over and told late, is not the call's.
    bus.clear()
    line("q", 1_000, "Hey Lamp, hello", "name")
    line("m", 14_000, "and then we took the train Hey Liam, a secret", "name")
    bus[-1] = (base + 21_500, "call/verdict", {**bus[-1][2], "name_confirmed": True})
    line("n", 24_000, "Hey Lamp, a secret", "name")
    cases = [[{"from": base + at + 600, "to": base + at + 2_200, "words": "Hey Lamp, a secret"}] for at in (1_000, 20_000, 27_500)]
    its, rest, after_all = said(cases, bus)
    assert its == {"by the words too": 1, "by its sound alone": 1, "no line at all": 1} and rest == {"by the words too": 1} and after_all == 1, (its, rest, after_all)
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--said", nargs=2, action="append", default=[], metavar=("CASES", "BUS"))
    asks.add_argument("--day", nargs=3, action="append", default=[], metavar=("BUS", "FROM", "TO"))
    args = asks.parse_args()
    if args.test:
        return test()
    if not (args.said or args.day):
        asks.error("--said or --day")
    changed.WANTED = TOPICS
    lists = []
    for cases, bus in args.said:
        rows = list(why_it_took_them.rows([bus]))
        if len({topic for _, topic, _ in rows}) < 2:
            sys.exit(f"**NO RESULT:** hearing/line or call/verdict is missing in list {len(lists) + 1}")
        lists.append((os.path.basename(os.path.normpath(bus if os.path.isdir(bus) else os.path.dirname(bus))), *said(second_lines.cases_of(cases), rows)))
    days = []
    for bus, begins, ends in args.day:
        rows = [row for row in why_it_took_them.rows([bus]) if begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < ends]
        if len({topic for _, topic, _ in rows}) < 2:
            sys.exit(f"**NO RESULT:** hearing/line or call/verdict is missing from {begins} to {ends}")
        days.append((f"{begins} to {ends}", (max(row[0] for row in rows) - min(row[0] for row in rows)) / 3_600_000, lines_of(rows)))
    report(lists, days)


if __name__ == "__main__":
    main()
