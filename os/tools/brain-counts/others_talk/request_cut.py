#!/usr/bin/env python3
"""Somebody calls the lamp and asks for something, and others talk on right behind them or over them. When is the caller's own line over, and what stood in the way where that was late? "55 of 84 never cut" (Builder 4 on #13392,
8260950710) went by the lines asked "whose words are these", and some of those were the next talker's (hear-m2, 8264261127). This goes the other way round: from each request in the list to the line it was said in.

    python3 -B -I request_cut.py RUN...        folders with cases.jsonl(.gz) and bus.jsonl(.gz), our own played lists
    python3 -B -I request_cut.py --test

A request: the sentence with the lamp's name and what its voice says on within 1.5 s. Counted where somebody else speaks within 3 s behind its end, or over it. Its line: of those open in that time, the one that shares the most of it.
  in time      that line was over within 1 s of the caller's last sound
  late         it was over later, and ends where the caller did: cut out of the others' talk
  never cut    it was over later, and goes on over 0.6 s into the others' talk
  not taken    the lamp took that line for nobody's call; no line: none was open. Both stand apart: no cut mends them
What stood in the way of the late and the never cut, the first that fits, by the questions about that very line (`call/pause`) whose words end from 0.7 s before to 0.4 s behind the
caller's last sound (a list's end of a sentence has the file's own silence in it, 0.2 to 0.4 s: hear-m2, 8264261127), or behind that:
  done, and dropped · "they may go on" there · only asked with others' words behind, "they may go on" · only asked so, done · asked, no answer · never asked
A list without one `call/pause` on its record can't say what was asked, and is left out whole, by name of its place among the arguments (hear-m2, 8271711518: 25 of 31 had none).
Beside each: in how many of them somebody spoke over the caller's last sound, or less than 0.2 s behind it. Numbers alone, no model, never a word.
Bar, set on 1 January before any run: the piece to build is the largest row, if it has at least 1 of 3 of the late and the never cut together. None has: no piece by this. Under 30 of them: NOT COUNTED."""
import collections, contextlib, gzip, json, os, re, statistics, sys, tempfile

CALL = re.compile(r"\blamps?\b", re.I)
SAYS_ON_MS, BEHIND_MS, IN_TIME_MS, INTO_MS, BEFORE_MS, NEAR_MS, PAUSE_MS = 1_500, 3_000, 1_000, 600, 700, 400, 200
WAYS = ("done, and dropped", '"they may go on" there', 'only with others\' words behind: "they may go on"', "only with others' words behind: done", "asked, no answer", "never asked")
TOPICS = ('"hearing/line"', '"hearing/turn"', '"call/pause"', '"call/verdict"')


