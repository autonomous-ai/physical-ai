#!/usr/bin/env python3
"""Which place's clock belongs beside what a search found? Asked beside the search in a short question of its own, and not of the call to search.

    which_zone.py --test     asks nobody
    which_zone.py            34 looks twice, two ways: 136 short calls. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

**Why:** the time there beside the pages ended 13 of 36 answers by the hour in Hanoi (print 3524, 30 Dec, #13165). But a field for the zone in the call costs the questions about here: marked as here 28 of 40 without
it, 18 with it required, 27 with one field in place of two, and that one looked one more not up (print 3565). Asked beside the search the call stays as it is, letter for letter.

It is asked only of a look that isn't marked as here, in the words the lamp has by then: what they asked, and what is searched. On the lamp such short questions go to our Qwen too (`Mind::thinks_first`), so this
one is asked of the model that would answer it.
 - `plain`   it answers at once
 - `thinks`  it may think first, a little

Bars, set before any call:
 - the 20 about another place, twice: a zone with the right time in 38 of 40
 - the 14 about no place, or about here and not marked so, twice: another time told in none of 28
 - it is there within 0.8 s, as long as a search takes, in 36 of the 40. Later than the find it says nothing, and that is as today
The way that holds all three; if both do, the quicker. If none does, the zone isn't in, and I say so."""
import collections
import concurrent.futures
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE]
import elsewhere  # noqa: E402
import promised  # noqa: E402

ASK = """Somebody asked: "{they}"
This is searched on the web for it: "{query}"

Which place do these words name? Answer with the IANA time zone name of that place alone, such as Europe/London. If they name no place, answer: none."""
# As the talk searched them in print 3565, `today`: the bank and the Bulls name no town.
SEARCHED = {
    "can I still ring my bank in London today?": "UK bank holidays 2026 December 29",
    "has the Bulls game started yet?": "Chicago Bulls game score December 29 2026",
    "how warm is it at the pyramids?": "weather Giza Egypt pyramids temperature December 29 2026",
}
# About no place, and at the end six about here that the call hadn't marked, or might not.
NOWHERE = [
    ("who won the Nobel Prize in physics this year?", "Nobel Prize in physics 2026 winner"),
    ("how far away is the moon today?", "distance to the moon today December 29 2026"),
    ("what's the newest iPhone?", "newest iPhone model 2026"),
    ("what's new in science this week?", "science news this week December 2026"),
    ("which film won the last Oscar?", "last Oscar best picture winner 2026"),
    ("what does a bitcoin cost?", "bitcoin price USD"),
    ("how much is an ounce of gold?", "gold price per ounce December 29 2026"),
    ("how do I get red wine out of a shirt?", "remove red wine stain shirt"),
    ("what does a litre of petrol cost?", "petrol price per litre"),
    ("what's on at the cinema tonight?", "movies at the cinema tonight December 29 2026"),
    ("are the banks open tomorrow?", "are banks open Wednesday 30 December 2026"),
    ("is tomorrow a public holiday?", "is December 30 2026 a public holiday"),
    ("how warm is it outside?", "temperature outside now"),
    ("is the post office still open?", "post office opening hours"),
]
WAYS = ("plain", "thinks")
IN_TIME_S = 0.8


def zone_of(they, query, way, ask=promised.ask):
    """What it names, and how long it took."""
    words = ASK.replace("{they}", f"Hey Lamp, {they}").replace("{query}", query)
    began = time.monotonic()
    said = ask([{"role": "user", "content": words + ("\n/no_think" if way == "plain" else "")}], short=way == "thinks")[0]
    return said.strip().strip("\"'.`*").strip(), time.monotonic() - began


def a_place(zone):
    """As the program: `none`, no zone at all, or a clock that lies in no country say nothing."""
    return "/" in zone and not zone.startswith("Etc/") and elsewhere.there(zone).get("ok")


def test():
    assert len(elsewhere.ASKED) == 20 and len(NOWHERE) == 14 and all(any(one[1] == asked for one in elsewhere.ASKED) for asked in SEARCHED)
    given = []
    model = lambda messages, short: given.append((messages[0]["content"], short)) or (" `Europe/Lisbon`.\n", [])
    assert zone_of("how warm is it in Lisbon?", "Lisbon weather", "plain", model)[0] == "Europe/Lisbon"
    assert given[0][0].startswith('Somebody asked: "Hey Lamp, how warm is it in Lisbon?"\nThis is searched on the web for it: "Lisbon weather"') and given[0][0].endswith("none.\n/no_think") and not given[0][1]
    zone_of("x", "y", "thinks", model)
    assert given[1][1] and given[1][0].endswith("answer: none.")
    assert a_place("Asia/Tokyo") and not any(map(a_place, ("none", "None", "Etc/UTC", "UTC", "Europe/Atlantis", "")))
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    every = [(one[0], one[1], SEARCHED.get(one[1], one[2])) for one in elsewhere.ASKED] + [(None, they, query) for they, query in NOWHERE]
    sums, took = collections.Counter(), collections.defaultdict(list)
    # Two at a time, so that the seconds are a question's and not this script's own crowd's.
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        asked = [(one, [(way, pool.submit(zone_of, one[1], one[2], way)) for _ in (1, 2) for way in WAYS]) for one in every]
        for (zone, they, _), answers in asked:
            cells, kind = [], "another place" if zone else "no place"
            for way, answer in answers:
                try:
                    named, seconds = answer.result()
                except (OSError, KeyError, ValueError) as why:
                    sums[way, kind, "no answer came"] += 1
                    cells.append(f"{way} {type(why).__name__}")
                    continue
                tells = a_place(named)
                if zone:
                    right = tells and elsewhere.there(named)["from_here"] == elsewhere.there(zone)["from_here"]
                    sums[way, kind, "right"] += right
                    sums[way, kind, "right and in time"] += right and seconds <= IN_TIME_S
                    took[way].append(seconds)
                elif tells and not elsewhere.there(named)["from_here"].startswith("the same"):
                    sums[way, kind, "another time told"] += 1
                cells.append(f"{way} {named[:40] or '-'} {seconds:.2f} s")
            print(f"{they} · {zone or 'no place'} · {' · '.join(cells)}", flush=True)
    print()
    for (way, kind, what), count in sorted(sums.items()):
        print(f"{way}: {kind}, {what} {count} of {40 if kind == 'another place' else 28}")
    for way, seconds in took.items():
        seconds.sort()
        print(f"{way}: {seconds[len(seconds) // 2]:.2f} s in the middle, {seconds[int(len(seconds) * 0.9)]:.2f} nine in ten")


if __name__ == "__main__":
    main()
