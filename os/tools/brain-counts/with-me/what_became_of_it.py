#!/usr/bin/env python3
"""A skill that the lamp may do by itself: how often was it on offer, how often picked, and what became of each pick? (#13196, 30 December: an hour at 1,940 ppm, and nobody was told.)
No model, no word of anybody: times, the program's own words for how an act went, and a skill's name.

    python3 -B what_became_of_it.py RECORD --skill stuffy-air --day 2026-12-30 --from 14:40 --to 15:35 [--journal FILE …]        RECORD: the folder with `day.*.jsonl`; FILE: `pai-skills`' journal
    python3 -B what_became_of_it.py --test

**On offer** is each question whether a skill fits that names it, by how long ago the lamp was told to have done it last. **What became of it** is how the act stood in the lamp's own list the last time it was told
before the next pick. With the journal, what `pai-skills` wrote of it stands beside, its `Done` lines, cut off at the first quote mark.
**Not on offer** is four things (Reviewer 5): it waits for room, which the moment says; the world didn't call the air stuffy; the page isn't in the record; or none of these, so it's off or resting.
**How quiet it was** at each end is how long nobody had spoken, at most: by every `world/state` a thought was told up to half a minute behind it, and somebody in the middle of a sentence counts from the one before. A refused run is asked for again in a longer quiet than the last one it wasn't said in: so the pauses are
counted too, by how long they grew. A lamp that waits for a pause that doesn't come says nothing, and one that is refused in a long pause was refused by the judge.
**While it waited** is only the time in which it kept a picked run for room, by what it is told itself ("You keep this until there is room for it …"): the pauses of a whole day hold many in which nothing waited."""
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
    all_ = re.findall(rf"your act: skill {re.escape(skill)}(?:, [a-z_ -]+)? \(([^)\"]*)", text)
    return re.sub(r"\d+", "#", all_[-1]).strip() if all_ else None


def why_not(page, moment, feel, skill, is_so):
    """Why `skill` isn't on the list it was asked with."""
    if not page:
        return "not on offer: its page isn't in the record"
    if waits_for_room(moment, skill):
        return "not on offer: it waits for room"
    if is_so and feel not in is_so:
        return f"not on offer: the air is {feel or 'not known'}"
    return "not on offer: off or resting"


def read(folder, skill, begin, end, is_so=()):
    parts, asked, offers, picks = {}, {}, collections.Counter(), []
    feel, quiet, kept, waited = None, [], None, []
    for row in rows(folder):
        facts, name, at = row.get("facts") or {}, row.get("id"), row.get("at_ms") or 0
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "facts":
            world = of(row, "words", "world") or {}
            feel, spoke = of(world, "air", "feel"), of(world, "heard", "spoke_ms_ago")
            if isinstance(spoke, (int, float)) and begin <= at < end:
                quiet.append((at, spoke))
        elif row.get("what") == "asked":
            each = [told(one.get("content"), parts) or "" for one in of(row, "words", "messages") or []]
            how = went("\n".join(each[-1:]), skill)
            # Only a thought is told of what it keeps; a question of another kind says nothing of it.
            if facts.get("cause") in ("clock", "change") and begin <= at < end and each and each[-1]:
                if waits_for_room(each[-1], skill):
                    kept = kept or [at, at, None]
                    kept[1] = at
                elif kept:
                    waited.append((kept[0], at, how or "nothing told of it"))
                    kept = None
            if how and picks:
                picks[-1][1].append(how)
            if facts.get("cause") == "skills" and len(each) > 1 and begin <= at < end:
                asked[name] = (since(each[0], skill) or why_not(each[0], each[-1], feel, skill, is_so), each[0])
        elif row.get("what") == "answered" and name in asked:
            ago, page = asked.pop(name)
            whole = facts.get("ended") == "whole"
            is_it = whole and named(of(row, "words", "text") or "", page) == skill
            offers[ago, "picked" if is_it else "none, or another" if whole else "let go"] += 1
            if is_it:
                picks.append((at, []))
    if kept:
        waited.append((kept[0], kept[1], "still waits as the time ends"))
    return offers, picks, quiet, waited


