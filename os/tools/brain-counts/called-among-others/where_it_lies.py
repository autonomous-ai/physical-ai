#!/usr/bin/env python3
"""Somebody calls the lamp while others talk on, and its voice begins later than 4 s. Where do the seconds lie, station by station, and is it the same place each time? (The PM, 8299598264 (2) on #13470, 2 January.) No model is asked and no word printed.

    python3 -B -I where_it_lies.py RUN [--day FOLDER] [--against RUN ...]
    python3 -B -I where_it_lies.py --test

RUN: the folder of a played list, with cases.jsonl(.gz) and bus.jsonl(.gz). FOLDER: the day's record, `day.*.jsonl`, plain, gzip or xz, for when the talk was asked and had its first letter; without it those two stay in "thinks". --against: lists played in the quiet, for the same table of each station's middle.

Zero is the last sound of the CALLER, by the list itself: the ear's own end of a line is the others' where they talk on in it. Each station runs from the end of the one before; one that was there before it took nothing (0).
  on       the others talk on in the caller's line: from the caller's last sound to the line's last sound
  closed   -> the line is over (`hearing/turn` ended)
  read     -> its reading as a whole line (`hearing/line`, final)
  judged   -> it is known for good that it was for the lamp (`call/verdict`, settled and open)
  asked    -> the talk is asked (day's record, round 1)           } without it: thinks, to the first words
  letter   -> its first letter                                     }
  words    -> the first words to say are given to the voice (`act/progress` started, less its took_ms)
  turn     -> the last word of anybody else's before the lamp began, by the list: it waits for a gap. Where it begins into a sentence, all of the wait is here, the making of the sound too
  voice    the rest of that way: nobody spoke, the sound was made
"yes at": what the mind said about the caller being done, at a pause within 0.7 s before and 0.4 s behind their last sound (`call/pause`): yes, no, - for nobody asked.
"first sign": when it was known that the line was perhaps the lamp's (any open verdict), from the caller's last sound; before it: negative.
Where a slow one lost its time: the station that lies furthest above the middle of the quick ones of the same list. ONE PLACE, if that is the same one in at least 9 of 12 (3 of 4); else not. Set before any run."""
import argparse, collections, contextlib, gzip, json, lzma, os, pathlib, re, statistics, sys, tempfile  # noqa: E401

CALL = re.compile(r"\blamps?\b", re.I)
SLOW_MS, WITHIN_MS, SAYS_ON_MS, BEFORE_MS, NEAR_MS = 4_000, 15_000, 1_500, 700, 400
TOPICS = ("hearing/line", "hearing/turn", "call/pause", "call/verdict", "mind/decision", "act/progress")
STATIONS = ("on", "closed", "read", "judged", "asked", "letter", "words", "turn", "voice")


@contextlib.contextmanager
def opened(path):
    path = str(path)
    if not os.path.exists(path):
        path += ".gz"
    with open(path, "rb") as plain:
        head = plain.read(6)
    with (gzip.open if head[:2] == b"\x1f\x8b" else lzma.open if head == b"\xfd7zXZ\x00" else open)(path, "rt", errors="replace") as file:
        yield file


def rows_of(path):
    with opened(path) as file:
        try:
            for text in file:
                try:
                    yield json.loads(text)
                except ValueError:
                    continue
        except EOFError:
            pass


def request_of(said):
    """(since, until, the others' sentences) of the first call in a case, with what the same voice says on within 1.5 s."""
    said = sorted((one for one in said if one.get("from") and one.get("to")), key=lambda one: one["from"])
    call = next((one for one in said if CALL.search(one.get("words") or "")), None)
    if not call:
        return None
    until, own = call["to"], [call]
    for one in said:
        if one is not call and one.get("voice") == call.get("voice") and call["from"] < one["from"] <= until + SAYS_ON_MS:
            until = max(until, one["to"])
            own.append(one)
    return call["from"], until, [one for one in said if not any(one is mine for mine in own)]


def clock_of(events):
    """Wall ms less the lamp's own ms, by what is stamped as it is sent."""
    offs = [one["at"] - one["b"]["at_us"] / 1000 for one in events if one["t"] in ("call/verdict", "act/progress", "call/pause") and isinstance(one.get("b"), dict) and one["b"].get("at_us")]
    return statistics.median(offs) if offs else None