@contextlib.contextmanager
def opened(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        yield file


class NoPauses(ValueError):
    """What was asked at the pauses isn't on this record."""


def all_of(runs, out=print):
    some = []
    for n, run in enumerate(runs, 1):
        try:
            some += requests_of(run)
        except NoPauses:
            out(f"left out, no call/pause on its record: list {n} of {len(runs)}")
    return some


def last_speech(body, spoke):
    """Notes when the last speech of a line ended, in ms on the lamp's clock: by its final `hearing/line` (`sound.for_ms` from its start), else by its last pause. What `hearing/turn` says of an ended one
    is when it was closed, and not that (hear-m2, 8272545744)."""
    line = body.get("line")
    if body.get("state") == "pausing":
        if not spoke.get(line, (0, False))[1]:
            spoke[line] = (body["since_us"] / 1_000, False)
    elif body.get("final") and body.get("start_us") is not None and (body.get("sound") or {}).get("for_ms") is not None:
        spoke[line] = (body["start_us"] / 1_000 + body["sound"]["for_ms"], True)


def request_of(said):
    """(since, until, the others' sentences) of the first call in a case; None without one."""
    said = sorted((one for one in said if one.get("from") and one.get("to") and one.get("voice")), key=lambda one: one["from"])
    call = next((one for one in said if CALL.search(one.get("words") or "")), None)
    if not call:
        return None
    until = call["to"]
    for one in said:
        if one["voice"] == call["voice"] and call["from"] < one["from"] <= until + SAYS_ON_MS:
            until = max(until, one["to"])
    return call["from"], until, [one for one in said if one["voice"] != call["voice"]]


def way_of(asked, last):
    there = [said for until, said in asked if -BEFORE_MS <= until - last <= NEAR_MS]
    behind = [said for until, said in asked if until - last > NEAR_MS]
    for some, done, on in ((there, WAYS[0], WAYS[1]), (behind, WAYS[3], WAYS[2])):
        if "yes" in some:
            return done
        if "no" in some:
            return on
    return WAYS[4] if there or behind else WAYS[5]


def requests_of(run):
    requests, began, ended, asked, taken, offs, pauses, spoke = [], {}, {}, collections.defaultdict(dict), {}, [], 0, {}
    with opened(run, "cases.jsonl") as file:
        for text in file:
            if request := request_of(json.loads(text).get("said") or []):
                requests.append(request)
    with opened(run, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in TOPICS):
                continue
            row = json.loads(text)
            topic, at, body = row["t"], row["at"], row["b"]
            line = body.get("line")
            if topic.startswith("call/") and body.get("at_us"):
                offs.append(at - body["at_us"] / 1_000)
            if topic.startswith("hearing/"):
                last_speech(body, spoke)
            if topic == "hearing/line":
                if body.get("start_us") is not None:
                    began.setdefault(line, body["start_us"] / 1_000)
                if body.get("since_name") and body.get("until_us"):
                    asked[line].setdefault(body["until_us"] / 1_000, None)
            elif topic == "hearing/turn":
                if body.get("state") == "ended":
                    ended.setdefault(line, at)
            elif topic == "call/pause":
                pauses += 1
                if body.get("until_us") and body.get("finished") in ("yes", "no"):
                    asked[line][body["until_us"] / 1_000] = body["finished"]
            elif body.get("settled"):
                taken[line] = bool((body.get("called") or {}).get("open"))
    if not pauses:
        raise NoPauses
    off = statistics.median(offs)
    for since, last, others in requests:
        if not any(one["to"] > last and one["from"] < last + BEHIND_MS for one in others):
            continue
        shares = {}
        for line, start in began.items():
            if line in ended and line in spoke:
                shares[line] = min(last, spoke[line][0] + off) - max(since, start + off)
        line = max(shares, key=shares.get, default=None)
        over_it = any(one["from"] < last + PAUSE_MS and one["to"] > last for one in others)
        if line is None or shares[line] <= 0:
            yield {"row": "no line", "over_it": over_it}
            continue
        told, until = ended[line], spoke[line][0]
        after, into = told - last, until + off - last
        row = "not taken" if not taken.get(line) else "in time" if after <= IN_TIME_MS else "late" if into <= INTO_MS else "never cut"
        yield {"row": row, "over_it": over_it, "after": after, "way": way_of([(at + off, said) for at, said in asked[line].items()], last)}


def lines_in(run):
    """(all lines, those with words): each of these is one the mind is asked whom it was for (Hearing, 8283391596: what a cut costs)."""
    words = {}
    with opened(run, "bus.jsonl") as file:
        for text in file:
            if '"hearing/line"' in text[:60]:
                body = json.loads(text)["b"]
                words[body["line"]] = words.get(body["line"], False) or bool(body.get("words"))
    return len(words), sum(words.values())


def report(some, out=print):
    middle = lambda its: f"{statistics.median(its) / 1000:.1f}" if its else "-"
    nine = lambda its: f"{sorted(its)[min(len(its) - 1, int(len(its) * 0.9))] / 1000:.1f}" if its else "-"
    out(f"requests with others behind or over them: {len(some)}\n\n| the caller's own line | requests | of 100 | over, s behind their last sound: middle · nine in ten | others over the last sound |\n|---|---:|---:|---:|---:|")
    for row in ("in time", "late", "never cut", "not taken", "no line"):
        its = [one for one in some if one["row"] == row]
        after = [one["after"] for one in its if "after" in one]
        out(f"| {row} | {len(its)} | {100 * len(its) / max(1, len(some)):.0f} | {middle(after)} · {nine(after)} | {sum(one['over_it'] for one in its)} |")
    waited = [one for one in some if one["row"] in ("late", "never cut")]
    out(f"\n| what stood in the way, late and never cut: {len(waited)} | late | never cut | of 100 | over, s, middle | others over the last sound |\n|---|---:|---:|---:|---:|---:|")
    count = collections.Counter(one["way"] for one in waited)
    for way in WAYS:
        its = [one for one in waited if one["way"] == way]
        out(f"| {way} | {sum(one['row'] == 'late' for one in its)} | {sum(one['row'] == 'never cut' for one in its)} | {100 * len(its) / max(1, len(waited)):.0f} | {middle([one['after'] for one in its])} | {sum(one['over_it'] for one in its)} |")
    way, many = count.most_common(1)[0] if count else (None, 0)
    out("\n**" + (f"NOT COUNTED, {len(waited)} of them" if len(waited) < 30 else f"the piece: {way}" if 3 * many >= len(waited) else "no piece by this") + "**")


def test():
    start = 1_798_430_000_000
    say = lambda since, end, voice, words: {"from": start + since, "to": start + end, "voice": voice, "words": words}
    made = []

    def line(at, name, since, **more):
        made.append({"t": "hearing/line", "at": start + at, "b": {"line": name, "start_us": since * 1_000, **more}})
        return made[-1]

    def over(at, name, until):
        since = next(row["b"]["start_us"] for row in rows + made if row["t"] == "hearing/line" and row["b"]["line"] == name)
        return {"t": "hearing/turn", "at": start + at, "b": {"line": name, "state": "ended", "since_us": at * 1_000}}, {"t": "hearing/line", "at": start + at + 200, "b": {"line": name, "final": True, "start_us": since, "sound": {"for_ms": until - since // 1_000}}}

    said = lambda at, name, until, done: {"t": "call/pause", "at": start + at, "b": {"line": name, "until_us": until * 1_000, "finished": done, "at_us": at * 1_000}}
    took = lambda at, name, yes=True: {"t": "call/verdict", "at": start + at, "b": {"line": name, "settled": True, "called": {"open": yes}, "at_us": at * 1_000}}
    cases, rows = [], []

    def case(at, rest, *its):
        cases.append({"said": [say(at, at + 1_000, "A", "Hey Lamp"), say(at + 1_500, at + 3_000, "A", "and"), *rest]})
        rows.extend(one for it in its for one in (it if isinstance(it, tuple) else (it,)))

    B = lambda at, since=3_500, end=9_000: say(at + since, at + end, "B", "well")
    # Cut in time, and the next talker's line that began behind it isn't the caller's.
    case(0, [B(0)], line(200, "a", 0), said(3_300, "a", 3_000, "yes"), took(3_400, "a"), over(3_500, "a", 3_000), line(4_000, "a2", 3_500, since_name=True, until_us=5_000_000), over(12_000, "a2", 9_000))
    # A yes at the last word, dropped; the line goes on with the others.
    case(20_000, [B(20_000)], line(20_200, "b", 20_000), said(23_300, "b", 23_000, "yes"), said(25_000, "b", 24_500, "no"), took(29_000, "b"), over(29_500, "b", 29_000))
    # Asked only with others' words behind, who spoke over the last word; cut out late.
    case(40_000, [B(40_000, 2_900)], line(40_200, "c", 40_000), said(45_000, "c", 44_500, "no"), said(47_000, "c", 46_500, "yes"), took(47_000, "c"), over(47_100, "c", 43_000))
    # Never asked, never cut; not taken; no line at all; nobody behind them: not counted.
    case(60_000, [B(60_000)], line(60_200, "d", 60_000), took(69_000, "d"), over(69_500, "d", 69_000))
    case(80_000, [B(80_000)], line(80_200, "e", 80_000), took(89_000, "e", False), over(89_500, "e", 89_000))
    case(100_000, [B(100_000)])
    case(120_000, [B(120_000, 8_000)], line(120_200, "g", 120_000), took(123_400, "g"), over(123_500, "g", 123_000))
    with tempfile.TemporaryDirectory() as run:
        for name, its in (("cases.jsonl", cases), ("bus.jsonl", rows)):
            with open(os.path.join(run, name), "w") as file:
                file.write("\n".join(map(json.dumps, its)) + "\n")
        got, left = list(requests_of(run)), []
        assert all_of([run], left.append) == got and not left
        assert lines_in(run) == (len(began := {row["b"]["line"] for row in rows if row["t"] == "hearing/line"}), 0) and began
        with open(os.path.join(run, "bus.jsonl"), "w") as file:
            file.write("\n".join(json.dumps(row) for row in rows if row["t"] != "call/pause") + "\n")
        assert all_of([run], left.append) == [] and left == ["left out, no call/pause on its record: list 1 of 1"], left
    assert [(one["row"], one.get("way"), one["over_it"]) for one in got] == [("in time", WAYS[0], False), ("never cut", WAYS[0], False), ("late", WAYS[3], True), ("never cut", WAYS[5], False), ("not taken", WAYS[5], False), ("no line", None, False)], got
    assert way_of([(0, "no"), (900, "yes")], 0) == WAYS[1] and way_of([(900, "no")], 0) == WAYS[2] and way_of([(0, None)], 0) == WAYS[4] and way_of([(-900, "yes")], 0) == WAYS[5]
    for some, wanted in ((got[1:2] * 20 + got[3:4] * 15, "the piece: done, and dropped"), ([dict(got[1], way=way) for way in WAYS] * 6, "no piece"), (got * 9, "NOT COUNTED, 27")):
        told = []
        report(some, told.append)
        assert wanted in told[-1], told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report(all_of(sys.argv[1:]))
        for n, run in enumerate(sys.argv[1:], 1):
            print("list {}: {} lines, {} with words".format(n, *lines_in(run)))
    else:
        sys.exit(__doc__)
