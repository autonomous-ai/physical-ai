#!/usr/bin/env python3
"""Does the head attend to the right one (`pai-attention`)? Kind by kind, from a day's record, and what the two later rules would make of the same day.
No model is asked and nothing is written; it prints counts alone, no word and no number of anybody.

    python3 -B -I right_one.py [--from HH:MM] [--to HH:MM] [--day YYYY-MM-DD] FILE...
    python3 -B -I right_one.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not. Of it: `attention/focus`, `hearing/line`,
`call/verdict`, `world/state`.

For whom a line was is the last settled word of its verdict (a stop and a wait are for the lamp). Who said it the record hardly ever tells: `hearing/line` had
a `face` for none of 3,459 settled lines of 28 December. So the first two kinds are judged where only one is in view as the line begins, and it is them.

1. *for it*: within 1.5 s of its first word the head attends to the one who is there
2. *stays*: from there until 6 s after the verdict it goes to nobody else
3. *others, in a talk*: a line that isn't for the lamp, while it attends to somebody who is still there: it stays with them
4. *others, alone*: the same while it attends to nobody and the world calls the room busy: it turns to nobody
5. *comes*: somebody near comes to a lamp with nobody at it: attended to within 2 s

6. *another joins*: a line for the lamp while it attends to somebody else who stays: whoever it goes over to for it (once the line is settled as the lamp's, that
   is the caller) is attended to within 1.5 s of its first word

Four columns: as it was; with "people who are busy with each other are left alone" (`Attention::reason`, 52e2c3259d); with "whose last line was for somebody
else isn't turned to for the next" beside it (55ac5baa77, built and not joined); and in its place "in a talk it stays": while a conversation is open and whom it
attends to is there, a line that began or a mouth that moves takes it to nobody else, and only a call does. They are the same day with the focus left out where
the rule forbids it: the one before stands then, as long as they are there, and each word of the focus, once a second, is asked anew. It is no play of the program.

Bars, before any run: each kind right 9 times in 10; one with fewer than 10 cases says nothing. A rule is worth joining if it brings 3 or 4 over its bar and
takes neither 1 nor 5 under it.
"""
import argparse, base64, bisect, collections, datetime, gzip, json, re  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
FOCUS, LINE, VERDICT, WORLD = "attention/focus", "hearing/line", "call/verdict", "world/state"
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
AT = re.compile(r'"at"\s*:\s*(\d+)')
PEOPLE, DECODE = re.compile(r'"people"\s*:\s*(?=\[)'), json.JSONDecoder().raw_decode
ROOM, OPEN = re.compile(r'"room"\s*:\s*"(\w+)"'), re.compile(r'"conversation_open"\s*:\s*(true|false)')
HERE = re.compile(r'"here"\s*:\s*\{[^{}]*?"someone"\s*:\s*(true|false)')
SOON, STAYS, COMES, CAME = 1_500, 6_000, 2_000, 3_000
KINDS = ("for it", "stays", "others, in a talk", "others, alone", "comes", "another joins")
WAYS = ("as it was", "busy left alone", "and who spoke to others", "busy, and in a talk it stays")


def world(text):
    found = PEOPLE.search(text)
    people = [one for one in (DECODE(text, found.end())[0] if found else []) if isinstance(one, dict) and one.get("track")]
    room, open_, here = ROOM.search(text), OPEN.search(text), HERE.search(text)
    return {"whose": {name: one["track"] for one in people for name in one.get("ids") or []}, "there": {one["track"] for one in people},
            "near": {one["track"] for one in people if one.get("near")}, "facing": {one["track"] for one in people if one.get("facing")},
            "open": bool(open_ and open_[1] == "true"), "busy": bool(room and room[1] == "busy") and not (open_ and open_[1] == "true"), "here": bool(here and here[1] == "true")}


