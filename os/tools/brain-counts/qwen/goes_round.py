"""Does the thinking go round in a circle: a new place, a thought, it moves its head, so a new place again? Reviewer 5's worry of 30 December (8226745105 on #13270): a replay can't show it.

  goes_round.py NAME=HH:MM-HH:MM[@YYYY-MM-DD] ... -- DAY_RECORD ...     each window one column; the files may be gzip or not
  goes_round.py --test

A thought is *of its own making* where it began by what the lamp sees (SEES) while a move that a thought had asked for was under way, or soon behind its end: 20 s, as long
as the program itself holds back for a look whose end it was never told, and 30 s for "looked", as a small look is asked up to 10 s behind the move and may take 20 s to answer. A move that was cut has turned the head too.
A round is four and more such in a row, with no thought for any other reason between. Bars, set before any run on a lamp with "a place" (31 December, 0:15):
- begun by "a place" *of its own making*: at most 60 an hour in the second half of the window. Not by all of them: by the replay "a place" begins 85 an hour where nothing can go round, 25 of them behind a
  move of its own; a circle of 14 s would be 250 (Reviewer 5, 8228500119)
- at most 1 thought in 10 stands in a round
Either missed: it goes round, and the longest rounds say when to look. HELD wants 20 minutes, 20 thoughts, and a reason told for each: a build from before 30 December tells none.
It can't say whether somebody was there: name the windows so. Prints no words, and no id."""
import collections
import datetime
import gzip
import json
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
SEES = ("a place", "a look", "looked", "turned")
NEAR_MS, ROUND = {"looked": 30_000}, 4


def rows(files):
    seen = set()
    for name in files:
        with open(name, "rb") as raw:
            opener = gzip.open if raw.read(2) == b"\x1f\x8b" else open
        try:
            with opener(name, "rt", errors="replace") as text:
                for line in text:
                    if '"stream"' not in line and '"act"' not in line:
                        continue
                    try:
                        row = json.loads(line)
                    except ValueError:
                        continue
                    facts, what, one = row.get("facts") or {}, (row.get("by"), row.get("what")), str(row.get("id", ""))
                    if (what, one) in seen:
                        continue
                    if what == ("stream", "asked") and one.count("-") == 2 and facts.get("round", 1) == 1:
                        seen.add((what, one))
                        yield "thought", row["at_ms"], one, facts.get("new")
                    elif what == ("act", "did") and facts.get("who") == "body" and (str(facts.get("outcome")).startswith("did") or str(facts.get("outcome")).startswith("cut") and (facts.get("took_ms") or 0) > 0):
                        seen.add((what, one))
                        yield "moved", row["at_ms"], str(facts.get("ask") or ""), row["at_ms"] - (facts.get("took_ms") or 0)
        except EOFError:
            print(f"(the end of {name.rsplit('/', 1)[-1]} is cut off)", file=sys.stderr)


def window(day, start, end):
    thoughts = sorted((ms, one, new) for kind, ms, one, new in day if kind == "thought" and start <= ms < end)
    # Whichever thought had asked for it: where one follows on the other, the next has often begun before the head is there.
    names = {one for kind, _, one, _ in day if kind == "thought"}
    moved = [(began, ms) for kind, ms, ask, began in day if kind == "moved" and ask.rsplit("-", 1)[0] in names]
    rounds, now, linked = [], [], []
    for one in thoughts:
        own = one[2] in SEES and any(began <= one[0] <= ended + NEAR_MS.get(one[2], 20_000) for began, ended in moved)
        if own:
            linked.append(one)
            now.append(one)
        else:
            rounds.append(now)
            now = []
    rounds = [one for one in rounds + [now] if len(one) >= ROUND]
    minutes, n = (end - start) / 6e4, len(thoughts)
    half = start + (end - start) / 2
    places, own_places = (sum(new == "a place" and ms >= half for ms, _, new in some) * 120 / minutes for some in (thoughts, linked))
    inside = sum(map(len, rounds))
    if n < 20 or minutes < 20:
        word = "NO VERDICT: under 20 thoughts or minutes"
    elif any(new is None for _, _, new in thoughts):
        word = "NO VERDICT: a thought without its reason"
    elif thoughts[-1][0] < half or thoughts[0][0] > half:
        word = "NO VERDICT: no thought in one half"
    elif not any(kind == "moved" and start <= ms < end for kind, ms, *_ in day):
        word = "NO VERDICT: no move of the body in it"
    else:
        word = "MISSED" if own_places > 60 or inside > n / 10 else "HELD"
    why = collections.Counter(new or "none told" for _, _, new in thoughts)
    longest = sorted(rounds, key=len, reverse=True)[:3]
    return {"thoughts": n, "an hour": round(60 * n / minutes), '"a place", second half, an hour': round(places), "of these of its own making": round(own_places), "moves that a thought had asked for": sum(start <= ended < end for _, ended in moved), "thoughts of its own making": len(linked), "in a round": inside, "rounds": len(rounds), "it doesn't go round": word}, why, longest


