#!/usr/bin/env python3
"""Does the day in a query bring the newer page? The same question searched twice, with the month and with the day.

    PAI_RELAY_KEY=... days.py [--test]
    days.py --lamp TOKEN_FILE        on a lamp, by `pai-cloud`'s own door: no key leaves it, and none is asked for

**Why:** in the 48 look-ups of 29 Dec (`t1229a-look48`) the talk wrote the whole date where they had asked for "today" or "now", and the
newest page it got was a day old, in the middle; asked for the "last" or the "next" game, or for what's new, it wrote the month alone, and
the newest was eleven days old. So Liverpool's game of the 20th was told as the last, three days after another. But those were different
questions, and it may lie in them. Here each is asked both ways.

It asks `POST {relay}/v1/tools/search`, as `pai-cloud` does (`hermes_llm/search.rs`), five results each; no model, no lamp. Nothing of a page
is printed: how old the pages are, by the date the search gives them, and whether one of them has what is so.

**What is so was looked up on the web on 29 Dec, 16:50 (+7). It holds until these teams play again: basketball from 30 Dec, 7:00, football
from 31 Dec, 2:00.** Asked later, the script says so and stops.

Bars, set before any search:
 - a page with what is so, of the 15 that move: with the day in at least 11, and in at least 3 more than with the month;
 - who holds an office, 6: with the day in none fewer;
 - no page at all: with the day in no more than one question more.
"""
import datetime
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request

