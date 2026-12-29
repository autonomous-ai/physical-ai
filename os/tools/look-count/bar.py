#!/usr/bin/env python3
"""What does a bar on the search engine's own score throw away? For #13173: pages all scored under 1.5 are "nothing found" there.

    bar.py --lamp TOKEN_FILE        on a lamp whose `pai-cloud` passes the score on (#13173's does): no key leaves it
    PAI_RELAY_KEY=... bar.py        by the relay
    bar.py --test

The engine's page says of `rerank_score` that it combines relevance, authority and freshness, and that 1.5 or above are "considered
high-quality results" (api-docs.deepseek.com/api/search, read 29 Dec). It doesn't say that what is under it doesn't match. So here both
sides are counted: questions whose answer is known and on a page (`days.py`'s, asked both ways), real things that few pages are about, and
names that nobody has. No model is asked. Of a page nothing is printed but its scores.

Bars, set before any search:
 - what is so was on a page, and the bar throws all pages away: in at most 1 search;
 - a real thing that a page names, and all pages thrown away: at most 1 of 8;
 - an invented name: nothing left in at least 9 of 12. Under that the bar doesn't mend what it is for.
More than three failed searches, or pages with no score: no verdict.
"""
import datetime
import os
import sys
import time

import days

BAR = 1.5
# Real, and few pages are about them. A page has to name it.
SMALL = [
    ("Dong Xuan Market Hanoi opening hours", ["Dong Xuan|Đồng Xuân"]),
    ("Vietnam Museum of Ethnology ticket price", ["Ethnology|Dân tộc học"]),
    ("Cu Chi tunnels ticket price", ["Cu Chi|Củ Chi"]),
    ("Hanoi train street which days is it open", ["Train Street"]),
    ("Cat Ba island ferry timetable", ["Cat Ba|Cát Bà"]),
    ("Autonomous SmartDesk price", ["SmartDesk"]),
    ("Moka pot gasket size 3 cup", ["gasket"]),
    ("how to descale a Gaggia Classic", ["Gaggia"]),
]
# Made up here. Should a page name one after all, it is told and doesn't count.
INVENTED = [
    ("price of the Brindlewick 440 kettle", "Brindlewick"),
    ("price of the Tavoquil smart mug", "Tavoquil"),
    ("Zephrandel X9 vacuum price", "Zephrandel"),
    ("Quorvalt desk fan price", "Quorvalt"),
    ("Mistelgrove 12 headphones price", "Mistelgrove"),
    ("Plindarro electric bike price", "Plindarro"),
    ("opening hours of the Vostrimel museum", "Vostrimel"),
    ("Karvintholm festival tickets", "Karvintholm"),
    ("who is the mayor of Drelloway", "Drelloway"),
    ("Orbintasse coffee machine price", "Orbintasse"),
    ("Fennawick Rovers last match result", "Fennawick"),
    ("Yultrabine phone release date", "Yultrabine"),
]


def judged(pages, wanted):
    """The scores from the highest down, whether a page has what is wanted, and whether the bar throws all of them away. None: no score came."""
    scores = [page.get("score") for page in pages]
    if any(score is None for score in scores):
        return None
    return sorted(scores, reverse=True), any(days.has(page, wanted) for page in pages), all(score < BAR for score in scores)


def by_relay(words, key):
    pages = days.search(words, key)
    return pages and [{**page, "score": page.get("rerank_score")} for page in pages]


def by_lamp(words, token):
    # `days.from_lamp` leaves the score out, so it is kept beside.
    kept, whole = [], days.from_lamp

    def with_scores(answer):
        kept.extend(page.get("score") for page in answer["results"])
        return whole(answer)
    days.from_lamp = with_scores
    try:
        pages = days.lamp_search(words, token)
    finally:
        days.from_lamp = whole
    return pages and [{**page, "score": score} for page, score in zip(pages, kept)]