def test():
    def day(news, moves=True, gap=10_000):
        out = []
        for n, new in enumerate(news):
            out.append(("thought", n * gap, f"a-1-{n}", new))
            if moves:
                out.append(("moved", n * gap + 3_000, f"a-1-{n}-0", n * gap + 2_000))
        return out
    # A move of somebody else's: the record has moves, and none is a thought's.
    other = [("moved", ms, "d-1", ms) for ms in (1_000, 1_900_000)]
    hour = 3_600_000
    calm = ["a talk", "a place", "event"] * 20
    got = window(day(calm, False, 60_000) + other, 0, hour)[0]
    assert (got["thoughts"], got["in a round"], got["it doesn't go round"]) == (60, 0, "HELD"), got
    # Round in a circle: each by the move of the one before it.
    got, _, longest = window(day(["a talk"] + ["a place"] * 359), 0, hour)
    assert (got["rounds"], got["in a round"], got["it doesn't go round"]) == (1, 359, "MISSED") and len(longest[0]) == 359, got
    assert got["thoughts of its own making"] == 359
    # Rare places, and yet a tenth of all in one round. A talk in between ends it.
    news = ["a talk"] * 50 + ["a place"] * 11 + ["a talk"] * 44
    assert window(day(news, gap=60_000), 0, hour)[0]["in a round"] == 0, "a minute behind the move is no round"
    assert window(day(news, gap=12_000), 0, 1_260_000)[0]["it doesn't go round"] == "MISSED"
    assert window(day(["a place", "a place", "a place", "a talk"] * 10, gap=12_000), 0, hour)[0]["rounds"] == 0
    # Somebody else's move, a skill's or the voice's, is none of a thought's.
    theirs = [(kind, ms, "d-1" if kind == "moved" else one, new) for kind, ms, one, new in day(["a place"] * 180)]
    assert window(theirs, 0, hour)[0]["thoughts of its own making"] == 0
    # The next began while the head was on its way there.
    late = [("thought", n * 10_000, f"a-1-{n}", "a place") for n in range(180)] + [("moved", n * 10_000 + 14_000, f"a-1-{n}-0", n * 10_000 + 2_000) for n in range(180)]
    assert window(late, 0, hour)[0]["in a round"] == 179
    # Many places, none by its own move, is no circle; and a window without any move says nothing.
    many = day(["a place"] * 180, False, 20_000)
    got = window(many + other, 0, hour)[0]
    assert (got['"a place", second half, an hour'], got["of these of its own making"], got["it doesn't go round"]) == (180, 0, "HELD"), got
    assert "no move" in window(many + [("moved", 2 * hour, "d-1", 2 * hour)], 0, hour)[0]["it doesn't go round"]
    # By "looked", 17 s behind each move.
    looks = [("thought", n * 20_000, f"a-1-{n}", "looked") for n in range(180)] + [("moved", n * 20_000 + 3_000, f"a-1-{n}-0", n * 20_000 + 2_000) for n in range(180)]
    assert window(looks, 0, hour)[0]["it doesn't go round"] == "MISSED"
    # As the record has it: a circle in which each move is cut by the next one's. One that was cut before it began has turned nothing.
    for took_ms, says in ((9_000, "MISSED"), (0, "HELD")):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as made:
            for n in range(250):
                at_ms = n * 14_000
                print(json.dumps({"by": "stream", "what": "asked", "id": f"a-1-{n}", "at_ms": at_ms, "facts": {"round": 1, "new": "a place"}}), file=made)
                print(json.dumps({"by": "act", "what": "did", "id": f"a-1-{n}-0", "at_ms": at_ms + 13_000, "facts": {"who": "body", "ask": f"a-1-{n}-0", "outcome": "cut", "took_ms": took_ms}}), file=made)
            print(json.dumps({"by": "act", "what": "did", "id": "d-1", "at_ms": 5_000, "facts": {"who": "body", "ask": "d-1", "outcome": "did", "took_ms": 900}}), file=made)
            made.flush()
            assert window(list(rows([made.name])), 0, hour)[0]["it doesn't go round"] == says, says
    for news, says in ((calm[:9], "under"), (calm[:59] + [None], "reason"), (calm[:21], "half")):
        assert says in window(day(news, False, 60_000), 0, hour)[0]["it doesn't go round"]
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if "--" not in argv or argv.index("--") in (0, len(argv) - 1):
        raise SystemExit(__doc__)
    cut = argv.index("--")
    day = list(rows(argv[cut + 1:]))
    if not any(kind == "thought" for kind, *_ in day):
        raise SystemExit("no thought found in these files")
    if not any(kind == "moved" for kind, *_ in day):
        raise SystemExit("no move of the body in these files: a round can't be seen")
    table = []
    for given in argv[:cut]:
        name, span = given.split("=")
        span, _, date = span.partition("@")
        date = date or datetime.datetime.fromtimestamp(max(ms for _, ms, *_ in day) / 1000, ZONE).strftime("%Y-%m-%d")
        start, end = (datetime.datetime.fromisoformat(f"{date}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000 for clock in span.split("-"))
        table.append((name, *window(day, start, end)))
    print("| | " + " | ".join(name for name, *_ in table) + " |\n|---|" + "---:|" * len(table))
    for label in table[0][1]:
        print(f"| {label} | " + " | ".join(str(got[label]) for _, got, *_ in table) + " |")
    for reason, _ in sum((why for *_, why, _ in table), collections.Counter()).most_common():
        print(f"| *by* {reason} | " + " | ".join(str(why[reason]) for *_, why, _ in table) + " |")
    for name, _, _, longest in table:
        for one in longest:
            at = [datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M:%S") for ms in (one[0][0], one[-1][0])]
            print(f"- {name}: {len(one)} in a row, {at[0]} to {at[1]}: " + ", ".join(f"{new} {n}" for new, n in collections.Counter(new for *_, new in one).most_common()))


main(sys.argv[1:])