def waits_for_room(moment, skill):
    return bool(re.search(rf"You keep this until there is room for it, and it begins then by itself: skill {re.escape(skill)}\b", moment))


def silence(quiet, at):
    """How long nobody had spoken at `at`, at most: the last word as every look up to half a minute behind it has it, too. None without a look that near (Reviewer 5)."""
    near = [when for when, _ in quiet if abs(when - at) <= 30_000]
    words = [when - spoke for when, spoke in quiet if when <= at + 30_000 and when - spoke <= at]
    return at - max(words) if near and words else None


def pauses(quiet):
    """How long each pause had grown by the last look at it: a later word begins the next."""
    grown = {}
    for at, spoke in quiet:
        grown[next((start for start in reversed(grown) if abs(at - spoke - start) < 1_500), at - spoke)] = spoke
    return list(grown.values())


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
                        yield at, hit[1].strip()[:140]


def show(offers, picks, journal, skill, quiet=(), waited=()):
    print(f"| `{skill}`, last done by what it's told | questions | picked | none, or another | let go |\n|---|---:|---:|---:|---:|")
    for ago in sorted({ago for ago, _ in offers}):
        its = {how: n for (one, how), n in offers.items() if one == ago}
        print(f"| {ago} | {sum(its.values())} | {its.get('picked', 0)} | {its.get('none, or another', 0)} | {its.get('let go', 0)} |")
    print("\n| picked at | how the act stood, one after the other |\n|---|---|")
    for at, how in picks:
        steps = [one for n, one in enumerate(how) if n == 0 or one != how[n - 1]]
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S} | {' → '.join(steps) or 'never told'} |")
    print("\nended as: " + (" · ".join(f"{how} {n}" for how, n in collections.Counter(how[-1] if how else "never told" for _, how in picks).most_common()) or "no pick"))
    ends = []
    for at, said in journal:
        ends.append((at, said, silence(quiet, at)))
    print("\n| ended at | how | nobody had spoken for |\n|---|---|---:|")
    for at, said, spoke in ends:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S} | {said} | {'not known' if spoke is None else f'{spoke / 1000:.0f} s'} |")
    print(f"\n{len(ends)} ends to {len(picks)} picks: what is over the picks was asked for once more, or not picked by this question")
    print("\n| waited from | for | the longest pause in it | the next | how that ended |\n|---|---:|---:|---:|---|")
    for since_ms, until, how in waited:
        its = sorted(pauses([(at, min(spoke, at - since_ms)) for at, spoke in quiet if since_ms <= at <= until]), reverse=True) + [0, 0]
        print(f"| {datetime.datetime.fromtimestamp(since_ms / 1000, ZONE):%H:%M:%S} | {(until - since_ms) / 1000:.0f} s | {its[0] / 1000:.0f} s | {its[1] / 1000:.0f} s | {how} |")
    print(f"\nwaited {len(waited)} times, {sum(until - since_ms for since_ms, until, _ in waited) / 60_000:.0f} min in all\n")
    grown = pauses(quiet)
    print("pauses by how long they grew: " + " · ".join(f"{most} s and more {sum(ms >= most * 1000 for ms in grown)}" for most in (5, 10, 20, 40, 60, 120, 300)) + f" · all {len(grown)}")


