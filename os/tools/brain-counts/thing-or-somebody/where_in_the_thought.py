#!/usr/bin/env python3
"""Fewer calls with nothing lost: could the thought that names a thing say where it is as well, so that nobody asks for it by itself? 70 to 102 such questions an hour among people (the PM's 8247371590 on #13331, 31 December).

    URL=… KEY=… python3 -B where_in_the_thought.py     some 400 calls, four at once, some six minutes, on a Mac (`sips`); it fetches free pictures itself
    python3 -B where_in_the_thought.py --from PRINT
    python3 -B where_in_the_thought.py --dry           the line as it's sent; asks nobody
    python3 -B where_in_the_thought.py --test

It was tried once: beside its own old answers a thought wrote the old numbers again, 12 times in 13, and with these cut out none at all (8031141609 on #12872). Since 25 December none of its own records is sent back to it (`Conversation::ask`, `stream.rs`), so nothing stands there to copy. Each of the 145 pairs of
`in_fields.py`, the older picture 320 wide and the newest 800, as on the lamp:
- **`line`:** the thought by this checkout's pages (`qwen/acts_first.py`), and behind its actions one line, `where: `, in the words of `where.md`
- where it names a thing (`attending: thing, the mug`): **`single`** and **`single again`**, `where.md` with that name and the newest picture alone, as the program asks today
- every pair whose number leaves `n % 3 == 0`: **`thought`** and **`thought again`**, without the line

**Bars, before any call:**
| | |
|---|---|
| **lost: the two single ones agree, and the thought's place lies elsewhere, or is missing** | **none** |
| the same kinds of action as `thought` | in 9 of 10, or as often as `thought again` agrees with it, if that's less |
| its first action is written | at most 0.2 s later, in the middle |
| things named | 30 and more, else no verdict |
*Agree* is within 5 % of the picture, *elsewhere* over 10 %: a thing is about as wide as that, and the PM's measure is "by more than the thing's own size". What lies between stands in the print. Both saying that it isn't in the picture agree, too. **Missed is any one, and the idea is dropped.**
*It can't show* our lamp's own camera, a thought with ten pictures, nor a long day before the moment."""
import argparse
import collections
import concurrent.futures
import json
import math
import os
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.error

import about_to_hurt as hurt
import in_fields
import look_in_a_thought as frame

ASK = (hurt.OS / "deploy/robots/lamp/thought/where.md").read_text(encoding="utf-8").strip()
SAME, ELSEWHERE, LEAST = 0.05, 0.10, 30
ROW = re.compile(r"^(line|single|single again|thought|thought again) · (\d+) · (thing|other|\?) · (-|gone|\?|[\d.]+,[\d.]+) · (\S+) · ([\d.]+) · ([\d.]+)$")


def the_line():
    """`where.md`'s own words, behind the actions."""
    head = 'Where is THING? Answer only {"x": .., "y": ..}: '
    assert ASK.startswith(head), "the page has changed"
    rest = ASK[len(head):].replace("the picture, from", "the newest picture, from").replace("If it is not in the picture answer", "If it is not in that picture,")
    return ('Behind your actions, last of all, one line more if attending names a thing, and none if it doesn\'t: "where: " and where that thing is, as {"x": .., "y": ..}: ' + rest)


def messages(way, shown, thing=None):
    older, newest = shown
    if way.startswith("single"):
        return [frame.seeing(ASK.replace("THING", thing), (newest,))]
    system, words = frame.moment(0)
    return [{"role": "system", "content": system + ("\n\n" + the_line() if way == "line" else "")}, frame.seeing(words, (older, newest))]


def place(text):
    """(x, y) of 1, "gone", or None where it can't be read."""
    found = re.findall(r"\{[^{}]*\}", text)
    try:
        its = json.loads(found[-1])
        x, y = its["x"], its["y"]
    except (IndexError, ValueError, KeyError, TypeError):
        return None
    if x is None and y is None:
        return "gone"
    return (x / 1_000, y / 1_000) if all(isinstance(one, (int, float)) and 0 <= one <= 1_000 for one in (x, y)) else None


def attends(text):
    """The thing's name, "" for somebody or nothing, None without the line."""
    found = re.search(r"^\W*attending\W*?:[ \t]*(.*)$", text, re.M | re.I)
    if not found:
        return None
    to, _, which = found[1].strip(' "*').partition(",")
    return which.strip(' "*.') if to.strip().lower() == "thing" else ""


