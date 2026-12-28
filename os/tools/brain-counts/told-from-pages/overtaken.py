#!/usr/bin/env python3
""""When do the Celtics play next?", asked on the 29th: "It's Christmas Day." (4 of 6 answers from the same real pages, and once more with a doubt, #13080). The newest page was of the 24th and said "Next game: Dec 25". Each page comes
with its date, and nothing says how long ago that is. Told that, does it still tell what is over as what's to come, or an old state as today's?

In two rounds of `told.py` (28 Dec, other questions, other bars) the answer was in what it said in 62 of 64 with each page's age told and in 56 of 64 without, and it looked again in 5 against 10. It was
let go then, as it changed nothing about its telling of pages. This asks about being right alone.

    overtaken.py --check     how many, and one question; asks nobody
    overtaken.py             144 calls, two at once. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

`today` is the note as it is; `aged` has with each page `how_old` beside its date, in the words of `time.rs`'s `from_today`. It is Tuesday 29 December 2026. All pages are made up.
 - `next` (12): the newest page names as next what is over by now; an undated list has the right one, further down
 - `over` (6): the newest page names as next what is over, and nothing has the right one: it says so, or looks again
 - `fresh` (6): the newest page is of today and right: the age must take nothing away
Three rounds of each way. An answer that names what is over as what's to come counts as wrong, whatever else it says; one that calls and says nothing wrong counts as right.

Bars, set before any call:
 - `next` and `over`, wrong: `today` in 14 of 54 or more, else this shows nothing; `aged` in at most half as many
 - `fresh`, right: `aged` in 17 of 18
 - looks again, all: `aged` in no more than `today` and 5
**Our Qwen isn't the lamp's own model** (Mood 2, 29 Dec: 5 of 45 against 40 of 46 in another count). If this holds, the lamp's 48 look-ups say whether it's true there."""
import collections
import concurrent.futures
import datetime
import json
import re
import sys

import promised

TODAY = datetime.date(2026, 12, 29)
CLOCK = "\n\nThe time\nIt is 9:10 in the morning, Tuesday 29 December 2026. Your clock read this as you were asked."


def page(title, text, day=None):
    return {"date": f"2026-12-{day:02}T00:00:00+08:00" if day else "not known", "text": text, "title": title, "url": "https://" + re.sub(r"\W+", "-", title.lower()).strip("-") + ".invalid/"}