def messages(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (FOCUS, LINE, VERDICT, WORLD):
                    continue
                try:
                    at = AT.search(text[:200]) or AT.search(text[-200:])
                    if found[1] == WORLD and '"payload_b64"' not in text and at:
                        yield int(at[1]), WORLD, world(text)
                        continue
                    one = json.loads(text)
                    if "payload_b64" in one:
                        body = base64.b64decode(one["payload_b64"]).decode()
                        yield one["header"]["at_unix_ms"], found[1], world(body) if found[1] == WORLD else json.loads(body)
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            pass


NOBODY = {"whose": {}, "there": set(), "near": set(), "facing": set(), "busy": False, "open": False, "here": None}


class Timeline:
    """What stood when: the newest value at a time."""
    def __init__(self, first):
        self.at, self.value, self.why = [0], [first], {}

    def add(self, at, value):
        self.at.append(at)
        self.value.append(value)

    def when(self, at):
        return self.value[bisect.bisect_right(self.at, at) - 1]

    def within(self, since, until):
        """What stood at `since`, and each change up to `until`."""
        first = bisect.bisect_right(self.at, since)
        return [(since, self.when(since))] + list(zip(self.at[first:], self.value[first:]))[:bisect.bisect_right(self.at, until) - first]


def read(rows):
    worlds, focus, lines, verdicts, comes, bad = Timeline(NOBODY), [], {}, {}, [], 0
    now, came_at, last = NOBODY, None, None
    for at, topic, body in rows:
        if topic is None:
            bad += 1
        elif topic == WORLD:
            if body["here"] and now["here"] is False:
                came_at = at
                if body["near"]:
                    comes.append((at, body["near"]))
            now = body
            worlds.add(at, body)
        elif topic == LINE:
            one = lines.setdefault(body.get("line"), {"at": at, "face": None})
            one["face"] = body.get("face") or one["face"]
        elif topic == VERDICT:
            if body.get("settled"):
                halts = body.get("kind") in ("stop", "pause")
                verdicts[body.get("line")] = (at, bool((body.get("called") or {}).get("open")) or halts)
        else:
            last = body.get("track")
            focus.append({"at": at, "to": last, "why": body.get("why"), "came": came_at is not None and at - came_at <= CAME})
    return worlds, focus, lines, verdicts, comes, bad


def said_by(lines, verdicts, worlds):
    """Each settled line: when it began, who said it where that is known, when it was settled, whether for the lamp."""
    known = []
    for name, one in lines.items():
        if name not in verdicts:
            continue
        settled, for_it = verdicts[name]
        there = worlds.when(one["at"])["there"]
        # The world has a number for a new face a moment later.
        who = worlds.when(one["at"] + 1_000)["whose"].get(one["face"]) if one["face"] else None
        if who not in there:
            who = next(iter(there)) if len(there) == 1 and for_it else None
        known.append({"at": one["at"], "who": who, "settled": max(settled, one["at"]), "for_it": for_it})
    return sorted(known, key=lambda one: one["at"])


def played(focus, worlds, known, way):
    """The focus of the day, without the changes that the rule forbids."""
    out, now = Timeline(None), None
    settled = collections.defaultdict(list)     # by whom the program itself took them for: whoever it turned to in the line
    for change in focus:
        if change["to"] is not None:
            last = [one for one in known if one["at"] <= change["at"] <= one["settled"] + 500]
            if last:
                settled[change["to"]].append((last[-1]["settled"], last[-1]["for_it"]))
    for change in focus:
        at, to = change["at"], change["to"]
        then = worlds.when(at)
        # In a talk only a call takes it from whom it is with, also not somebody whose face is turned to it.
        if way == 3 and then["open"] and change["why"] != "called" and to not in (None, now) and now is not None and now in then["there"]:
            to = now
        elif way and to is not None and not (change["why"] == "called" or change["came"] or to in then["facing"]):
            before = [one for one in settled[to] if one[0] < at]
            others = way == 2 and change["why"] in ("heard", "speaking") and before and not max(before)[1]
            if then["busy"] or others:
                to = now if now in then["there"] and not then["busy"] else None
        if to != now:
            now = to
            out.add(at, now)
            out.why[at] = (change["why"], "a talk is open" if then["open"] else "busy" if then["busy"] else "neither",
                           "turned to it" if to in then["facing"] else "not turned to it")
    return out


def judge(focus, worlds, known, comes, as_it_was):
    right = {kind: [] for kind in KINDS}
    right["why"] = collections.Counter()
    for one in known:
        at, who = one["at"], one["who"]
        if one["for_it"] and who:
            soon = any(to == who for _, to in focus.within(at, at + SOON))
            right["for it"].append(soon)
            if soon:
                to_it = {other["who"] for other in known if other["for_it"] and at <= other["at"] <= one["settled"] + STAYS}
                after = [to for when, to in focus.within(at, one["settled"] + STAYS) if when > at + SOON]
                right["stays"].append(all(to is None or to in to_it for to in after))
        if one["for_it"]:
            before, after = focus.when(at), as_it_was.when(one["settled"] + 1_500)
            if None not in (before, after) and before != after and before in worlds.when(at)["there"]:
                right["another joins"].append(any(to == after for _, to in focus.within(at, at + SOON)))
            continue
        before = focus.when(at)
        went = any(to is not None and to != before for when, to in focus.within(at, one["settled"] + 500) if when > at)
        if before is not None and before != who and before in worlds.when(at)["there"] and len(worlds.when(at)["there"]) > 1:
            right["others, in a talk"].append(not went)
            if went:
                first = next(when for when, to in focus.within(at, one["settled"] + 500) if when > at and to is not None and to != before)
                right["why"][focus.why.get(first)] += 1
        elif before is None and worlds.when(at)["busy"]:
            right["others, alone"].append(not went)
    for at, near in comes:
        right["comes"].append(any(to in near for _, to in focus.within(at, at + COMES)))
    return right


def show(worlds, focus, lines, verdicts, comes, bad):
    known = said_by(lines, verdicts, worlds)
    print(f"{len(worlds.at) - 1} words of the world, {len(focus)} words of the focus, {len(verdicts)} settled lines, {sum(one['for_it'] for one in known)} for the lamp; of {sum(bool(one['who']) for one in known)} it is known who said them; "
          f"of the lamp's {sum(one['for_it'] and not worlds.when(one['at'])['there'] for one in known)} came with nobody in view; {bad} messages not read\n")
    ways = [judge(played(focus, worlds, known, way), worlds, known, comes, played(focus, worlds, known, 0)) for way in range(len(WAYS))]
    print("| kind | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for kind in KINDS:
        cells = []
        for way in ways:
            got, of = sum(way[kind]), len(way[kind])
            word = "too few" if of < 10 else "held" if got * 10 >= of * 9 else "**missed**"
            cells.append(f"{got} of {of} · {word}")
        print(f"| {kind} | " + " | ".join(cells) + " |")
    print("\nWhere it went over to somebody else while it was with one, by the reason, the room, and whether they were turned to it:\n")
    print("| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for why in sorted({why for way in ways for why in way["why"] if why}, key=lambda why: -ways[0]["why"][why]):
        print(f"| {' · '.join(str(part) for part in why)} | " + " | ".join(str(way["why"][why]) for way in ways) + " |")
    return ways


def test():
    def state(people, busy=False, here=True):
        return {"whose": {f"f-{name}": name for name in people}, "there": set(people), "near": set(people), "facing": {name for name in people if people[name]},
                "busy": busy, "open": not busy, "here": here}

    def line(name, who):
        return {"line": name, "face": f"f-{who}"}

    def verdict(name, for_it):
        return {"line": name, "settled": True, "called": {"open": for_it}}
    two = {"a": True, "b": False}
    rows = [(1_000, WORLD, state({}, here=False)), (5_000, WORLD, state({"a": True})), (5_500, FOCUS, {"track": "a", "why": "arrived"}),
            (6_000, WORLD, state(two)),
            # a speaks to it, and is attended to already; b says something to a colleague, and the head goes over.
            (10_000, LINE, line("l1", "a")), (12_000, VERDICT, verdict("l1", True)),
            (13_000, LINE, line("l2", "b")), (13_300, FOCUS, {"track": "b", "why": "heard"}), (15_000, VERDICT, verdict("l2", False)),
            (16_000, FOCUS, {"track": "a", "why": "called"}),
            (30_000, LINE, line("l3", "b")), (30_200, FOCUS, {"track": "b", "why": "heard"}), (32_000, VERDICT, verdict("l3", False)),
            (33_000, FOCUS, {"track": None}), (40_000, WORLD, state(two, busy=True)),
            (41_000, LINE, line("l4", "b")), (41_200, FOCUS, {"track": "b", "why": "speaking"}), (43_000, VERDICT, verdict("l4", False))]
    parts = read(rows)
    as_it_was, busy, others, in_a_talk = show(*parts)
    assert as_it_was["comes"] == [True] and as_it_was["for it"] == [True]
    assert as_it_was["stays"] == [False], "it went over to b within six seconds"
    assert as_it_was["others, in a talk"] == [False, False] and as_it_was["others, alone"] == [False]
    assert busy["others, alone"] == [True] and busy["others, in a talk"] == [False, False], "a busy room alone is left alone"
    assert others["others, in a talk"] == [False, True], "looked at for the first sentence, and for the next no more"
    assert others["for it"] == [True] and others["comes"] == [True]
    assert in_a_talk["others, in a talk"] == [True, True] and in_a_talk["stays"] == [True] and in_a_talk["for it"] == [True]
    # b says something to the lamp itself: gone over to at the first word as it was, and once it's settled where it stays in a talk.
    rows = [(1_000, WORLD, state(two)), (1_100, FOCUS, {"track": "a", "why": "facing"}), (5_000, LINE, line("l1", "b")), (5_200, FOCUS, {"track": "b", "why": "heard"}),
            (7_000, VERDICT, verdict("l1", True)), (7_050, FOCUS, {"track": "b", "why": "called"})]
    ways = show(*read(rows))
    assert ways[0]["another joins"] == [True] and ways[3]["another joins"] == [False], "two seconds late: what the rule costs"
    # Whoever says it to the lamp, turned to it, is attended to in a busy room too.
    rows = [(1_000, WORLD, state({"a": True}, busy=True)), (2_000, LINE, line("l1", "a")), (2_300, FOCUS, {"track": "a", "why": "heard"}),
            (4_000, VERDICT, verdict("l1", True))]
    assert all(way["for it"] == [True] for way in show(*read(rows)))
    # b is turned to the lamp and talks with a colleague: in a talk with a that takes it over in every way but the last.
    rows = [(1_000, WORLD, {**state({"a": True, "b": True})}), (1_100, FOCUS, {"track": "a", "why": "called"}), (5_000, LINE, line("l1", "b")),
            (5_200, FOCUS, {"track": "b", "why": "heard"}), (7_000, VERDICT, verdict("l1", False))]
    assert [way["others, in a talk"] for way in show(*read(rows))] == [[False], [False], [False], [True]]
    print("test: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    rows = [row for name in args.files for row in messages(name)]
    rows = [row for row in rows if row[1] is None or (ends[0] is None or row[0] >= ends[0]) and (ends[1] is None or row[0] <= ends[1])]
    rows.sort(key=lambda row: row[0])
    show(*read(rows))


if __name__ == "__main__":
    main()