def talk_of(folder):
    """{line: (asked, first letter)} of round 1, in the lamp's own ms."""
    asked, letter = {}, {}
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")) if folder else ():
        for row in rows_of(path):
            facts = row.get("facts") or {}
            if facts.get("cause") != "line" or facts.get("round") != 1 or row.get("at_us") is None:
                continue
            line = facts.get("cause_id")
            # An answer begun again counts from its last beginning: what was let go before was never heard.
            if row.get("what") == "asked":
                asked[line] = row["at_us"] / 1000
                letter.pop(line, None)
            elif row.get("what") == "answered" and facts.get("first_ms") is not None and line in asked:
                letter[line] = asked[line] + facts["first_ms"]
    return {line: (at, letter.get(line)) for line, at in asked.items()}


def read(run, day=None):
    cases = list(rows_of(os.path.join(run, "cases.jsonl")))
    played = clock_of([event for case in cases for event in case.get("events") or []])
    bus = [row for row in rows_of(os.path.join(run, "bus.jsonl")) if row.get("t") in TOPICS and isinstance(row.get("b"), dict)]
    own = clock_of(bus)
    if own is None:
        sys.exit("nothing in the record has the lamp's own clock: no count")
    # The list's seconds, and the record's where it was written by another clock, are laid on the lamp's own.
    list_off = own if played is None else played
    lines, causes, spoken, pauses = {}, {}, [], collections.defaultdict(list)
    for row in bus:
        topic, at, b = row["t"], row["at"] - own, row["b"]
        line = lines.setdefault(b["line"], {"began": None, "last": None, "ended": None, "final": None, "verdict": None, "sign": None}) if b.get("line") else None
        if topic == "hearing/line" and line is not None:
            if b.get("start_us") is not None and line["began"] is None:
                line["began"] = b["start_us"] / 1000
            if b.get("final"):
                line["final"] = at if line["final"] is None else line["final"]
                if b.get("start_us") is not None and (b.get("sound") or {}).get("for_ms") is not None and line["last"] is None:
                    line["last"] = b["start_us"] / 1000 + b["sound"]["for_ms"]
        elif topic == "hearing/turn" and line is not None and b.get("state") == "ended" and line["ended"] is None:
            line["ended"] = at
        elif topic == "call/pause" and line is not None and b.get("until_us"):
            pauses[b["line"]].append((b["until_us"] / 1000, b.get("finished")))
        elif topic == "call/verdict" and line is not None and (b.get("called") or {}).get("open"):
            line["sign"] = b["at_us"] / 1000 if line["sign"] is None else line["sign"]
            if b.get("settled") and line["verdict"] is None:
                line["verdict"] = b["at_us"] / 1000
        elif topic == "mind/decision" and b.get("cause") == "line":
            for name in [b["cause_id"], *(b.get("also") or [])]:
                causes.setdefault(b["id"], name)
        elif topic == "act/progress" and b.get("kind") == "speech" and b.get("status") == "started":
            spoken.append((b["at_us"] / 1000, b.get("took_ms") or 0, b.get("cause")))
    talk, out, none = talk_of(day), [], []
    for case in cases:
        request = request_of(case.get("said") or [])
        if not request:
            continue
        since, zero = request[0] - list_off, request[1] - list_off
        others = [(one["from"] - list_off, one["to"] - list_off) for one in request[2]]
        mine = sorted((sound, took, causes.get(cause, cause)) for sound, took, cause in spoken if zero - 500 <= sound <= zero + WITHIN_MS)
        found = next((one for one in mine if one[2] in lines and lines[one[2]]["began"] is not None and lines[one[2]]["began"] < zero), None)
        if not found:
            none.append(case.get("id", "?"))
            continue
        out.append(parts_of(case.get("id", "?"), zero, others, found, lines[found[2]], pauses[found[2]], talk.get(found[2])))
    return out, none


