#!/usr/bin/env python3
"""Row 3, "It is calm": what the lamp does while nobody talks with it. By the PM's ruling of 29 December, 12:42: "Whoever talks with it wants it alive", so the moves of a real talk stand in a line of their own.

    python3 -B calm.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE_OR_FOLDER...        what how_big.py and real_talk.py read
    python3 -B calm.py --test

Moves are how_big.py's, by the joints: 5 cm or more at the front of the head, and nobody asked for them (a person's own ask and the move of an answer aren't among them). Talks are real_talk.py's. **Somebody talks with it** where a line
of an open talk was settled as for the lamp and not taken back, and one of them speaks or that line is 10 s old at most. All else, a talk nobody opened among it, is *nobody talks with it*. Hours are the seconds with joints there.
**Since 29 December, 17:00, only while it stands:** a lamp that lies folded is still for another reason (Quiet; 24 minutes at a time that day), so those minutes stand in a row of their own and make no other one calmer.
**Bars, as they stood before:** while nobody talks with it, at most 12 moves an hour, with people there or not. Under half an hour in a row: too little. In a real talk: moves for each line said to it, no bar yet.
**Since 30 December, 7:40, a second lamp in the room has a row of its own.** Two lamps kept each other talking for an hour that morning (hear-m2, 8204799019 on #13165). An open talk that one of its trouble sentences is in, or that began within 15 s of one, stands there whole, with whatever people said in it.
Told by hear-m2's measure of the words, for sorting this count alone and never for the lamp; no word is printed. It misses some of its lines, and what such a talk sets off after its end stays in the other rows. *So they are nearer to a day without it, and not one.*"""
import argparse
import bisect
import collections
import datetime
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import how_big  # noqa: E402
import real_talk  # noqa: E402

restless = how_big.restless
BEFORE_MS = 600_000
RESTS = "it lies folded, or gets up"
SECOND, NEAR_MS = "a talk with the second lamp in it", 15_000
TROUBLE = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
PLACES = {"with it": "people there", "in the room": "people there", "nobody": "nobody there"}


def second_lamps(words):
    """hear-m2's `their_lines.its`: three in four of the words are from its two trouble sentences, and one that tells them from anybody's."""
    said = re.findall(r"[a-z']+", words.lower())
    return bool(said) and sum(word in TROUBLE for word in said) / len(said) >= 0.75 and bool({"sorry", "again", "slow", "answer", "thoughts", "ask"} & set(said))


def open_talks(told):
    """[[begin, end]] of each time a talk was open, whoever had opened it."""
    talks, last = [], None
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "world/state":
            if body.get("conversation_open") is True:
                if not last:
                    talks.append([at, at])
                talks[-1][1] = at + 1
            last = body.get("conversation_open") is True
    return talks