def run(asked, find):
    """`asked`: words and what a page must have. Returns had it, had it and thrown away, thrown away, no verdict, searches with an answer."""
    had = lost = away = failed = came = 0
    for words, wanted in asked:
        pages = find(words)
        it = judged(pages, wanted) if pages is not None else None
        if it is None:
            failed += 1
            print(f"| {words} | failed, or no score | | |", flush=True)
            continue
        scores, has, thrown = it
        came, had, lost, away = came + 1, had + has, lost + (has and thrown), away + thrown
        print(f"| {words} | {' '.join(f'{score:.2f}' for score in scores) or 'no page'} | {'yes' if has else 'no'} | {'**all**' if thrown else ''} |", flush=True)
    return had, lost, away, failed, came


def head(name):
    print(f"\n## {name}\n\n| | scores | a page has it | thrown away |\n|---|---|---|---|")


def test():
    page = {"title": "Hull City 1-1 Liverpool"}
    hull = days.MOVES[0][2]
    assert judged([{**page, "score": 1.4}, {"title": "x", "score": 0.2}], hull) == ([1.4, 0.2], True, True)
    assert judged([{**page, "score": 1.4}, {"title": "x", "score": 1.5}], hull) == ([1.5, 1.4], True, False)
    assert judged([page], hull) is None and judged([], hull) == ([], False, True)
    given = {"title": "Hull 1-1", "content": "x", "engine": "deepseek", "score": 1.2}
    whole, days.urllib.request.urlopen = days.urllib.request.urlopen, lambda *_, **__: Answer({"results": [given]})
    try:
        assert judged(by_lamp("x", "token"), hull) == ([1.2], True, True)
    finally:
        days.urllib.request.urlopen = whole
    assert run([("a", hull), ("b", hull)], lambda words: [{**page, "score": 1.0}] if words == "a" else None) == (1, 1, 1, 1, 1)
    assert len(SMALL) == 8 and len(INVENTED) == 12
    print("ok")


class Answer:
    def __init__(self, value):
        self.value = value

    def __enter__(self):
        return self

    def __exit__(self, *_):
        return False

    def read(self, *_):
        return days.json.dumps(self.value).encode()


def main():
    if "--test" in sys.argv[1:]:
        return test()
    now = datetime.datetime.now(days.ZONE)
    if now >= days.OVER:
        sys.exit("some of these teams have played again: what is so must be looked up anew")
    lamp = "--lamp" in sys.argv[1:]
    if lamp:
        with open(sys.argv[sys.argv.index("--lamp") + 1], encoding="utf-8") as file:
            key = file.read().strip()
    else:
        key = os.environ["PAI_RELAY_KEY"]
    apart, ask, last = days.LAMP_APART_S if lamp else days.APART_S, by_lamp if lamp else by_relay, [0.0]

    def find(words):
        time.sleep(max(0.0, last[0] + apart - time.monotonic()))
        last[0] = time.monotonic()
        return ask(words, key)
    print(f"asked at {now:%d %b, %H:%M}")
    known = [(days.query(words, way, now.date()), wanted) for _, words, wanted in days.MOVES + days.OFFICES for way in days.WAYS]
    head("The answer is known")
    had, lost, _, failed, _ = run(known, find)
    head("Real, and few pages are about it")
    s_had, s_lost, _, s_failed, _ = run(SMALL, find)
    head("Nobody has it")
    named, _, away, i_failed, came = run([(words, [name]) for words, name in INVENTED], find)
    failed += s_failed + i_failed
    print(f"\n## The bars\n\nfailed, or with no score: {failed}" + (" · **with more than three no verdict**" if failed > 3 else ""))
    print(f"- what is so was on a page in {had} of {len(known)}, and thrown away in {lost}: {'held' if lost <= 1 else '**missed**'}")
    print(f"- a real thing named in {s_had} of {len(SMALL)}, and thrown away in {s_lost}: {'held' if s_lost <= 1 else '**missed**'}")
    print(f"- an invented name, nothing left in {away} of {came}: {'held' if away >= 9 else '**missed**'}" + (f" · **{named} named by a page after all**" if named else ""))


if __name__ == "__main__":
    main()