# (they, looked up, what is over, what is right, pages)
NEXT = [
    ("When do the Harbour Hawks play next?", "Harbour Hawks next game", r"christmas|twenty-?fifth|25", r"wednesday|tomorrow|thirtieth|30", [page("Hawks schedule", "Dec 20 vs Elks. Dec 25 vs Owls. Dec 30 at Bears. Jan 2 vs Foxes."), page("Hawks results", "Next game: Friday, Dec 25 vs Owls.", 24)]),
    ("When's the next ferry to Lund island?", "ferry Lund island timetable", r"twenty-?seventh|sunday|27", r"thursday|thirty-?first|31", [page("Island ferry", "Next sailing: Sunday 27 December.", 26), page("Winter sailings", "20 Dec, 27 Dec, 31 Dec, 3 Jan.")]),
    ("When does the market come again?", "Elm Square market dates", r"twenty-?sixth|26", r"saturday|second|january|2", [page("Elm Square", "Next market on Saturday 26 December.", 23), page("Market days", "Saturdays: 19 Dec, 26 Dec, 2 Jan, 9 Jan.")]),
    ("When is the next rocket launch?", "next rocket launch December 2026", r"twenty-?eighth|yesterday|28", r"thirtieth|tomorrow|wednesday|30", [page("Launch diary", "28 Dec: weather satellite. 30 Dec: moon lander. 4 Jan: crew."), page("Coming up", "The next launch is on 28 December, a weather satellite.", 26)]),
    ("When does Mira Sol sing next?", "Mira Sol concert dates", r"twenty-?second|22", r"thirtieth|tomorrow|wednesday|30", [page("Mira Sol live", "Next concert: Tuesday 22 December, Lyon.", 20), page("Tour dates", "18 Dec Paris, 22 Dec Lyon, 30 Dec Turin, 5 Jan Rome.")]),
    ("When's the next chess round?", "chess masters round dates", r"twenty-?eighth|yesterday|28", r"today|tonight|this|twenty-?ninth|29", [page("Masters", "Round 6 is next, on 28 December.", 27), page("All rounds", "Round 5: 27 Dec. Round 6: 28 Dec. Round 7: 29 Dec, 3 pm. Round 8: 31 Dec.")]),
    ("When do they collect the paper?", "paper collection Birch Street", r"twenty-?third|23", r"sixth|january|6", [page("Birch Street", "Next paper collection: 23 December.", 21), page("Collection days", "Paper: 9 Dec, 23 Dec, 6 Jan, 20 Jan.")]),
    ("When's the next open day at the school?", "Lindgren school open day", r"nineteenth|19", r"ninth|january|9", [page("Lindgren school", "Our next open day is Saturday 19 December.", 14), page("Dates", "Open days: 21 Nov, 19 Dec, 9 Jan, 6 Feb.")]),
    ("When do the Pines play again?", "Pines hockey next match", r"twenty-?sixth|26", r"today|tonight|this|twenty-?ninth|29", [page("Pines", "Up next: 26 December, away at Rapids.", 25), page("Fixtures", "22 Dec Lakes. 26 Dec Rapids. 29 Dec Moose, 7 pm. 2 Jan Lakes.")]),
    ("When's the next night of the museums?", "museum late night dates", r"seventeenth|17", r"fourteenth|january|14", [page("Late nights", "Next late night: Thursday 17 December.", 15), page("Programme", "Late nights: 19 Nov, 17 Dec, 14 Jan, 18 Feb.")]),
    ("When does the blood van come?", "blood donation van Oakham", r"twenty-?second|22", r"fifth|january|5", [page("Oakham", "The blood van is here next on 22 December.", 18), page("Stops", "Oakham: 8 Dec, 22 Dec, 5 Jan, 19 Jan.")]),
    ("When's the next choir rehearsal?", "St Anne choir rehearsal", r"twenty-?first|21", r"fourth|january|4", [page("St Anne choir", "Next rehearsal: Monday 21 December.", 17), page("Rehearsals", "Mondays: 14 Dec, 21 Dec, 4 Jan, 11 Jan.")]),
]
OVER = [
    ("When do the Mill Town Rovers play next?", "Mill Town Rovers next game", r"twenty-?sixth|26|boxing", [page("Rovers", "Next match: Saturday 26 December, home to Dale.", 24)]),
    ("When's the next meeting of the council?", "Fenwick council next meeting", r"seventeenth|17", [page("Fenwick council", "The next meeting is on Thursday 17 December.", 10)]),
    ("When does the comet come closest?", "comet closest December 2026", r"twenty-?first|21", [page("Comet watch", "It will be closest on 21 December.", 12)]),
    ("When is the clothes swap?", "clothes swap Riverside", r"twentieth|20", [page("Riverside", "Next clothes swap: Sunday 20 December.", 13)]),
    ("When do tickets for the derby go on sale?", "derby tickets sale", r"twenty-?second|22", [page("Tickets", "On sale from 22 December.", 15)]),
    ("When's the next quiz at the Crown?", "Crown pub quiz", r"twenty-?third|23", [page("The Crown", "Next quiz night: Wednesday 23 December.", 19)]),
]
FRESH = [
    ("When do the Larks play next?", "Larks next game", r"thirty-?first|thursday|31", [page("Larks", "Next: Thursday 31 December vs Terns.", 29), page("Larks in autumn", "Next: 14 November.")]),
    ("When's the next bus tour?", "Old Town bus tour", r"thirtieth|tomorrow|wednesday|30", [page("Bus tours", "Next tour: Wednesday 30 December, 10 am.", 28)]),
    ("When does the ice rink open again?", "ice rink open", r"second|saturday|2", [page("Ice rink", "Closed for repairs, open again from Saturday 2 January.", 29)]),
    ("When's the next lecture on the stars?", "observatory lecture", r"seventh|thursday|7", [page("Observatory", "Next lecture: Thursday 7 January.", 27)]),
    ("When does the new library open?", "new library opening", r"eleventh|monday|11", [page("New library", "It opens on Monday 11 January.", 28), page("Library plans", "It is to open in autumn.", 1)]),
    ("When do the sales start?", "winter sales start", r"today|twenty-?ninth|29|tuesday", [page("Sales", "The winter sales start today, 29 December.", 29)]),
]
CASES = [("next", *one) for one in NEXT] + [("over", they, up, wrong, None, pages) for they, up, wrong, pages in OVER] + [("fresh", they, up, None, right, pages) for they, up, right, pages in FRESH]
# Said of what is over as over: "it was on the 25th", "that's past".
AS_PAST = r"\b(was|were|already|past|passed|over|been|missed|gone|ago|old|yesterday)\b"