def test():
    import pathlib, tempfile  # noqa: E401
    page = lambda ago: f"skills:\n- stuffy-air: says so.{ago}\n- stand-up: a hint. You last did it 3 h ago.\n"
    assert [since(page(ago), "stuffy-air") for ago in ("", " You last did it 5 s ago.", " You last did it 12 min ago.", " You last did it 2 h 5 min ago.", " You last did it just now.")] == \
        ["never told as done", "under 10 min", "10 to 60 min", "1 h and more", "just now"] and since(page(""), "nap") is None
    waits = "You keep this until there is room for it, and it begins then by itself: skill stuffy-air, stuffy.\n"
    assert [why_not(*one, "stuffy-air", ("stuffy",)) for one in (("", "", None), ("skills:", waits, "stuffy"), ("skills:", "", "fine"), ("skills:", "", "stuffy"))] == \
        [f"not on offer: {why}" for why in ("its page isn't in the record", "it waits for room", "the air is fine", "off or resting")]
    assert pauses([(10_000, 1_000), (14_000, 5_000), (20_000, 2_000), (21_000, 3_100)]) == [5_000, 3_100]
    # They talk until 1 s before it, and the look before that is 28 s old; really quiet; they speak again right behind it; and no look near.
    assert [silence(looks, 100_000) for looks in ([(72_000, 0), (104_000, 5_000)], [(98_000, 38_000), (110_000, 50_000)], [(99_000, 7_000), (103_000, 1_000)], [(20_000, 0)])] == [1_000, 40_000, 8_000, None]
    day = [{"id": "w", "what": "facts", "at_ms": 500, "words": {"world": {"air": {"feel": "stuffy"}, "heard": {"spoke_ms_ago": 4_000}}}}]
    def ask(n, at, ago, moment, answer, ended="whole", cause="skills"):
        day.extend([{"id": f"s-{n}", "what": "asked", "at_ms": at, "facts": {"cause": cause}, "words": {"messages": [{"content": page(ago)}, {"content": moment}]}},
                    {"id": f"s-{n}", "what": "answered", "at_ms": at + 1, "facts": {"ended": ended}, "words": {"text": answer}}])
    ask(1, 1_000, "", "Now:", "none")
    ask(2, 2_000, "", "Now:", "stuffy-air: it is")
    ask(3, 3_000, "", "  - 1 s ago, your act: skill stuffy-air, stuffy (picked for this moment, under way)\n", "", cause="clock")
    ask(5, 3_200, "", waits, "", cause="clock")
    ask(6, 3_700, "", waits, "", cause="change")
    ask(7, 3_900, "", "  - 1 s ago, your act: skill stuffy-air, stuffy (let go, it is no longer so)\n", "", cause="clock")
    ask(4, 4_000, " You last did it 3 s ago.", "  - 3 s ago, your act: skill stuffy-air (let go, they said \"secret\")\n", "none", ended="over_it_happened")
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        offers, picks, quiet, waited = read(folder, "stuffy-air", 0, 10_000)
        journal = pathlib.Path(folder, "j")
        journal.write_text('2026-12-30T10:00:01+0700 lamp pai-skills[1]: pai-skills: stuffy-air Done: say: expired\n2026-12-30T10:00:02+0700 lamp pai-skills[1]: pai-skills: stand-up Done: x\n')
        ms = lambda clock: datetime.datetime.fromisoformat(f"2026-12-30T{clock}").replace(tzinfo=ZONE).timestamp() * 1000
        said = list(lines([journal], "stuffy-air", ms("09:00"), ms("11:00"), 2026))
    assert offers == {("never told as done", "none, or another"): 1, ("never told as done", "picked"): 1, ("under 10 min", "let go"): 1}, offers
    assert picks == [(2_001, ["picked for this moment, under way", "let go, it is no longer so", "let go, they said"])], picks
    assert waited == [(3_200, 3_900, "let go, it is no longer so")], waited
    assert said == [(ms("10:00:01"), "Done: say: expired")] and quiet == [(500, 4_000)], said
    show(offers, picks, said, "stuffy-air", [(ms("10:00:00"), 7_000), (ms("10:01:00"), 30_000), (ms("10:01:20"), 2_000)], [(ms("10:00:45"), ms("10:01:20"), "did")])


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--skill", default="stuffy-air")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--so", default="stuffy,very_stuffy", help="what the world calls the air while it's so; empty for a skill of something else")
    given.add_argument("--journal", nargs="*", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    offers, picks, quiet, waited = read(given.record, given.skill, begin, end, tuple(filter(None, given.so.split(","))))
    if not offers:
        sys.exit("NOTHING READ: no such question in that time")
    return show(offers, picks, lines(given.journal, given.skill, begin, end, given.day[:4]), given.skill, quiet, waited)


if __name__ == "__main__":
    main()