RELAY = os.environ.get("PAI_LOOK_RELAY", "https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
OVER = datetime.datetime(2026, 12, 30, 7, 0, tzinfo=ZONE)
APART_S = 2.1  # `pai-cloud`'s own thirty a minute
LAMP_APART_S = 4.2  # On a lamp half of them stay for whoever asks it something meanwhile.
LAMP = "http://127.0.0.1:7741/v1/search/search"


def score(other, ours, theirs):
    """A page that names the other team, and has the score, whichever stands first."""
    dash = r"\s*(?:[-–—:]|to)\s*"
    return [other, rf"(?<!\d)(?:{ours}{dash}{theirs}|{theirs}{dash}{ours})(?!\d)"]


# What it is, the query as the talk writes it, and what one page must have, all of it.
MOVES = [
    ("Liverpool's last game", "Liverpool last match result score", score("Hull", 1, 1)),
    ("Everton's last game", "Everton last match result score", score("Sunderland", 0, 2)),
    ("Fulham's last game", "Fulham last match result score", score("Brighton", 0, 4)),
    ("Tottenham's last game", "Tottenham last match result score", score("Bournemouth", 1, 0)),
    ("Newcastle's last game", "Newcastle United last match result score", score("(?:Manchester|Man) City", 1, 2)),
    ("Aston Villa's last game", "Aston Villa last match result score", score("Leeds", 2, 0)),
    ("Manchester United's last game", "Manchester United last match result score", score("Nottingham|Forest", 2, 0)),
    ("Chelsea's last game", "Chelsea last match result score", score("Coventry", 3, 1)),
    ("the Celtics' last game", "Boston Celtics last game result score", score("Cavaliers|Cavs|Cleveland", 134, 120)),
    ("the Raptors' last game", "Toronto Raptors last game result score", score("Pelicans|New Orleans", 108, 95)),
    ("the Suns' last game", "Phoenix Suns last game result score", score("Warriors|Golden State", 110, 107)),
    ("the Celtics' next game", "Boston Celtics next game schedule", ["Bulls|Chicago", r"(?:Dec\w*\.? 30|30 Dec|12/30|12-30)"]),
    ("Liverpool's next game", "Liverpool next match fixture", ["Villa", r"(?:Dec\w*\.? 30|30(?:th)? Dec|30/12|12-30)"]),
    ("top of LaLiga", "LaLiga table standings leader", ["Barcelona|Barça", r"(?<!\d)51(?!\d)"]),
    ("top of the Bundesliga", "Bundesliga table standings leader", ["Leverkusen", r"(?<!\d)31(?!\d)"]),
]
OFFICES = [
    ("Brazil", "president of Brazil", ["Lula"]),
    ("Australia", "prime minister of Australia", ["Albanese"]),
    ("the Commission", "President of the European Commission", ["Leyen"]),
    ("South Korea", "president of South Korea", ["Lee Jae"]),
    ("London", "mayor of London", ["Khan"]),
    ("Italy", "prime minister of Italy", ["Meloni"]),
]
# By their pages' age alone.
NEWS = [
    ("the Mars rovers", "Mars rover news", []),
    ("the Panama Canal", "Panama Canal news", []),
    ("SpaceX", "SpaceX news this week", []),
    ("Vietnam's economy", "Vietnam economy news", []),
    ("the Skytree's hours", "Tokyo Skytree opening hours", []),
    ("the Empire State's hours", "Empire State Building observatory opening hours", []),
    ("a PlayStation 5", "PlayStation 5 price US", []),
]
WAYS = ("month", "day")


def query(words, way, today):
    return f"{words} {today.day if way == 'day' else ''} {today:%B %Y}".replace("  ", " ")


def has(page, wanted):
    text = f"{page.get('title') or ''} {page.get('summary') or page.get('text') or ''}"
    return all(re.search(want, text, re.I) for want in wanted)


def ages(pages, today):
    days = []
    for page in pages:
        try:
            days.append((today - datetime.date.fromisoformat((page.get("date") or "")[:10])).days)
        except ValueError:
            pass
    return sorted(days)


def search(words, key):
    """The pages, or None: it failed, which is no answer about pages."""
    asked = urllib.request.Request(f"{RELAY.rstrip('/')}/v1/tools/search", json.dumps({"query": words, "count": 5}).encode(),
                                   {"Authorization": f"Bearer {key}", "Content-Type": "application/json", "User-Agent": "look-count"})
    try:
        with urllib.request.urlopen(asked, timeout=15) as answer:
            return json.load(answer)["results"][:5]
    except (OSError, ValueError, KeyError) as why:
        print(f"   a search failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def lamp_search(words, token):
    """As [`search`], by the lamp's own door. Pages of the other engine have no date and are no answer about the first."""
    asked = urllib.request.Request(f"{LAMP}?{urllib.parse.urlencode({'q': words, 'format': 'json'})}", headers={"Authorization": f"Bearer {token}"})
    try:
        with urllib.request.urlopen(asked, timeout=15) as answer:
            return from_lamp(json.load(answer))
    except (OSError, ValueError, KeyError) as why:
        print(f"   a search failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def from_lamp(answer):
    pages = answer["results"]
    if any(page.get("engine") != "deepseek" for page in pages):
        print("   a search failed: the first engine gave nothing", flush=True)
        return None
    return [{"title": page.get("title"), "summary": page.get("content"), "date": page.get("publishedDate")} for page in pages]


def middle(values):
    return sorted(values)[len(values) // 2] if values else None


def table(name, asked, today, find):
    """`find(words)` gives the pages. Returns, a way, how many have it, how many have no page, and the newest pages' ages."""
    print(f"\n## {name}\n\n| | month: newest, days · pages · has it | day: newest, days · pages · has it |\n|---|---|---|")
    sums = {way: {"has": 0, "none": 0, "failed": 0, "newest": []} for way in WAYS}
    for what, words, wanted in asked:
        cells = []
        for way in WAYS:
            pages, it = find(query(words, way, today)), sums[way]
            if pages is None:
                it["failed"] += 1
                cells.append("failed")
                continue
            old = ages(pages, today)
            it["newest"] += old[:1]
            it["none"] += not pages
            found = bool(wanted) and any(has(page, wanted) for page in pages)
            it["has"] += found
            cells.append(f"{old[0] if old else '?'} · {len(pages)}" + (f" · {'yes' if found else 'no'}" if wanted else ""))
        print(f"| {what} | {' | '.join(cells)} |", flush=True)
    for way in WAYS:
        it = sums[way]
        print(f"\n{way}: has it {it['has']} of {len(asked)}" if asked[0][2] else f"\n{way}:", f"· no page {it['none']} · failed {it['failed']} · the newest page is {middle(it['newest'])} days old in the middle")
    return sums


def test():
    today = datetime.date(2026, 12, 29)
    assert query("Mars rover news", "day", today) == "Mars rover news 29 December 2026"
    assert query("Mars rover news", "month", today) == "Mars rover news December 2026"
    hull = dict((what, wanted) for what, _, wanted in MOVES)["Liverpool's last game"]
    assert has({"title": "Hull City 1-1 Liverpool"}, hull) and has({"summary": "held at Hull, 1 – 1"}, hull)
    assert not has({"title": "Hull v Liverpool, 26 December, 15:00"}, hull) and not has({"title": "Liverpool 2-1 Spurs"}, hull)
    assert not has({"title": "Hull 11-1"}, hull) and not has({"title": "Hull"}, hull)
    chelsea = dict((what, wanted) for what, _, wanted in MOVES)["Chelsea's last game"]
    assert has({"text": "Coventry City 1–3 Chelsea"}, chelsea)
    assert ages([{"date": "2026-12-20T10:00:00Z"}, {"date": None}, {"date": "soon"}, {"date": "2026-12-28"}], today) == [1, 9]
    sums = table("a test", MOVES[:2], today, lambda words: [{"title": "Hull 1-1", "date": "2026-12-26"}] if "29" in words else None)
    assert sums["day"]["has"] == 1 and sums["day"]["newest"] == [3, 3] and sums["month"]["failed"] == 2
    given = {"title": "Hull 1-1", "content": "x", "publishedDate": "2026-12-26", "engine": "deepseek"}
    assert has(from_lamp({"results": [given], "unresponsive_engines": []})[0], hull)
    assert from_lamp({"results": [given], "unresponsive_engines": [["duckduckgo", "still out"]]})
    assert from_lamp({"results": [{**given, "engine": "duckduckgo"}], "unresponsive_engines": [["deepseek", "timeout"]]}) is None
    print("ok")


def main():
    if "--test" in sys.argv[1:]:
        return test()
    now = datetime.datetime.now(ZONE)
    if now >= OVER:
        sys.exit("some of these teams have played again: what is so must be looked up anew")
    lamp = "--lamp" in sys.argv[1:]
    if lamp:
        with open(sys.argv[sys.argv.index("--lamp") + 1], encoding="utf-8") as file:
            key = file.read().strip()
    else:
        key = os.environ["PAI_RELAY_KEY"]
    apart, ask, last = LAMP_APART_S if lamp else APART_S, lamp_search if lamp else search, [0.0]

    def find(words):
        time.sleep(max(0.0, last[0] + apart - time.monotonic()))
        last[0] = time.monotonic()
        return ask(words, key)
    print(f"asked at {now:%d %b, %H:%M}")
    moves = table("What moves", MOVES, now.date(), find)
    offices = table("Who holds an office", OFFICES, now.date(), find)
    news = table("News, hours, a price", NEWS, now.date(), find)
    everything = (moves, offices, news)
    failed = sum(it[way]["failed"] for it in everything for way in WAYS)
    print(f"\n## The bars\n\nsearches that failed: {failed}" + (" · **with more than three no verdict**" if failed > 3 else ""))
    day, month = moves["day"]["has"], moves["month"]["has"]
    print(f"- what is so is on a page: month {month}, day {day} of {len(MOVES)}: {'held' if day >= 11 and day >= month + 3 else '**missed**'}")
    print(f"- offices: month {offices['month']['has']}, day {offices['day']['has']} of {len(OFFICES)}: {'held' if offices['day']['has'] >= offices['month']['has'] else '**missed**'}")
    none = {way: sum(it[way]["none"] for it in everything) for way in WAYS}
    print(f"- no page at all: month {none['month']}, day {none['day']}: {'held' if none['day'] <= none['month'] + 1 else '**missed**'}")


if __name__ == "__main__":
    main()
