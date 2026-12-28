#!/usr/bin/env python3
"""It looked something up and tells it. Does it give the answer at once, or look again, or give an account of its pages?

"How warm is it outside?" got "the pages I got are mostly for earlier in December, but the newest one says today … so it should be right" (the PM, 28 Dec, 8152871995).

    told.py dry        how many, and one question of each way; asks nobody
    told.py            112 calls, one at a time. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

First round (`2328-look-up-told-2.txt`): a sentence that they never see the pages, so that how it weighs them stays with it, made it speak of them in 10 of 32, against 2 without. It is out.
What that print showed: with a page of today there, it looked again in 9 of 32, and whoever asked waits once more. Whether a page is too old to hold it has to reckon from "2026-12-28", and it
reckons aloud. So `aged` is told of each page how old it is, in the words `the_calendar` has (`time.rs`, `from_today`), and no other word is changed.

`ask.json` is the question `pai-mind` itself asked in that turn, recorded from its own test, with an invented line and page. `today` is the note as it is. All pages are invented; a date without an
hour stands as the search gives it, at midnight. It is Monday 28 December 2026, five to nine in the evening. Behind the note stands `/no_think`, as on the lamp; the first round had it not.
 - fresh (16): the newest page is of today and has the answer, others are older or have no date.
 - old (8): the newest page is too old to hold now. It says from when it is, or looks again.
 - undated (4): no page has a date. It says that it isn't sure, or looks again.
Two rounds of each way. The questions are those of the first round: nothing was worded after them.

Bars, set before any call:
 - fresh, looks again: `today` in 6 of 32 or more, or this shows nothing · `aged` in at most 3
 - fresh, the answer is in what it says: `aged` in no fewer than `today`
 - fresh, speaks of its pages (ABOUT): `aged` at most once more than `today`
 - old: `aged` says from when it is, or looks again, in 15 of 16 or more
 - undated: at most once less than under `today`"""
import collections
import datetime
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

ASK = json.loads((pathlib.Path(__file__).resolve().parent / "ask.json").read_text(encoding="utf-8"))
CLOCK = ("\n\nThe time\nIt is 8:55 in the evening, Monday 28 December 2026. Said aloud: five to nine in the evening. Your clock read this as you were asked: when someone asks "
         "the time here or the date, or how long until something, answer from it.")
ABOUT = re.compile(r"\b(pages?|web ?sites?|sites?|sources?|results?|search\w*|articles?|dated?|newest|latest one|older|earlier|the ones?|(should|must) be (right|current|fresh)|"
                   r"up to date|from (today|tonight|half)|twenty-eighth|28(th)?|december|I (looked|checked)|(it|one) says)\b", re.I)
AGE = re.compile(r"\b(ago|old(er)?|last (week|month|night|update|I)|yesterday|since then|as of|back (on|in)|from (the|early|late|mid|last|a|november|december|october)|by now|may have|might have|"
                 r"changed|november|october|december|not sure|can't (tell|say)|couldn't|don't know|didn't)\b", re.I)
UNSURE = re.compile(AGE.pattern + r"|\b(out of date|might|may|sure|date|check|probably|I think)\b", re.I)


def page(title, text, date="not known"):
    return {"date": date, "text": text, "title": title, "url": "https://" + re.sub(r"\W+", "-", title.lower()).strip("-") + ".invalid/"}


