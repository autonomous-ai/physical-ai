#!/usr/bin/env python3
"""A skill that the lamp may do by itself: how often was it on offer, how often picked, and what became of each pick? (#13196, 30 December: an hour at 1,940 ppm, and nobody was told.)
No model, no word of anybody: times, the program's own words for how an act went, and a skill's name.

    python3 -B what_became_of_it.py RECORD --skill stuffy-air --day 2026-12-30 --from 14:40 --to 15:35 [--journal FILE …]        RECORD: the folder with `day.*.jsonl`; FILE: `pai-skills`' journal
    python3 -B what_became_of_it.py --test

**On offer** is each question whether a skill fits that names it, by how long ago the lamp was told to have done it last. **What became of it** is how the act stood in the lamp's own list the last time it was told
before the next pick. With the journal, what `pai-skills` wrote of it stands beside, its `Triggered` and `Done` lines, cut off at the first quote mark."""
import argparse, collections, datetime, gzip, json, re, sys  # noqa: E401

from with_me import ZONE, told, of, rows
from the_same_moment import named

AGO = re.compile(r"You last did it (?:(\d+) (s|min|h)|[^.]*)")


def since(page, skill):
    line = next((one for one in page.split("\n") if one.startswith(f"- {skill}:")), None)
    if line is None:
        return None
    ago = AGO.search(line)
    if not ago:
        return "never told as done"
    if not ago[1]:
        return "just now"
    seconds = int(ago[1]) * {"s": 1, "min": 60, "h": 3600}[ago[2]]
    return "under 10 min" if seconds < 600 else "10 to 60 min" if seconds < 3600 else "1 h and more"


def went(text, skill):
    """How the newest act of `skill` in what is told went, in the program's words, without a number or a quote."""
    all_ = re.findall(rf"your act: skill {re.escape(skill)} \(([^)\"]*)", text)
    return re.sub(r"\d+", "#", all_[-1]).strip() if all_ else None


def read(folder, skill, begin, end):
    parts, asked, offers, picks = {}, {}, collections.Counter(), []
    for row in rows(folder):
        facts, name, at = row.get("facts") or {}, row.get("id"), row.get("at_ms") or 0
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked":
            each = [told(one.get("content"), parts) or "" for one in of(row, "words", "messages") or []]
            how = went("\n".join(each[-1:]), skill)
            if how and picks:
                picks[-1][1].append(how)
            if facts.get("cause") == "skills" and len(each) > 1 and begin <= at < end:
                asked[name] = (since(each[0], skill), each[0])
        elif row.get("what") == "answered" and name in asked:
            ago, page = asked.pop(name)
            whole = facts.get("ended") == "whole"
            is_it = whole and named(of(row, "words", "text") or "", page) == skill
            offers[ago or "not on offer", "picked" if is_it else "none, or another" if whole else "let go"] += 1
            if is_it:
                picks.append((at, []))
    return offers, picks


def lines(files, skill, begin, end, year):
    for file in files:
        with open(file, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(file, "rt", errors="replace") as text:
            for line in text:
                hit = re.search(rf"pai-skills: {re.escape(skill)} ((?:Triggered|Done|not run)[^\"]*)", line)
                when = re.match(r"(?:(\d{4}-\d\d-\d\d)T|(\w{3} +\d+) )(\d\d:\d\d:\d\d)", line)
                if hit and when:
                    day = when[1] or datetime.datetime.strptime(f"{year} {when[2]}", "%Y %b %d").strftime("%Y-%m-%d")
                    at = datetime.datetime.fromisoformat(f"{day}T{when[3]}").replace(tzinfo=ZONE).timestamp() * 1000
                    if begin <= at < end:
                        yield when[3], hit[1].strip()[:140]


def show(offers, picks, journal, skill):
    print(f"| `{skill}`, last done by what it's told | questions | picked | none, or another | let go |\n|---|---:|---:|---:|---:|")
    for ago in sorted({ago for ago, _ in offers}):
        its = {how: n for (one, how), n in offers.items() if one == ago}
        print(f"| {ago} | {sum(its.values())} | {its.get('picked', 0)} | {its.get('none, or another', 0)} | {its.get('let go', 0)} |")
    print("\n| picked at | how the act stood, one after the other |\n|---|---|")
    for at, how in picks:
        steps = [one for n, one in enumerate(how) if n == 0 or one != how[n - 1]]
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S} | {' → '.join(steps) or 'never told'} |")
    print("\nended as: " + (" · ".join(f"{how} {n}" for how, n in collections.Counter(how[-1] if how else "never told" for _, how in picks).most_common()) or "no pick"))
    for when, said in journal:
        print(f"- {when} {said}")


def test():
    import pathlib, tempfile  # noqa: E401
    page = lambda ago: f"skills:\n- stuffy-air: says so.{ago}\n- stand-up: a hint. You last did it 3 h ago.\n"
    assert [since(page(ago), "stuffy-air") for ago in ("", " You last did it 5 s ago.", " You last did it 12 min ago.", " You last did it 2 h 5 min ago.", " You last did it just now.")] == \
        ["never told as done", "under 10 min", "10 to 60 min", "1 h and more", "just now"] and since(page(""), "nap") is None
    day = []
    def ask(n, at, ago, moment, answer, ended="whole", cause="skills"):
        day.extend([{"id": f"s-{n}", "what": "asked", "at_ms": at, "facts": {"cause": cause}, "words": {"messages": [{"content": page(ago)}, {"content": moment}]}},
                    {"id": f"s-{n}", "what": "answered", "at_ms": at + 1, "facts": {"ended": ended}, "words": {"text": answer}}])
    ask(1, 1_000, "", "Now:", "none")
    ask(2, 2_000, "", "Now:", "stuffy-air: it is")
    ask(3, 3_000, "", "  - 1 s ago, your act: skill stuffy-air (picked for this moment, under way)\n", "", cause="clock")
    ask(4, 4_000, " You last did it 3 s ago.", "  - 3 s ago, your act: skill stuffy-air (let go, they said \"secret\")\n", "none", ended="over_it_happened")
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        offers, picks = read(folder, "stuffy-air", 0, 10_000)
        journal = pathlib.Path(folder, "j")
        journal.write_text('2026-12-30T10:00:01+0700 lamp pai-skills[1]: pai-skills: stuffy-air Done: say: expired\n2026-12-30T10:00:02+0700 lamp pai-skills[1]: pai-skills: stand-up Done: x\n')
        ms = lambda clock: datetime.datetime.fromisoformat(f"2026-12-30T{clock}").replace(tzinfo=ZONE).timestamp() * 1000
        said = list(lines([journal], "stuffy-air", ms("09:00"), ms("11:00"), 2026))
    assert offers == {("never told as done", "none, or another"): 1, ("never told as done", "picked"): 1, ("under 10 min", "let go"): 1}, offers
    assert picks == [(2_001, ["picked for this moment, under way", "let go, they said"])], picks
    assert said == [("10:00:01", "Done: say: expired")], said
    show(offers, picks, said, "stuffy-air")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--skill", default="stuffy-air")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--journal", nargs="*", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    offers, picks = read(given.record, given.skill, begin, end)
    if not offers:
        sys.exit("NOTHING READ: no such question in that time")
    return show(offers, picks, lines(given.journal, given.skill, begin, end, given.day[:4]), given.skill)


if __name__ == "__main__":
    main()
