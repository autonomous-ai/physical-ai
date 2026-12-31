#!/usr/bin/env python3
"""Two questions made one: does a thought that is shown the room anyway write the look's lines as rightly as the look, and does it think as before? Of 204 looks in an hour among people 59 at the most saw what a thought had been shown
less than ten seconds before (print 4672; the PM, 8246929503 on #13331, 31 December). A thought gets the same two pictures of a place as the look, the one last written down and the newest.

    URL=… KEY=… python3 -B look_in_a_thought.py     475 calls, four at once, some six minutes; needs ffmpeg as `about_to_hurt.py` does
    python3 -B look_in_a_thought.py --from PRINT
    python3 -B look_in_a_thought.py --dry           the thought with the lines in it, as it's sent, without the pictures; asks nobody
    python3 -B look_in_a_thought.py --test

The 145 pairs of `in_fields.py`, each asked
- **`look`:** by `describe-again.md` without its lines on danger, as the lamp asks from tonight on
- **`both`:** as a thought by this checkout's own pages (`qwen/acts_first.py`), and behind its actions the look's five lines, word for word from that page
- **`look again`:** the 87 in which something is different once more as the look asks, so that what it finds only now and then is told from what it knows
and every pair whose number leaves `n % 3 == 0` twice more, **`thought`** and **`thought again`**: the same thought without the lines.

**Bars, set on 31 December, 13:59, before any call (8246975774; the counts beside them at 14:05):**
| `both` against `look`, on the same pairs | |
|---|---|
| **lost: named by `look` and by `look again`, and not by `both`** | **none** *(the product owner, 14:01: "fewer calls with zero loss"; set at 14:05, before any call, for "at most 2 fewer")* |
| what is new, gone, moved, lit, or who came or left: named, of 87 | no fewer than the worse of the two looks |
| a find where nothing did or only somebody moved, of 58 | at most 1 more |
| pairs that can't be read, of 145 | at most 2 more |
| **`both` against `thought`** | |
| the same kinds of action | in 9 of 10, or as often as `thought again` agrees with `thought`, if that's less |
| its first action is written | at most 0.2 s later, in the middle |
Missed is any one of them, and the idea is dropped. *It can't show* how our Qwen does with a long history before the moment, nor what the lines cost whoever waits behind a thought: that stands in the print as seconds more to the end, without a bar."""
import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.error
import urllib.request

import about_to_hurt as hurt

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "qwen"))
import acts_first  # noqa: E402
import waits_for  # noqa: E402

WAYS, AT_ONCE = ("look", "both", "thought", "thought again", "look again"), 4
ROOM = ("14:20 on Thursday 7 January 2026", "The morning was quiet.", "Whether anybody is here your senses can't tell just now.", "a new picture", "a room")
PICTURES = "Two pictures from your camera are attached: the one of 12 s ago that you last wrote down, then the newest (now).\n"
LINE = re.compile(r"^(look|look again|both|thought|thought again) · (\d+) · ([a-z ]+) · (YES|no|\?|-) · (\S+) · ([\d.]+) · ([\d.]+) · ")


def page_of_the_look():
    """The page as Tuesday's version has it: without `next` and `hurt`, which are taken back (the PM, 8247035817)."""
    page = hurt.AGAIN
    if "\nnext: " in page:
        assert page.count(hurt.STILL) == 1 and page.count("Answer in seven lines") == 1, "the page has changed"
        page = re.sub(r"\n(?:next|hurt): .*", "", page).replace("Answer in seven lines", "Answer in five lines").replace(hurt.STILL, "leave the other four lines empty")
    return page


def lines_of_the_look():
    """The page's own lines, from `changed: ` to its end."""
    page = page_of_the_look()
    at = page.index("\nchanged: ") + 1
    assert "Answer in five lines" in page[:at] and re.findall(r"^(\w+): ", page[at:], re.M) == ["changed", "thing", "who", "doing", "seen"], "the page has changed"
    return ("Behind your actions write down as well, for your memory of today, what the newest picture shows beside the one you last wrote down. Whether somebody is a he or a she can't be seen: each is \"somebody\" and \"they\". "
            "Five lines more, each with its label:\n" + page[at:] + "\n")