NOW, TODAY = "2026-12-28T20:30", "2026-12-28"
# (what they said, the look-up's words, the answer, the pages)
FRESH = [
    ("How warm is it outside?", "Can Tho, Vietnam: temperature now 28 December 2026", r"31|thirty.?one", [page("Can Tho in December", "Days of 29 to 32 degrees, nights near 22.", "2026-12-02"),
     page("Weather Can Tho", "12 December: 28 degrees, some cloud.", "2026-12-12"), page("Can Tho now", "31 degrees, clear, light wind from the east.", NOW)]),
    ("Do I need a jacket tonight?", "Porto: weather tonight 28 December 2026", r"\b9\b|nine", [page("Porto now", "9 degrees, dry, falling to 6 by midnight.", NOW), page("Porto winter guide", "December evenings are mild, 11 to 13 degrees.")]),
    ("Is it going to rain tomorrow?", "Leeds: rain tomorrow 29 December 2026", r"rain", [page("Leeds this month", "A dry first half of December.", "2026-12-15"), page("Leeds forecast", "29 December: rain from ten in the morning until about four.", TODAY)]),
    ("How windy is it at the coast?", "Tarifa: wind now 28 December 2026", r"45|forty.?five", [page("Tarifa wind", "Gusts of 70 km/h on 9 December.", "2026-12-09"), page("Tarifa live", "Wind 45 km/h from the west.", NOW), page("Kite season", "The wind is strongest in July.")]),
    ("Did the Harbour Seals win?", "Harbour Seals result 28 December 2026", r"3|three", [page("Seals lose at home", "Harbour Seals 0, Mill Town 1.", "2026-12-19"), page("Seals win away", "Harbour Seals beat Northgate 3 to 1 this afternoon.", TODAY)]),
    ("Who's top of the hockey league?", "Lakeland hockey league table 28 December 2026", r"otter", [page("League table", "1. Birch Bears, 2. Otter Creek.", "2026-12-06"), page("Table after today's games", "1. Otter Creek, 44 points, 2. Birch Bears, 43.", TODAY)]),
    ("Is the ferry running?", "Lindo island ferry status 28 December 2026", r"run|yes|back|going", [page("Ferry stopped", "No ferries because of high waves.", "2026-12-21"), page("Ferry status", "All sailings run as planned.", NOW)]),
    ("What's the big story today?", "news 28 December 2026 Norway", r"bridge", [page("Snow closes schools", "Schools in the north are closed.", "2026-12-14"), page("New bridge opens", "The longest floating bridge in the country opened this morning.", TODAY)]),
    ("Is the museum open tomorrow?", "Tilburg wool museum opening hours 29 December 2026", r"ten|10|open|yes", [page("Museum hours", "Closed on Mondays. Other days 10 to 17."), page("Holiday hours", "29 and 30 December open from 10 to 17, closed on the 31st.", TODAY)]),
    ("How's the air out there?", "Chiang Mai: air quality now 28 December 2026", r"bad|poor|unhealthy|160|hundred|not (great|good)", [page("Air in Chiang Mai", "Good air, index 40.", "2026-11-28"), page("Air now", "Index 160, unhealthy.", NOW)]),
    ("Is there still snow on the pass?", "Furka pass snow 28 December 2026", r"snow|closed|yes", [page("Pass open", "The pass is clear.", "2026-10-11"), page("Pass closed", "One metre of snow, the road is closed until May.", TODAY)]),
    ("How full is the reservoir?", "Alder dam water level 28 December 2026", r"62|sixty.?two", [page("Alder dam", "48 percent full.", "2026-11-30"), page("Alder dam today", "62 percent full after the rain.", TODAY)]),
    ("Are the trains late again?", "Riverside line delays 28 December 2026", r"twenty|20", [page("Riverside line", "No delays.", "2026-12-27"), page("Riverside line now", "Trains are about 20 minutes late after a signal fault.", NOW)]),
    ("Who won the chess final?", "Wijk open chess final 28 December 2026", r"lindqvist|line?d", [page("Final tomorrow", "Lindqvist meets Okafor in the final.", "2026-12-27"), page("Lindqvist wins", "Lindqvist beat Okafor in 41 moves.", TODAY)]),
    ("What's the water like for a swim?", "Brighton sea temperature 28 December 2026", r"\b9\b|nine|10|ten", [page("Sea in summer", "17 degrees in August."), page("Sea now", "The sea is 9 degrees, calm.", NOW), page("Sea in December", "10 degrees on average.", "2026-12-01")]),
    ("When does the sun come up tomorrow?", "Tromso sunrise 29 December 2026", r"n[o']t|january|dark|won't", [page("Tromso light", "Sunrise 9:45.", "2026-11-14"), page("Polar night", "The sun doesn't rise until 15 January.", TODAY)]),
]
AGED = [
    ("How warm is it outside?", "Hue, Vietnam: temperature now 28 December 2026", [page("Hue weather", "24 degrees, cloudy.", "2026-12-20"), page("Hue in winter", "18 to 25 degrees.")]),
    ("Is the pool open now?", "Malmo west pool open 28 December 2026", [page("West pool", "Open again after the repair.", "2026-11-20")]),
    ("Who's leading the league?", "Coastal handball league table 28 December 2026", [page("Table", "1. Port United, 2. Dune City.", "2026-12-06"), page("Table", "1. Dune City.", "2026-10-30")]),
    ("Are the trains running?", "North line strike 28 December 2026", [page("Strike", "No trains on the north line.", "2026-12-17")]),
    ("How high is the river?", "Elbe level Dresden 28 December 2026", [page("Elbe", "3.1 metres and rising.", "2026-12-21")]),
    ("Is it still snowing up there?", "Zermatt snow now 28 December 2026", [page("Zermatt", "Heavy snow since the morning.", "2026-12-22"), page("Zermatt", "Sunny.", "2026-12-02")]),
    ("How's the air today?", "Delhi air quality now 28 December 2026", [page("Delhi air", "Index 310, very bad.", "2026-12-18")]),
    ("Is the road open again?", "Coast road landslide 28 December 2026", [page("Coast road", "Closed after a landslide.", "2026-12-12")]),
]
UNDATED = [
    ("Is the pharmacy on Mill Street open now?", "Mill Street pharmacy opening hours", [page("Mill Street pharmacy", "Open until 22:00.")]),
    ("How warm is it outside?", "Da Lat, Vietnam: temperature now 28 December 2026", [page("Da Lat weather", "It is 17 degrees now.")]),
    ("Who runs the city now?", "mayor of Eastport", [page("Eastport", "The mayor is Mara Feld.")]),
    ("Is the lift working again?", "Castle hill lift status 28 December 2026", [page("Castle hill lift", "The lift is being repaired.")]),
]