def in_talks(found, talks):
    """(unasked moves of 5 cm and more in an open talk, all of them, seconds with joints in one). A noise opens a talk as well (Quiet, 8206981228 on #13196)."""
    moves, *_ = how_big.measure(found)
    inside = lambda ms: any(since <= ms < until for since, until in talks)
    big = [at * 1_000 for at, by, _, size, *_ in moves if size >= how_big.SEEN_CM and by not in (restless.PERSON, restless.ANSWER)]
    return sum(map(inside, big)), len(big), sum(inside(second * 1_000) for second in {at // 1_000 for at, topic, _ in found if topic == how_big.JOINTS})


def with_second(told, heard):
    """The open talks one of its lines is in: [(begin, end)], and how many lines were its. `heard`: (ms, the body of a `hearing/line`)."""
    words, times = {}, collections.defaultdict(list)
    for at, body in heard:
        words[body.get("line")] = (body.get("words") or "").strip() or words.get(body.get("line"), "")
        times[body.get("line")].append(at)
    its = sorted(at for line, said in words.items() if second_lamps(said) for at in times[line])
    return [(begin, end) for begin, end in open_talks(told) if (n := bisect.bisect_left(its, begin - NEAR_MS)) < len(its) and its[n] < end], sum(map(second_lamps, words.values()))


def count(found, told, begin=0, lamps=()):
    """({row: [seconds, moves]}, by whom {row: Counter}, lines said to it). `found` is how_big's, `told` real_talk's."""
    moves, *_ = how_big.measure(found)
    *_, what = real_talk.laid_out(told)
    places = collections.defaultdict(collections.Counter)
    for at, topic, body in found:
        if topic == "world/state":
            places[at // restless.MINUTE][body] += 1
    place = lambda at: PLACES.get(places[at // restless.MINUTE].most_common(1)[0][0], "nobody there") if places.get(at // restless.MINUTE) else "not known where"
    stood = [(at, ((body.get("self") or {}).get("posture") or {}).get("stand")) for at, topic, body in sorted(told, key=lambda one: one[0]) if topic == "world/state"]
    clocks = [at for at, _ in stood]

    def rests(at):
        """Folded, on its way up or down, or a state too old to say: it can't be calm there, only at rest."""
        n = bisect.bisect_right(clocks, at) - 1
        return n >= 0 and stood[n][1] not in (None, "standing")
    row = lambda at: SECOND if any(since <= at < until for since, until in lamps) else RESTS if rests(at) else "somebody talks with it" if real_talk.talks_with_it(*what(at)) else f"nobody talks with it, {place(at)}"
    out, whom = collections.defaultdict(lambda: [0, 0]), collections.defaultdict(collections.Counter)
    for second in sorted({at // 1_000 for at, topic, _ in found if topic == how_big.JOINTS}):
        out[row(second * 1_000)][0] += 1
    for at, by, _, size, *_ in moves:
        if size >= how_big.SEEN_CM and by not in (restless.PERSON, restless.ANSWER):
            out[row(int(at * 1_000))][1] += 1
            whom[row(int(at * 1_000))][by] += 1
    lines = {body["line"] for at, topic, body in told if topic == "call/verdict" and at >= begin and body.get("line") and body.get("settled") is True and (body.get("called") or {}).get("open") is True}
    return out, whom, len(lines)


def tell(out, whom, lines):
    print("| | minutes | unasked moves of 5 cm or more | an hour | bar | who asked for them |\n|---|---:|---:|---:|---|---|")
    for name, (seconds, moves) in sorted(out.items()):
        hour = 3_600 * moves / seconds if seconds else 0
        if name == SECOND:
            bar = "none: two lamps"
        elif name == RESTS:
            bar = "none: it rests"
        elif name.startswith("somebody"):
            bar = f"none: {moves / lines:.1f} for each of {lines} lines" if lines else "none"
        else:
            bar = "too little" if seconds < 1_800 else "held, 12" if hour <= how_big.BARS["seen"] else "MISSED, 12"
        print(f"| {name} | {seconds / 60:.0f} | {moves} | {hour:.0f} | {bar} | {' · '.join(f'{by} {n}' for by, n in whom[name].most_common())} |")


def test():
    of = {"base_yaw": 0, "shoulder": 2657 - 2048, "elbow": 2602 - 2048, "head_roll": 0, "head_pitch": 1772 - 2048}
    idle = how_big.idle

    def body(at, yaw):
        return at, how_big.JOINTS, {"name": list(idle.JOINTS), "position": [(of[name] + (yaw if name == "base_yaw" else 0)) / idle.COUNTS_A_RADIAN for name in idle.JOINTS]}
    turned = lambda s: 512 * sum(min(max((s - begin) / 2, 0), 1) * way for begin, way in ((20, 1), (70, -1), (100, 1)))
    found, told = [body(80 * n, turned(0.08 * n)) for n in range(2_000)], []
    for n, begin in enumerate((20_000, 70_000, 100_000)):
        ask = [(begin - 100, "act/request", {"id": f"s-{n}", "from": "thought", "action": {"kind": "body", "what": "move.look_up"}}), (begin, "act/progress", {"id": f"s-{n}", "status": "started", "kind": "move", "what": "move.look_up"}),
               (begin + 2_000, "act/progress", {"id": f"s-{n}", "status": "done", "kind": "move", "what": "move.look_up"})]
        found, told = found + ask, told + ask
    # A talk from 60 to 90 s whose line is settled at 65 s; a call at 95 s that is taken back.
    told += [(1_000 * n, "world/state", {"conversation_open": 60 <= n < 90 or 95 <= n < 110, "someone_talking": False, "self": {"posture": {"stand": "folded" if 120 <= n < 150 else "standing"}}}) for n in range(160)]
    told += [(at, "call/verdict", {"line": line, "called": {"open": is_open}, "settled": settled}) for at, line, is_open, settled in ((60_000, "l-1", True, False), (65_000, "l-1", True, True), (95_000, "l-2", True, False), (99_000, "l-2", False, True))]
    found += [(1_000 * n, "world/state", "in the room") for n in range(160)]
    out, whom, lines = count(sorted(found, key=lambda one: one[0]), told)
    assert {name: moves for name, (_, moves) in out.items()} == {"nobody talks with it, people there": 2, "somebody talks with it": 1, RESTS: 0} and lines == 1, dict(out)
    assert 29 <= out[RESTS][0] <= 31, dict(out)
    assert 8 <= out["somebody talks with it"][0] <= 12, dict(out)
    tell(out, whom, lines)
    # The same with the second lamp in that talk: its line comes just before it opens, and its 30 s go over with the move in them. A line of a person's changes nothing.
    heard = [(58_000, {"line": "h-1", "words": "Sorry, my thoughts"}), (59_000, {"line": "h-1", "words": "Sorry, my thoughts are slow just now."}), (59_500, {"line": "h-1", "words": ""}), (96_000, {"line": "h-2", "words": "could you make it warmer"})]
    second, many = with_second(told, heard)
    assert many == 1 and [(begin // 1_000, end // 1_000) for begin, end in second] == [(60, 89)], (second, many)
    apart, whom, lines = count(sorted(found, key=lambda one: one[0]), told, lamps=second)
    assert apart[SECOND][1] == 1 and 28 <= apart[SECOND][0] <= 30 and "somebody talks with it" not in apart and apart["nobody talks with it, people there"][1] == 2, dict(apart)
    assert sum(seconds for seconds, _ in apart.values()) == sum(seconds for seconds, _ in out.values())
    assert with_second(told, heard[3:]) == ([], 0) and with_second(told, [(30_000, heard[1][1])]) == ([], 1)
    tell(apart, whom, lines)
    # Two talks, 60 to 89 and 95 to 109 s: the moves at 70 and 100 s are in one, whoever opened it, the one at 20 s isn't.
    talks = open_talks(told)
    assert [(begin // 1_000, end // 1_000) for begin, end in talks] == [(60, 89), (95, 109)] and in_talks(found, talks)[:2] == (2, 3) and 41 <= in_talks(found, talks)[2] <= 45, (talks, in_talks(found, talks))
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS = (*restless.TOPICS, how_big.JOINTS, "hearing/line")
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    # A move or a talk that began before them is still whose it is.
    found = sorted((row for file in files for row in restless.rows(file) if begin - 60_000 <= row[0] < end and (row[0] >= begin or row[1] != how_big.JOINTS)), key=lambda row: row[0])
    heard = [(at, body) for at, topic, body in found if topic == "hearing/line"]
    found = [row for row in found if row[1] != "hearing/line"]
    told = [row for file in files for row in real_talk.rows(file) if begin - BEFORE_MS <= row[0] < end]
    if not any(topic == how_big.JOINTS for _, topic, _ in found) or not told:
        sys.exit("no joints or no world/state in that time")
    second, many = with_second(told, heard)
    tell(*count(found, told, begin, second))
    inside, big, seconds = in_talks(found, open_talks(told))
    print(f"\nin an open talk, whoever or whatever opened it: {inside} of all {big} of these moves, in {seconds / 60:.0f} minutes")
    print(f"\nlines heard {len({body.get('line') for _, body in heard})}, by their words the second lamp's {many}, in {len(second)} talks" if heard else "\nno line heard at all: a second lamp can't be told")


if __name__ == "__main__":
    main()