def messages(way, shown):
    system, user = acts_first.asked("last", ROOM)
    none = "No picture from your camera comes with this moment.\n"
    assert user["content"].count(none) == 1, "the moment has changed"
    said = user["content"].replace(none, PICTURES) + (lines_of_the_look() if way == "both" else "")
    if way.startswith("look"):
        system, said = {"role": "system", "content": page_of_the_look()}, hurt.WORDS + "\n/no_think"
    return [system, {"role": "user", "content": [{"type": "text", "text": said}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in shown)]}]


def first_action(pieces):
    """When its first action was whole, or `none` was there."""
    done = re.compile(r"^[\W_]*actions[*_ ]*:[*_ ]*(?:none\b|\s*-[^\n]+\n)", re.M | re.I)
    return next((at for at, text in pieces if done.search(text)), pieces[-1][0])


def parts(text):
    """(the record, the look's lines behind it or "")"""
    found = list(re.finditer(r"^\W*changed\W*?:", text, re.M | re.I))
    return (text[:found[-1].start()], text[found[-1].start():]) if found else (text, "")


def kinds(text):
    """The kinds of its actions, "act+talk" or "none"."""
    its = {one.split(":")[0].strip(" *_").lower() for one in acts_first.acts(text)}
    return "+".join(sorted(one.replace(" ", "_") for one in its if one in waits_for.WISHES or one in ("none", "note"))) or "?"


def row(way, n, case, pieces):
    text = pieces[-1][1]
    record, look = ("", text) if way.startswith("look") else parts(text)
    mark = {True: "YES", False: "no", None: "?"}[hurt.found(case, look)] if way in ("look", "look again", "both") else "-"
    brief = " / ".join(line.strip() for line in look.splitlines() if re.match(r"\W*(changed|thing|who)\b", line, re.I))
    return f"{way} · {n} · {case} · {mark} · {'-' if way.startswith('look') else kinds(record)} · {first_action(pieces):.2f} · {pieces[-1][0]:.2f} · {brief[:300]}"