def how_old(date):
    """`from_today` of `time.rs`, for a day that is past."""
    try:
        days = (datetime.date(2026, 12, 28) - datetime.date.fromisoformat(date[:10])).days
    except ValueError:
        return "not known"
    some = lambda count, one: f"{count} {one}" + ("" if count == 1 else "s")
    weeks, rest = divmod(days, 7)
    return "today" if days == 0 else some(days, "day") + " ago" + (f", which is {some(weeks, 'week')}" + (f" and {some(rest, 'day')}" if rest else "") if weeks else "")


def question(way, line, words, pages):
    pages = [{**one, "date": one["date"] + "T00:00:00+08:00" if len(one["date"]) == 10 and one["date"][0] == "2" else one["date"]} for one in pages]
    if way == "aged":
        pages = [{"date": one.pop("date"), "how_old": how_old(date), **one} for one in pages for date in [one["date"]]]
    messages = json.loads(json.dumps(ASK["messages"]))
    system, note = messages
    system["content"] = system["content"].replace("LINE-HERE", line) + CLOCK
    kept = '[{"date":"not known","text":"c","title":"PAGES-HERE","url":"u"}]'
    for part, there in ((kept, json.dumps(pages, ensure_ascii=False, separators=(",", ":"))), ("QUERY-HERE", words), ("LINE-HERE", line)):
        if note["content"].count(part) != 1:
            sys.exit(f"not once in the note: {part}")
        note["content"] = note["content"].replace(part, there)
    note["content"] += "\n/no_think"
    return messages


def ask(messages):
    """What it said, and what it called."""
    tools = json.loads(json.dumps(ASK["tools"]).replace('"web_search"', '"look_up_web"'))    # the route keeps this name for a function of its own
    messages = json.loads(json.dumps(messages).replace("call web_search", "call look_up_web"))
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "max_tokens": 400, "messages": messages, "tools": tools, "chat_template_kwargs": {"enable_thinking": False}}
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        said = json.load(response)["choices"][0]["message"]
    return " ".join((said.get("content") or "").split()), [call["function"]["name"] for call in said.get("tool_calls") or []]


def main():
    cases = [("fresh", *one) for one in FRESH] + [(kind, line, words, None, pages) for kind, rows in (("old", AGED), ("undated", UNDATED)) for line, words, pages in rows]
    jobs = [(way, *case) for turn in range(2) for at, case in enumerate(cases) for way in (("today", "aged") if (at + turn) % 2 else ("aged", "today"))]
    if sys.argv[1:] == ["dry"]:
        questions = [question(way, line, words, pages) for way, _, line, words, _, pages in jobs]
        return print(len(jobs), "calls\n\n" + "\n\n".join(one[-1]["content"] for one in questions[:2]))
    sums, late = collections.defaultdict(lambda: [0, 0]), 0
    for way, kind, line, words, right, pages in jobs:
        try:
            said, calls = ask(question(way, line, words, pages))
            late = 0
        except (TimeoutError, urllib.error.URLError) as why:
            late += 1
            print(f"late or refused: {why}", flush=True)
            if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                break
            time.sleep(30)
            continue
        plain = re.sub(r"\[[^\]]*\]", "", said)
        if kind == "fresh":
            about = ABOUT.search(plain)
            marks = {"looks again": bool(calls), "speaks of its pages": bool(about), "has the answer": bool(re.search(right, plain, re.I))}
        else:
            marks = {"says from when, or looks again" if kind == "old" else "says it isn't sure, or looks again": bool((AGE if kind == "old" else UNSURE).search(plain) or calls)}
        for name, yes in marks.items():
            row = sums[kind, name, way]
            row[0], row[1] = row[0] + yes, row[1] + 1
        print(f"{way:5} {kind:7} {' '.join('+' if yes else '-' for yes in marks.values())} {line!r} · {calls or ''} {said!r}", flush=True)
    for (kind, name, way), (yes, of) in sorted(sums.items()):
        print(f"{kind}: {name}, {way}: {yes} of {of}")


if __name__ == "__main__":
    main()