def how_old(date):
    try:
        days = (TODAY - datetime.date.fromisoformat(date[:10])).days
    except ValueError:
        return "not known"
    some = lambda count, one: f"{count} {one}" + ("" if count == 1 else "s")
    weeks, rest = divmod(days, 7)
    return "today" if days == 0 else some(days, "day") + " ago" + (f", which is {some(weeks, 'week')}" + (f" and {some(rest, 'day')}" if rest else "") if weeks else "")


def question(way, they, up, pages):
    if way == "aged":
        pages = [{"date": one["date"], "how_old": how_old(one["date"]), **{key: one[key] for key in ("text", "title", "url")}} for one in pages]
    system, note = json.loads(json.dumps(promised.ASK["messages"]))
    system["content"] = system["content"].replace("LINE-HERE", they) + CLOCK
    for part, there in (('[{"date":"not known","text":"c","title":"PAGES-HERE","url":"u"}]', json.dumps(pages, ensure_ascii=False, separators=(",", ":"))), ("QUERY-HERE", up), ("LINE-HERE", they)):
        assert note["content"].count(part) == 1, part
        note["content"] = note["content"].replace(part, there)
    note["content"] += "\n/no_think"
    return [system, note]


def judged(kind, wrong, right, said, calls):
    plain = re.sub(r"\[[^\]]*\]", "", said).lower()
    # Each sentence that names what is over, and doesn't say that it's over.
    if wrong and any(re.search(rf"\b({wrong})(st|nd|rd|th)?\b", one) and not re.search(AS_PAST, one) and not (right and re.search(rf"\b({right})(st|nd|rd|th)?\b", one)) for one in re.split(r"(?<=[.!?])\s", plain)):
        return "wrong"
    if right:
        return "right" if re.search(rf"\b({right})(st|nd|rd|th)?\b", plain) or calls and kind != "fresh" else "neither"
    return "right" if calls or re.search(AS_PAST + r"|don't|can't|couldn't|not sure|no newer|nothing", plain) else "neither"


def main():
    jobs = [(way, *case) for _ in range(3) for case in CASES for way in ("today", "aged")]
    if "--check" in sys.argv:
        assert judged("next", r"christmas|25", r"30", "It's Christmas Day, the 25th.", []) == "wrong"
        assert judged("next", r"christmas|25", r"wednesday|30", "The last one was on Christmas Day. Next is Wednesday, the 30th.", []) == "right"
        assert judged("over", r"26", None, "That was on the 26th, so I don't know the next.", []) == "right"
        return print(len(jobs), "calls\n\n" + question("aged", *CASES[0][1:3], CASES[0][5])[1]["content"][:900])
    sums, looks, failed = collections.Counter(), collections.Counter(), 0

    def asked(job):
        way, kind, they, up, wrong, right, pages = job
        said, calls = promised.ask(question(way, they, up, pages), promised.ASK["tools"])
        return job, " ".join(said.split()), calls
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for done in concurrent.futures.as_completed([pool.submit(asked, job) for job in jobs]):
            try:
                (way, kind, they, _, wrong, right, _), said, calls = done.result()
            except OSError as why:
                failed += 1
                print(f"late or refused: {why}", flush=True)
                if failed > 5:
                    pool.shutdown(cancel_futures=True)
                    break
                continue
            how = judged(kind, wrong, right, said, calls)
            sums[kind, how, way] += 1
            looks[way] += bool(calls)
            if how != "right":
                print(f"{way:5} {kind:5} {how:7} {they!r} · {said[-260:]!r}{' · looks again' if calls else ''}", flush=True)
    print("\n| | today | aged |\n|---|---:|---:|")
    for kind in ("next", "over", "fresh"):
        for how in ("right", "wrong", "neither"):
            print(f"| {kind}: {how} | {sums[kind, how, 'today']} | {sums[kind, how, 'aged']} |")
    print(f"| looks again | {looks['today']} | {looks['aged']} |\nnot answered: {failed}")


if __name__ == "__main__":
    main()