def run(pairs, ask):
    jobs = [(way, n, case, shown) for n, (_, case, _, shown) in enumerate(pairs) for way in ((WAYS[:4] if n % 3 == 0 else WAYS[:2]) + WAYS[4:] * (case not in hurt.CALM))[:: 1 if n % 2 else -1]]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)
    ended, out = [], []

    def one(job):
        way, _, _, shown = job
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(messages(way, shown))
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except waits_for.FAULTS:
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (way, n, case, _), got in zip(jobs, many.map(one, jobs)):
            if got is None:
                print(f"no answer: {way}, {n}", flush=True)
                continue
            out.append(row(way, n, case, got))
            print(out[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return out


def verdict(lines):
    got = {way: {} for way in WAYS}
    for line in lines:
        if found := LINE.match(line):
            way, n, case, mark, acts, first, whole = found.groups()
            got[way][int(n)] = (case, mark, acts, float(first), float(whole))
    a, b, c, d, e = (got[way] for way in WAYS)
    twice = {n for n, one in a.items() if one[1] == "YES" and one[0] not in hurt.CALM and n in e and e[n][1] == "YES"}
    gone, again = sorted(n for n in twice if n not in b or b[n][1] != "YES"), sum(one[1] == "YES" for one in e.values())
    right, wrong = ([sum(one[1] == "YES" and (one[0] in hurt.CALM) == calm for one in its.values()) for its in (a, b)] for calm in (False, True))
    lost = [145 - sum(one[1] != "?" for one in its.values()) for its in (a, b)]
    three, two = sorted(set(b) & set(c)), sorted(set(c) & set(d))
    same = lambda x, y, its: 100 * sum(x[n][2] == y[n][2] for n in its) / max(1, len(its))  # noqa: E731
    agree, itself = same(b, c, three), same(d, c, two)
    late = statistics.median([b[n][3] - c[n][3] for n in three] or [0])
    more = statistics.median([b[n][4] - c[n][4] for n in three] or [0])
    print(f"\n| | look | both |\n|---|---:|---:|\n| named, of 87 | {right[0]} | {right[1]} |\n| a find where none was, of 58 | {wrong[0]} | {wrong[1]} |\n| missing or unread, of 145 | {lost[0]} | {lost[1]} |")
    print(f"\nnamed by `look again`: {again} · by both looks: {len(twice)} · **of these lost in `both`: {len(gone)}**" + "".join(f"\n- lost: {n}, {a[n][0]}" for n in gone))
    print(f"\n`both` has the kinds of action of `thought` in {agree:.0f} of 100, `thought again` in {itself:.0f} · its first action {late:+.2f} s, its end {more:+.2f} s · acts: " + " | ".join(f"{way}: " + ", ".join(f"{k} {n}" for k, n in collections.Counter(one[2] for one in its.values()).most_common(5)) for way, its in got.items() if not way.startswith("look")))
    if lost[0] > 7 or min(len(three), len(two)) < 45 or len(e) < 83:
        print("\n**no verdict: too much of `look` or `thought` is missing**")
        return None
    misses = [what for what, bad in ((f"{len(gone)} lost that both looks name", bool(gone)), (f"names {min(right[0], again) - right[1]} fewer", right[1] < min(right[0], again)), (f"finds {wrong[1] - wrong[0]} more that aren't there", wrong[1] > wrong[0] + 1), (f"{lost[1] - lost[0]} more unread", lost[1] > lost[0] + 2),
                                     (f"other actions, {agree:.0f} against {itself:.0f} of 100", agree < min(90, itself)), (f"its first action comes {late:.2f} s later", late > .2)) if bad]
    print(f"\n**{'MISSED: ' + '; '.join(misses) if misses else 'held'}**")
    return misses


def test():
    page = lines_of_the_look()
    assert page.count("\nchanged: ") == 1 and page.count("\nseen: ") == 1 and "leave the other four lines empty" in page and "hurt" not in page
    both, plain = messages("both", ("a", "b")), messages("thought", ("a", "b"))
    assert both[0] == plain[0] and both[1]["content"][0]["text"] == plain[1]["content"][0]["text"] + page and both[1]["content"][1:] == plain[1]["content"][1:] and len(both[1]["content"]) == 3
    assert messages("look", ("a", "b"))[0]["content"] == page_of_the_look() and plain == messages("thought again", ("a", "b"))
    record = "\n".join(f"{label}: x" for label in waits_for.LABELS) + "\nwaits for: the air; again in 10\nactions:\n- act: lean\n- talk: ask\n"
    look = "changed: yes\nthing: gone, a red cup at the left\nwho: no\ndoing: they type\nseen: A desk."
    assert parts(record + look) == (record, look) and parts(record) == (record, "") and kinds(record) == "act+talk" and kinds("actions: none") == "none"
    steps = lambda text: [(at / 100, text[:at * 8]) for at in range(1, len(text) // 8 + 2)]  # noqa: E731
    assert first_action(steps(record + look)) == first_action(steps(record)) < steps(record + look)[-1][0]
    # Where nothing has changed the look leaves the rest empty.
    calm = "changed: no\nthing:\nwho:\ndoing:\nseen:"
    pairs = [(f"r{n}", "gone" if n < 87 else "moved", "", (str(n), "b")) for n in range(145)]
    # One at a time, so that the pair asked of is known.
    global AT_ONCE
    was, AT_ONCE = AT_ONCE, 1
    try:
        def play(names, finds, acts=record, late=0):
            def ask(sent):
                words = sent[1]["content"][0]["text"]
                way = "look" if sent[0]["content"] == page_of_the_look() else "both" if page in words else "thought"
                n = int(sent[1]["content"][1]["image_url"]["url"].rpartition(",")[2])
                if way == "thought":
                    return [(1.0, record)]
                good = n < (names if way == "both" else 80) if n < 87 else n - 87 < (finds if way == "both" else 3)
                return [(1 + late * (way == "both"), (acts if way == "both" else "") + (look if good else calm))]
            return verdict(run(pairs, ask))
        assert play(80, 4) == [] and play(79, 4) == ["1 lost that both looks name", "names 1 fewer"] and play(80, 5) == ["finds 2 more that aren't there"]
        assert play(80, 3, record.replace("- talk: ask\n", ""))[0].startswith("other actions") and play(80, 3, late=.3) == ["its first action comes 0.30 s later"]
        assert verdict([]) is None
    finally:
        AT_ONCE = was
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.dry:
        return print(messages("both", ())[1]["content"][0]["text"])
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        pairs = hurt.pairs(pathlib.Path(made))
    assert (len(pairs), sum(case not in hurt.CALM for _, case, *_ in pairs)) == (145, 87), len(pairs)
    verdict(run(pairs, acts_first.call))


if __name__ == "__main__":
    main()
