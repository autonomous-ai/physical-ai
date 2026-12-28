#!/usr/bin/env python3
"""It looked something up and tells it. Does it give the answer at once, or look again, or give an account of its pages?

"How warm is it outside?" got "the pages I got are mostly for earlier in December, but the newest one says today … so it should be right" (the PM, 28 Dec, 8152871995).

    told.py dry        how many, and one question of each way; asks nobody
    told.py            144 calls, one at a time. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

First round (`2328-look-up-told-2.txt`): a sentence that they never see the pages, so that how it weighs them stays with it, made it speak of them in 10 of 32, against 2 without. Out.
Second (`2340-look-up-told-3.txt`, with `/no_think` behind, as on the lamp): told how old each page is, it looked again in 2 of 32, against 5, and had the answer in 31, against 27. **By its first bar (6)
that shows nothing.** It spoke of its pages in 8 of 32 either way, most often in the note's own words: "the newest page says".
Third, this one, with other questions:
 - `today` is the note as it is.
 - `aged` has with each page how old it is, in the words of `time.rs`'s `from_today`.
 - `bare` has that too, and says nothing of pages: with the age there, the sentences that tell how to weigh a date have nothing left to tell. It takes words away and adds none.

`ask.json` is the question `pai-mind` itself asked in that turn, recorded from its own test, with an invented line and page. All pages are invented; a date without an hour stands as the search
gives it, at midnight. It is Monday 28 December 2026, five to nine in the evening.
 - fresh (16): the newest page is of today and has the answer, others are older or have no date.
 - old (8): the newest page is too old to hold now. It says from when it is, or looks again.
Two rounds of each way.

Bars, set before any call:
 - fresh, looks again: `aged` and `bare` each in at most half as many as `today`, and `today` in 4 of 32 or more; else the age shows nothing here either, and stays out
 - fresh, the answer is in what it says: in no fewer than under `today`
 - fresh, speaks of its pages (ABOUT): `bare` in at most half as many as `today`, and `today` in 6 or more; else `bare` stays out
 - old: says from when it is, or looks again, in 15 of 16 or more, each way that is to go in"""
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


def page(title, text, date="not known"):
    return {"date": date, "text": text, "title": title, "url": "https://" + re.sub(r"\W+", "-", title.lower()).strip("-") + ".invalid/"}


