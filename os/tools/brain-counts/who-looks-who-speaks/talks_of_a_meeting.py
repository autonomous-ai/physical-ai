#!/usr/bin/env python3
"""Who talks when, for `right_face_film.py`, out of the AMI Meeting Corpus's own notes (CC BY 4.0; found by Moves, 8238036095 on #13270): each word there has its speaker and its second, so nobody has to write that sheet by hand.

    python3 -B -I talks_of_a_meeting.py --left A --right B WORDS...                          # which minutes of it are worth a film
    python3 -B -I talks_of_a_meeting.py --left A --right B --from 312 --until 432 WORDS...   # the sheet of that cut, NAME.csv
    python3 -B -I talks_of_a_meeting.py --test

WORDS are the meeting's `words/MEETING.X.words.xml`, one of each person, all of them: whoever isn't named is out of view and counts as `away`. **Who sits left and right in the picture is for somebody to look up in that very camera,** the notes don't say.
One wrong letter there and each right answer counts as a wrong one, so by two ways that know nothing of each other (Moves, 8239310793): the corpus's `meetings.xml` names each letter's own close-up camera, and a face moves with its own one's words.
A turn is one person's words with less than 0.7 s between them. Two who talk at once stay two turns over each other; `right_face_film.py` gives such a line to nobody. The sheet's seconds are of the cut, 0 is its first picture.
**Worth a film** are the stretches with the most turns that can be judged: a second and a half at least, and nobody else in more than a fifth of it. Shown are how many of them are the left one's, the right one's and somebody's out of view.
A stretch in which one of the two in view never talks is left out, and below stands what all shown come to: ten of those in view and ten out of view are the least for a word. **Look at each stretch before it's cut:** the notes don't say who has left
their chair, and the first one of a real meeting had an empty one (Learn, 8238627214).
It prints seconds and letters, never a word. **The turns are true of the sound; whether the picture is in step with it, they don't say.**"""
import argparse
import csv
import io
import os
import re
import sys
import xml.etree.ElementTree as ElementTree

GAP, LONG, SHARED, STEP = 0.7, 1.5, 0.2, 5.0
LEFT, RIGHT, AWAY = "left", "right", "away"


def words_of(text):
    """[(from, to)] of one person's words, in seconds; punctuation, coughs and laughter are none."""
    if "<!ENTITY" in text or "<!DOCTYPE" in text:
        raise SystemExit("this isn't one of the corpus's files")
    found = []
    for one in ElementTree.fromstring(text):
        if one.tag != "w" or one.get("punc") == "true" or not one.get("starttime") or not one.get("endtime"):
            continue
        since, until = float(one.get("starttime")), float(one.get("endtime"))
        if until > since:
            found.append((since, until))
    return sorted(found)


def turns_of(words):
    turns = []
    for since, until in words:
        if turns and since - turns[-1][1] < GAP:
            turns[-1][1] = max(turns[-1][1], until)
        else:
            turns.append([since, until])
    return turns


def sheet(people, side, since=0.0, until=float("inf")):
    """[(from, to, who)] within the cut, by the cut's own seconds. `people`: {letter: words}, `side`: {letter: left or right}."""
    return sorted((round(max(begin, since) - since, 2), round(min(end, until) - since, 2), side.get(who, AWAY))
                  for who, words in people.items() for begin, end in turns_of(words) if min(end, until) - max(begin, since) >= 0.05)


def clean(turns):
    """Those that can be judged: long enough, and next to nobody over them."""
    good = []
    for n, (since, until, who) in enumerate(turns):
        over = sum(max(0, min(until, end) - max(since, begin)) for m, (begin, end, _) in enumerate(turns) if m != n)
        if until - since >= LONG and over <= SHARED * (until - since):
            good.append((since, until, who))
    return good