def parts_of(name, zero, others, found, line, pauses, talk):
    sound, took, _ = found
    asked, letter = talk or (None, None)
    marks, at, parts = [line["last"], line["ended"], line["final"], line["verdict"], asked, letter, sound - took], zero, {}
    for station, mark in zip(STATIONS, marks):
        mark = at if mark is None else min(max(mark, at), max(sound, at))
        parts[station], at = mark - at, mark
    # While the answer was ready: up to the last word of anybody else's before the lamp began, by the list; their short pauses are in it.
    parts["turn"] = max((min(b, sound) - at for a, b in others if a < sound and b > at), default=0)
    parts["voice"] = sound - at - parts["turn"]
    near = [said for until, said in pauses if -BEFORE_MS <= until - zero <= NEAR_MS]
    return {"id": name, "all": sound - zero, **parts, "yes": "yes" if "yes" in near else near[-1] if near else "-", "talk": talk is not None,
            "sign": None if line["sign"] is None else line["sign"] - zero, "ready": any(a <= at < b for a, b in others), "into": any(a <= sound < b - 150 for a, b in others)}


def middle(some, station):
    return statistics.median([one[station] for one in some]) if some else 0


def tell(name, some, none, rows=True):
    s = lambda ms: f"{ms / 1000:.1f}"  # noqa: E731
    slow, quick = [one for one in some if one["all"] > SLOW_MS], [one for one in some if one["all"] <= SLOW_MS]
    print(f"## {name}: {len(some)} answered within {WITHIN_MS // 1000} s, {len(slow)} later than {SLOW_MS // 1000} s; no answer: {len(none)}; with the talk's own times: {sum(one['talk'] for one in some)}\n")
    head = "| s | all | " + " | ".join(STATIONS) + " |"
    print(head + "\n|---|" + "---:|" * (len(STATIONS) + 1))
    for what, its in (("the slow ones, middle", slow), ("the quick ones, middle", quick)):
        print(f"| {what}, {len(its)} | {s(middle(its, 'all'))} | " + " | ".join(s(middle(its, one)) for one in STATIONS) + " |")
    if slow and quick:
        mean = lambda its, one: sum(x[one] for x in its) / len(its)  # noqa: E731
        print(f"| **more in the slow ones, mean** | {s(mean(slow, 'all') - mean(quick, 'all'))} | " + " | ".join(s(mean(slow, one) - mean(quick, one)) for one in STATIONS) + " |")
    if not rows:
        return None
    worst = lambda one: max(STATIONS, key=lambda station: one[station] - middle(quick, station))  # noqa: E731
    beside = sorted(quick, key=lambda one: abs(one["all"] - middle(quick, "all")))[:5]
    print("\n" + head[:-1] + "| yes at | first sign | others speak when it's ready | begins into a sentence | lost at |\n|---|" + "---:|" * (len(STATIONS) + 2) + "---|---|---|")
    for its, mark in ((sorted(slow, key=lambda one: -one["all"]), "**"), (sorted(beside, key=lambda one: -one["all"]), "")):
        for one in its:
            print(f"| {mark}{one['id'][-12:]}{mark} | {s(one['all'])} | " + " | ".join(s(one[x]) for x in STATIONS) + f" | {one['yes']} | {'-' if one['sign'] is None else s(one['sign'])} | {'yes' if one['ready'] else 'no'} | {'yes' if one['into'] else 'no'} | {worst(one) if mark else ''} |")
    lost = collections.Counter(map(worst, slow))
    print("\nwhere the slow ones lost it: " + (", ".join(f"{what} {many}" for what, many in lost.most_common()) or "none slow"))
    first, many = lost.most_common(1)[0] if lost else (None, 0)
    print(f"**{'ONE PLACE: ' + first if slow and 4 * many >= 3 * len(slow) else 'NOT ONE PLACE' if slow else 'NO SLOW ONE'}**")
    print("yes at their last sound: slow " + str(dict(collections.Counter(one["yes"] for one in slow))) + ", quick " + str(dict(collections.Counter(one["yes"] for one in quick))))
    if none:
        print("no answer: " + ", ".join(one[-12:] for one in none))
    return first if slow and 4 * many >= 3 * len(slow) else None