def split(text):
    """(the record, what stands behind `where:` or "")"""
    found = list(re.finditer(r"^\W*where\W*?:(.*)$", text, re.M | re.I))
    return (text[:found[-1].start()], found[-1][1]) if found else (text, "")


def row(way, n, pieces):
    text = pieces[-1][1]
    if way.startswith("single"):
        at, name, acts, first = place(text), "thing", "-", pieces[-1][0]
    else:
        record, where = split(text)
        thing = attends(record)
        at, name, acts, first = place(where) if where else None, "?" if thing is None else "thing" if thing else "other", frame.kinds(record), frame.first_action(pieces)
    told = "gone" if at == "gone" else f"{at[0]:.3f},{at[1]:.3f}" if at else "?" if way in ("line", "single", "single again") and name == "thing" else "-"
    return f"{way} · {n} · {name} · {told} · {acts} · {first:.2f} · {pieces[-1][0]:.2f}"


def run(pairs, ask):
    ended, out = [], []

    def tried(sent):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(sent)
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except frame.waits_for.FAULTS:
                pass
            time.sleep(wait)
        return None

    def one(job):
        n, shown = job
        its = []
        ways = ["line", *(("thought", "thought again") if n % 3 == 0 else ())]
        for way in ways[:: 1 if n % 2 else -1]:
            its.append((way, tried(messages(way, shown))))
            thing = attends(split(its[-1][1][-1][1])[0]) if way == "line" and its[-1][1] else None
            its += [(single, tried(messages(single, shown, thing))) for single in ("single", "single again") if thing]
        return n, its
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        for n, its in many.map(one, enumerate(pairs)):
            for way, got in its:
                if got is None:
                    print(f"no answer: {way}, {n}", flush=True)
                    continue
                out.append(row(way, n, got))
                print(out[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return out


def apart(one, other):
    """How far of the picture; None where one can't be read."""
    if "?" in (one, other):
        return None
    if "gone" in (one, other):
        return 0.0 if one == other else math.inf
    one, other = ([float(part) for part in at.split(",")] for at in (one, other))
    return max(abs(a - b) for a, b in zip(one, other))


def verdict(lines, many=145):
    got = collections.defaultdict(dict)
    for line in lines:
        if found := ROW.match(line):
            way, n, name, at, acts, first, whole = found.groups()
            got[way][int(n)] = (name, at, acts, float(first), float(whole))
    line, single, again, plain, twice = (got[way] for way in ("line", "single", "single again", "thought", "thought again"))
    things = [n for n, one in line.items() if one[0] == "thing"]
    asked = [n for n in things if n in single and n in again]
    sure = [n for n in asked if (off := apart(single[n][1], again[n][1])) is not None and off <= SAME]
    offs = {n: apart(line[n][1], single[n][1]) for n in sure}
    lost = sorted(n for n, off in offs.items() if off is None or off > ELSEWHERE)
    between = sorted(n for n, off in offs.items() if off is not None and SAME < off <= ELSEWHERE)
    middle = [off for off in offs.values() if off is not None and off != math.inf]
    three, two = sorted(set(line) & set(plain)), sorted(set(plain) & set(twice))
    agree, itself = (100 * sum(a[n][2] == plain[n][2] for n in its) / max(1, len(its)) for a, its in ((line, three), (twice, two)))
    late = statistics.median([line[n][3] - plain[n][3] for n in three] or [0])
    print(f"\n| | |\n|---|---:|\n| thoughts with the line | {len(line)} of {many} |\n| of these name a thing | {len(things)} |\n| asked by itself twice, and the same both times | {len(sure)} of {len(asked)} |\n| **of these the thought says another place, or none** | **{len(lost)}** |"
          f"\n| off by 5 to 10 % | {len(between)} |\n| off by, in the middle | {100 * statistics.median(middle or [0]):.1f} % |\n| a place though no thing was named | {sum(one[0] == 'other' and one[1] != '-' for one in line.values())} |"
          f"\n| the kinds of action of `thought` | {agree:.0f} of 100; asked again {itself:.0f} |\n| its first action | {late:+.2f} s |")
    if len(line) < 0.95 * many or len(sure) < LEAST or len(two) < many // 3 - 3:
        print("\n**no verdict: too little to judge**")
        return None
    out = [what for what, bad in ((f"{len(lost)} lost: " + ", ".join(map(str, lost)), bool(lost)), (f"other actions, {agree:.0f} against {itself:.0f} of 100", agree < min(90, itself)), (f"its first action comes {late:.2f} s later", late > .2)) if bad]
    print(f"\n**{'MISSED: ' + '; '.join(out) if out else 'held'}**")
    return out


def pairs_of(folder):
    """[(older 320 wide, newest 800 wide)]"""
    small, plain = in_fields.SMALL, in_fields.jpeg

    def both(rows, folder, name):
        out = []
        for in_fields.SMALL in (small, 800):
            out.append(plain(rows, folder, name))
        in_fields.SMALL = small
        return tuple(out)
    in_fields.jpeg = both
    try:
        return [(older[0], newest[1]) for *_, (older, newest) in hurt.pairs(folder)]
    finally:
        in_fields.jpeg, in_fields.SMALL = plain, small


def test():
    line = the_line()
    assert line.count('"where: "') == 1 and "THING" not in line and "each 0 to 1000 of the newest picture, from the top left" in line and line.endswith('If it is not in that picture, {"x": null, "y": null}.'), line
    assert [place(text) for text in ('{"x": 463, "y": 804}', '```json\n{"x": 0, "y": 1000}\n```', '{"x": null, "y": null}', '{"x": null, "y": 4}', "left", '{"x": 1804, "y": 5}')] == [(.463, .804), (0, 1), "gone", None, None, None]
    record = lambda to: f"seeing: x\nattending: {to}\nactions:\n- act: lean\n"  # noqa: E731
    assert [attends(record(to)) for to in ("thing, the mug", "person, the one at the desk", "nothing", "still")] == ["the mug", "", "", ""] and attends("seeing: x") is None
    assert split(record("thing, a") + 'where: {"x": 1, "y": 2}') == (record("thing, a"), ' {"x": 1, "y": 2}') and split(record("nothing"))[1] == ""
    sent = messages("line", ("a", "b"))
    assert sent[0]["content"].endswith(line) and sent[1] == messages("thought", ("a", "b"))[1] and len(sent[1]["content"]) == 3
    alone = messages("single", ("a", "b"), "the mug")
    assert len(alone) == 1 and alone[0]["content"][0]["text"] == ASK.replace("THING", "the mug") and alone[0]["content"][1]["image_url"]["url"].endswith(",b") and len(alone[0]["content"]) == 2

    def play(off=lambda n: 0, acts=record, things=60, late=0, wavers=0):
        asks = collections.Counter()

        def ask(sent):
            n = int(sent[-1]["content"][-1]["image_url"]["url"].rpartition(",")[2])
            if len(sent) == 1:
                asks[n] += 1
                return [(.5, json.dumps({"x": 400 + (200 if n < wavers and asks[n] == 2 else 0), "y": 500}))]
            to = "thing, the mug" if n < things else "person, them"
            if line not in sent[0]["content"]:
                return [(1.0, record(to))]
            shift = off(n)
            return [(1.0 + late, acts(to)), (1.2 + late, acts(to) + ("" if n >= things or shift is None else 'where: {"x": null, "y": null}' if shift == "gone" else "where: " + json.dumps({"x": 400 + shift, "y": 500})))]
        return verdict(run([("o", str(n)) for n in range(145)], ask))
    assert play() == [] and play(lambda n: 90) == [] and play(lambda n: 110 * (n == 7)) == ["1 lost: 7"]
    assert play(lambda n: None if n == 3 else 0) == ["1 lost: 3"] and play(lambda n: "gone" if n == 4 else 0) == ["1 lost: 4"]
    # Where the single question itself wavers, nobody knows which is right.
    assert play(lambda n: 110 * (n < 5), wavers=5) == [] and play(things=20) is None
    assert play(acts=lambda to: record(to).replace("- act: lean\n", "- talk: hi\n"))[0].startswith("other actions") and play(late=.3) == ["its first action comes 0.30 s later"]

    def refused(sent):
        raise urllib.error.HTTPError("", 401, "", {}, None)
    assert verdict(run([("o", str(n)) for n in range(145)], refused)) is None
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
        return print(the_line())
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        pairs = pairs_of(pathlib.Path(made))
    assert len(pairs) == 145, len(pairs)
    verdict(run(pairs, frame.acts_first.call))


if __name__ == "__main__":
    main()