def best(turns, long, most=10):
    """[(from, {who: how many})] of the stretches with the most turns to judge, none over another. Both in view must talk: one alone is right by guessing."""
    good, last = clean(turns), max((until for _, until, _ in turns), default=0)
    ranked = []
    for n in range(int(max(0, last - long) // STEP) + 1):
        since = n * STEP
        inside = [who for begin, end, who in good if since <= begin and end <= since + long]
        of = {who: inside.count(who) for who in (LEFT, RIGHT, AWAY)}
        if not of[LEFT] or not of[RIGHT]:
            continue
        ranked.append((2 * min(of[LEFT], of[RIGHT]) + min(of[AWAY], 5), -since, of))
    chosen = []
    for _, minus, of in sorted(ranked, key=lambda one: one[:2], reverse=True):
        if all(abs(-minus - since) >= long for since, _ in chosen) and len(chosen) < most:
            chosen.append((-minus, of))
    return chosen


def as_csv(turns):
    out = io.StringIO()
    write = csv.writer(out, lineterminator="\n")
    write.writerow(("from", "until", "kind", "words", "act", "what"))
    for since, until, who in turns:
        write.writerow((f"{since:.2f}", f"{until:.2f}", "talks", who, "no", "somebody out of view talks" if who == AWAY else f"the one on the {who} talks"))
    return out.getvalue()


def test():
    page = lambda *words: '<?xml version="1.0" encoding="ISO-8859-1"?>\n<nite:root nite:id="M.A.words" xmlns:nite="http://nite.sourceforge.net/">' + "".join(words) + "</nite:root>"
    word = lambda since, until, more="": f'<w nite:id="x" starttime="{since}" endtime="{until}"{more}>x</w>'
    text = page(word(1.0, 1.4), word(1.4, 1.4, ' punc="true"'), word(1.9, 3.0), '<vocalsound nite:id="y" starttime="3.0" endtime="9.0" type="laugh"/>', word(9.0, 9.5), '<w nite:id="z">x</w>')
    assert words_of(text) == [(1.0, 1.4), (1.9, 3.0), (9.0, 9.5)] and turns_of(words_of(text)) == [[1.0, 3.0], [9.0, 9.5]]
    try:
        words_of('<!DOCTYPE a [<!ENTITY b "c">]><a/>')
        raise AssertionError("an entity was let in")
    except SystemExit:
        pass
    people = {"A": [(0, 2), (20, 23)], "B": [(4, 6), (22, 26)], "C": [(8, 10)], "D": []}
    side = {"A": LEFT, "B": RIGHT}
    whole = sheet(people, side)
    assert whole == [(0, 2, LEFT), (4, 6, RIGHT), (8, 10, AWAY), (20, 23, LEFT), (22, 26, RIGHT)]
    assert clean(whole) == whole[:3], "two who talk over each other are nobody's turn"
    assert sheet(people, side, 5, 21) == [(0, 1, RIGHT), (3, 5, AWAY), (15, 16, LEFT)]
    assert best(whole, 12)[0] == (0.0, {LEFT: 1, RIGHT: 1, AWAY: 1})
    # A monologue is worth no film, however many turns it has.
    assert best(sheet({"A": [(n * 5, n * 5 + 3) for n in range(20)], "B": []}, side), 60) == []
    # Nor is one in which somebody in view only listens (Learn's case, and its mirror).
    assert best([(0, 2, AWAY), (3, 5, LEFT)], 120) == best([(0, 2, AWAY), (3, 5, RIGHT)], 120) == [] and len(best([(0, 2, AWAY), (3, 5, LEFT), (6, 8, RIGHT)], 120)) == 1
    many = sheet({"A": [(n * 60 + 1, n * 60 + 4) for n in range(9)], "B": [(n * 60 + 11, n * 60 + 14) for n in range(9)]}, side)
    assert len(best(many, 60, 3)) == 3 and len({since // 60 for since, _ in best(many, 60)}) == len(best(many, 60)) >= 8
    # What it writes is what `right_face_film.py` reads.
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import right_face_film
    assert right_face_film.sheet_of(as_csv(whole)) == [(round(1000 * a), round(1000 * b), who) for a, b, who in whole]
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--left", help="the letter of whoever sits left in the picture")
    ask.add_argument("--right")
    ask.add_argument("--from", dest="since", type=float)
    ask.add_argument("--until", type=float)
    ask.add_argument("--long", type=float, default=60.0, help="how long a stretch to look for, in seconds")
    ask.add_argument("--most", type=int, default=10, help="how many stretches to show")
    ask.add_argument("words", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    people, meetings = {}, set()
    for name in asked.words:
        what = re.fullmatch(r"(\w+)\.([A-Z])\.words\.xml", os.path.basename(name))
        if not what or what[2] in people:
            ask.error("MEETING.X.words.xml, one of each person")
        meetings.add(what[1])
        with open(name, encoding="iso-8859-1") as page:
            # As text it has its letters already; its first line would name them once more.
            people[what[2]] = words_of(re.sub(r"^\s*<\?xml[^>]*\?>", "", page.read()))
    if len(meetings) != 1 or asked.left == asked.right or not {asked.left, asked.right} <= set(people):
        ask.error("the files of one meeting, with --left and --right among them")
    if (asked.since is None) != (asked.until is None) or asked.since is not None and not 0 <= asked.since < asked.until:
        ask.error("--from and --until, both, and the end behind the beginning")
    side = {asked.left: LEFT, asked.right: RIGHT}
    if asked.since is not None:
        sys.stdout.write(as_csv(sheet(people, side, asked.since, asked.until)))
        return None
    print("| from | until | left | right | out of view |\n|---:|---:|---:|---:|---:|")
    chosen = best(sheet(people, side), asked.long, asked.most)
    for since, of in chosen:
        print(f"| {since:.0f} | {since + asked.long:.0f} | {of[LEFT]} | {of[RIGHT]} | {of[AWAY]} |")
    seen, away = (sum(of[who] for _, of in chosen for who in whose) for whose in ((LEFT, RIGHT), (AWAY,)))
    print(f"\nall of them together: {seen} turns of those in view, {away} of somebody out of view" + ("" if min(seen, away) >= 10 else ". **Fewer than ten of a kind: another meeting is needed as well**"))
    return None


if __name__ == "__main__":
    main()