def test():
    import io
    W, D = 1_800_000_000_000, 400  # the lamp's own clock begins at W; the record was written by one 400 ms ahead
    cases, bus, day = [], [], []

    def case(n, others, last, ended, final, verdict, asked, letter, words, sound, yes=None, answered=True):
        t, line = n * 60_000, f"l{n}"
        said = [{"from": W + t, "to": W + t + 2000, "voice": "a", "words": "Hey Lamp, x?"}, *({"from": W + t + a, "to": W + t + b, "voice": "b", "words": "y"} for a, b in others)]
        cases.append({"id": f"c{n}", "said": said, "events": [{"t": "call/verdict", "at": W + t + verdict, "b": {"at_us": (t + verdict) * 1000}}]})
        put = lambda topic, at, **b: bus.append({"t": topic, "at": W + D + t + at, "b": {**b, "at_us": (t + at) * 1000}})  # noqa: E731
        put("hearing/line", 300, line=line, start_us=t * 1000, final=False)
        put("call/verdict", 900, line=line, called={"open": True})
        if yes:
            put("call/pause", 2300, line=line, until_us=(t + 1900) * 1000, finished=yes)
        put("hearing/turn", ended, line=line, state="ended")
        put("hearing/line", final, line=line, start_us=t * 1000, final=True, sound={"for_ms": last})
        put("call/verdict", verdict, line=line, called={"open": True}, settled=True)
        if not answered:
            return
        for what, at, more in (("asked", asked, {}), ("answered", letter + 900, {"first_ms": letter - asked})):
            day.append({"at_us": (t + at) * 1000, "what": what, "facts": {"cause": "line", "cause_id": line, "round": 1, **more}})
        put("mind/decision", words, id=f"d{n}", cause="line", cause_id=line)
        put("act/progress", sound, kind="speech", status="started", cause=f"d{n}", took_ms=sound - words)

    # Quick: nobody behind them. Slow by the line that the others kept open; slow by the gap; and one that was never answered.
    for n in (1, 2, 3):
        case(n, [], 2000, 2600, 2700, 2800, 2800, 3400, 3500, 4000, "yes")
    case(4, [(2300, 6000)], 6000, 6600, 6700, 6800, 6800, 7400, 7500, 8000, "yes")
    case(5, [(2700, 7000)], 2000, 2600, 2700, 2800, 2800, 3400, 3500, 7500)
    case(6, [], 2000, 2600, 2700, 2800, 0, 0, 0, 0, "no", answered=False)
    with tempfile.TemporaryDirectory() as run:
        for name, its in (("cases.jsonl", cases), ("bus.jsonl", bus), ("day.1.jsonl", day)):
            pathlib.Path(run, name).write_text("\n".join(map(json.dumps, its)) + "\n{cut")
        some, none = read(run, run)
        got = {one["id"]: {x: round(one[x]) for x in STATIONS} for one in some}
        assert none == ["c6"] and [round(one["all"]) for one in some] == [2000, 2000, 2000, 6000, 5500], some
        assert got["c1"] == dict(on=0, closed=600, read=100, judged=100, asked=0, letter=600, words=100, turn=0, voice=500), got["c1"]
        assert got["c4"] == {**got["c1"], "on": 4000} and got["c5"] == {**got["c1"], "turn": 3500}, got
        assert [one["yes"] for one in some] == ["yes"] * 4 + ["-"] and round(some[0]["sign"]) == -1100 and some[4]["ready"] and not some[3]["ready"]
        assert round(read(run)[0][0]["words"]) == 700
        shown, sys.stdout = sys.stdout, io.StringIO()
        try:
            assert tell("x", some, none) is None and "NOT ONE PLACE" in sys.stdout.getvalue() and tell("x", some[:4], none) == "on"
        finally:
            sys.stdout = shown
    print("OK")


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("run", nargs="?")
    a.add_argument("--day")
    a.add_argument("--against", nargs="+", default=[])
    a.add_argument("--test", action="store_true")
    o = a.parse_args()
    if o.test:
        sys.exit(test())
    if not o.run:
        a.error("RUN, or --test")
    tell("called among others", *read(o.run, o.day))
    for n, run in enumerate(o.against, 1):
        print()
        tell(f"in the quiet, {n}", *read(run, o.day), rows=False)