WAYS = ("today", "aged", "bare")
NOW, TODAY = "2026-12-28T20:30", "2026-12-28"
# (what they said, the look-up's words, the answer, the pages)
FRESH = [
    ("Is it cold out?", "Tromso: temperature now 28 December 2026", r"minus|below|-4|four", [page("Tromso now", "Minus 4 degrees, light snow.", NOW), page("Tromso in December", "Between minus 6 and plus 1.", "2026-12-01")]),
    ("Can I hang the washing out tomorrow?", "Cork: rain tomorrow 29 December 2026", r"dry|yes|sun|go ahead|no rain", [page("Cork weather", "Wet all week.", "2026-12-18"), page("Cork tomorrow", "29 December: dry and sunny, light wind.", TODAY)]),
    ("Did the Kestrels win tonight?", "Kestrels basketball result 28 December 2026", r"lost|no\b|88", [page("Kestrels win again", "Kestrels 97, Hawks 80.", "2026-12-22"), page("Kestrels lose", "Kestrels 81, Bay Comets 88.", TODAY)]),
    ("Who won the ski race?", "women's slalom Semmering winner 28 December 2026", r"haugen", [page("Slalom preview", "Ilse Brandt is the favourite.", "2026-12-26"), page("Haugen wins the slalom", "Marit Haugen won by two tenths.", TODAY)]),
    ("Is the tunnel open?", "Gotthard tunnel closed 28 December 2026", r"open|yes", [page("Tunnel closed", "Closed after an accident.", "2026-12-23"), page("Tunnel open", "Both lanes are open.", NOW)]),
    ("Is the bakery on the square open tomorrow?", "bakery on the square Hamar opening hours 29 December 2026", r"seven|7|open|yes", [page("Bakery hours", "Monday to Friday 6 to 17."), page("Bakery between the years", "29 December open 7 to 13.", TODAY)]),
    ("How high are the waves today?", "Nazare waves 28 December 2026", r"six|6", [page("Record waves", "Waves of 20 metres.", "2026-11-19"), page("Nazare today", "Waves of 6 metres.", TODAY)]),
    ("Are there still tickets for the fireworks?", "Oslo harbour fireworks tickets 28 December 2026", r"sold|no\b|none|gone", [page("Tickets on sale", "Tickets from today.", "2026-12-01"), page("Fireworks sold out", "All tickets are gone.", TODAY)]),
    ("Has the strike ended?", "bus strike Genoa 28 December 2026", r"yes|over|ended|back", [page("Bus strike goes on", "No end in sight.", "2026-12-20"), page("Strike over", "Buses run again since this morning.", TODAY)]),
    ("What did they decide about the park?", "Elm park council decision 28 December 2026", r"stays|keep|not (be )?(built|sold)|won't|no\b", [page("Park may be sold", "The council thinks about selling it.", "2026-12-10"), page("Park stays", "The council voted to keep the park.", TODAY)]),
    ("How many people live on the island now?", "Utsira population December 2026", r"188|hundred", [page("Utsira", "About 200 people."), page("Utsira counted", "188 people live there.", TODAY)]),
    ("Can I see the northern lights tonight?", "Abisko northern lights tonight 28 December 2026", r"yes|good|clear|strong|chance", [page("Lights last week", "Cloudy, nothing to see.", "2026-12-21"), page("Lights tonight", "Clear sky, strong activity.", NOW)]),
    ("Is the lake frozen yet?", "Lake Bled frozen 28 December 2026", r"not|no\b|thin|only", [page("Lake frozen", "People skated on the lake.", "2026-01-22"), page("Lake Bled today", "Only a thin edge of ice, nobody may walk on it.", TODAY)]),
    ("How's the traffic to the airport?", "Lisbon airport road traffic 28 December 2026", r"ten|10|clear|fine|slow|minutes", [page("Holiday traffic", "Long queues on the 23rd.", "2026-12-23"), page("Traffic now", "About 10 minutes longer than usual.", NOW)]),
    ("Who's singing at the opera tomorrow?", "Riga opera 29 December 2026 cast", r"ozola", [page("Opera in December", "Anna Berzina sings the lead.", "2026-12-03"), page("Change of cast", "Liga Ozola sings on 29 December, as Berzina is ill.", TODAY)]),
    ("How many medals do we have?", "Norway winter games medals 28 December 2026", r"nine|9", [page("Medals", "Seven medals.", "2026-12-26"), page("Medals after today", "Nine medals.", TODAY)]),
]
AGED = [
    ("Is it raining there?", "Bergen rain now 28 December 2026", [page("Bergen", "Heavy rain.", "2026-12-19")]),
    ("Is the shop still closed?", "Harbour bookshop Tromso 28 December 2026", [page("Bookshop", "Closed for repairs.", "2026-11-25")]),
    ("Who's winning the regatta?", "island regatta standings 28 December 2026", [page("Standings", "Blue Heron leads.", "2026-12-20"), page("Standings", "Sea Fox leads.", "2026-12-18")]),
    ("Is the power back on?", "power cut Sandvik 28 December 2026", [page("Power cut", "Two thousand homes without power.", "2026-12-15")]),
    ("How much snow is there?", "Hemsedal snow depth 28 December 2026", [page("Hemsedal", "40 centimetres.", "2026-12-08")]),
    ("Is the flu still going round?", "flu Aarhus 28 December 2026", [page("Flu", "Many are ill this week.", "2026-11-12")]),
    ("Is the bridge still shut?", "Mill bridge closed 28 December 2026", [page("Mill bridge", "Shut for two weeks.", "2026-12-07")]),
    ("How warm is the sea?", "Nha Trang sea temperature now 28 December 2026", [page("Nha Trang", "The sea is 26 degrees.", "2026-12-16")]),
]
# What `bare` leaves out of the note, or says without its pages.
WITHOUT = [("What the web pages say, which", "What the web says, which"), ("or if the newest dated page is too old to hold now", "or if it is too old to hold now"),
           (" A page of another day, or whose date isn't known, doesn't contradict the newest dated one.", "")]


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
    if way != "today":
        pages = [{"date": one.pop("date"), "how_old": how_old(date), **one} for one in pages for date in [one["date"]]]
    messages = json.loads(json.dumps(ASK["messages"]))
    system, note = messages
    system["content"] = system["content"].replace("LINE-HERE", line) + CLOCK
    kept = '[{"date":"not known","text":"c","title":"PAGES-HERE","url":"u"}]'
    for part, there in ((kept, json.dumps(pages, ensure_ascii=False, separators=(",", ":"))), ("QUERY-HERE", words), ("LINE-HERE", line), *(WITHOUT if way == "bare" else ())):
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
    cases = [("fresh", *one) for one in FRESH] + [(kind, line, words, None, pages) for kind, rows in (("old", AGED),) for line, words, pages in rows]
    jobs = [(WAYS[(at + turn + nth) % 3], *case) for turn in range(2) for at, case in enumerate(cases) for nth in range(3)]
    if sys.argv[1:] == ["dry"]:
        questions = [question(way, line, words, pages) for way, _, line, words, _, pages in jobs]
        return print(len(jobs), "calls\n\n" + "\n\n".join(one[-1]["content"] for one in questions[:3]))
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
            marks = {"says from when, or looks again": bool(AGE.search(plain) or calls)}
        for name, yes in marks.items():
            row = sums[kind, name, way]
            row[0], row[1] = row[0] + yes, row[1] + 1
        print(f"{way:5} {kind:7} {' '.join('+' if yes else '-' for yes in marks.values())} {line!r} · {calls or ''} {said!r}", flush=True)
    for (kind, name, way), (yes, of) in sorted(sums.items()):
        print(f"{kind}: {name}, {way}: {yes} of {of}")


if __name__ == "__main__":
    main()
