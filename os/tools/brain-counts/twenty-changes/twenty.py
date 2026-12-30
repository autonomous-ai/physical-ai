#!/usr/bin/env python3
"""Does the thinking still notice what changes, and does it rest while nothing does? Twenty changes that somebody makes before a lamp, and twenty still minutes (`sheet.json`), so that what is true is known. For "ask only when something has
changed" (the product owner, 30 Dec, #13196, 8211017176): run it on today's build and on the new one, and lay the two beside each other. From the bus's record; no model, nothing written, kinds and seconds alone.

    python3 -B twenty.py --taps TAPS [--ahead MS] [--only-new] FILE...
    python3 -B twenty.py --test

FILE: the recording, packed or not, with `thought/step`, `act/progress`, `hearing/line` and `ears/sudden`. TAPS: a line for each step of the sheet, {"id", "shown", "done"}, in milliseconds: when it stood on the screen, and the tap once the thing
was done. For the still ones `done` is their end. `--ahead`: how far that clock is ahead of the record's (the list's `run.json`).

**Who taps:** best somebody out of the lamp's sight, who also stands at the switch. A tap that the lamp sees is a change itself, and a build that notices nothing but the hand at the phone would know all twenty (Look-up, 8211202914).
So six steps more say "do nothing", with a tap like any other: where three or more of them are followed by a thought that a change began, a thought behind a tap proves nothing, and there is no verdict.
**`--only-new`, for a build in which no clock begins a thought** (`881e224dea` and after): what began by a new picture or fact still says `cause: clock` there, so each thought counts as begun by something new. Without it the taps at nothing are blind.

**A change is known** once a thought begins that can know how it ended, within 20 s and before the next step is shown; the same for both builds, whatever began the thought:
- a thing to see (`comes`, `goes`, `cup`, `light`): it begins after the tap, with a picture taken after the tap too. A thought about the hand that is still moving isn't one: a build that thinks at the movement and then lets the picture rest never sees
  the cup that stands there
- a line, a knock: it begins after the ear has told it (`hearing/line` with words, `ears/sudden`), and the seconds count from there. What the ear never told isn't the thinking's to know: it stands apart and isn't counted

**A second one sits down beside the first and leaves again** (`joins`, `leaves`, three times each, behind the still minutes): told by itself, in none of the bars, with no verdict. From the second head of 30 December on no face begins a thought by itself, and one
who joins another may be noticed ten to thirty seconds later (8213917259), so these have 40 s and the page waits `wait_s` behind each.
Beside them sits the first, who stirs, and that begins thoughts too: a lamp that never notices the second one came out as "3 of 3" (Look-up, 8214514843). So they are held against **the ten minutes in which the first one sits there alone and reads:**
how often would a thought have come as soon as that behind any moment of those? If as many as were known would come by that more than once in twenty times, the row says nothing; without those minutes it says nothing either.

**Bars, from before any run:**
- *nothing lost:* 19 of the 20 known
- *no later:* the middle and the nine in ten of the seconds from the tap to that thought, each at most a second over today's build
- *it rests:* ten minutes with nobody there and nothing going on: two thoughts at most. The first 20 s aren't counted, somebody has just left
- *somebody reads:* shown, without a bar. A page turned is a change
A step without a tap isn't counted, and under 16 counted, or five with nothing done, there is no verdict on the first two: with nobody at the switch the four of the light are left out."""
import argparse
import base64
import gzip
import json
import math
import pathlib
import statistics
import sys
import tempfile

STEP, ACT, LINE, SUDDEN = "thought/step", "act/progress", "hearing/line", "ears/sudden"
TOPICS = (STEP, ACT, LINE, SUDDEN)
SEEN = {"comes", "goes", "cup", "light"}
BESIDE, BESIDE_MS = {"joins", "leaves"}, 40_000
WITHIN_MS, SETTLES_MS, TOLD_MS, LEAST, KNOWN, RESTS, BY_THE_TAP = 20_000, 20_000, 5_000, 16, 0.95, 2, 3
SHEET = json.loads((pathlib.Path(__file__).resolve().parent / "sheet.json").read_text(encoding="utf-8"))


def rows(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        for text in lines:
            if not any(topic in text for topic in TOPICS):
                continue
            try:
                one = json.loads(text)
                if "payload_b64" in one:
                    one = {"at": one["header"]["at_unix_ms"], "t": one["header"]["topic"], "b": json.loads(base64.b64decode(one["payload_b64"]))}
                if one["t"] in TOPICS and (one["b"].get("at_us") or one["t"] in (LINE, SUDDEN)):
                    yield one["at"], one["t"], one["b"]
            except (ValueError, KeyError, TypeError, AttributeError):
                continue


def thoughts(found):
    """[(ms it began, ms its picture was taken or None, its cause)], on the record's clock. A step is told as it ends, so only its own stamp says when it began."""
    ahead = min((at * 1000 - body["at_us"] for at, topic, body in found if topic in (STEP, ACT)), default=0)
    return sorted((((body["at_us"] + ahead) / 1000, (body["seen_at_us"] + ahead) / 1000 if body.get("seen_at_us") else None, body["cause"]) for _, topic, body in found if topic == STEP), key=lambda one: one[0])


def ear_told(found):
    """{"line" or "sound": [ms the ear told of one]}: lines with words that somebody said, and sudden sounds."""
    return {"line": [at for at, topic, body in found if topic == LINE and body.get("final") and body.get("words") and (body.get("called") or {}).get("why") != "typed"], "sound": [at for at, topic, _ in found if topic == SUDDEN]}


def by_chance(steps, taps):
    """The seconds until a thought with a picture of its own came, or None within 40 s: from each second of the minutes in which somebody sat there alone."""
    tap = taps.get(next(one["id"] for one in SHEET if one["kind"] == "still, somebody reads"))
    if not tap or not tap.get("done"):
        return []
    each = range(int(tap["shown"] + SETTLES_MS), int(tap["done"] - BESIDE_MS), 1000)
    return [next(((at - since) / 1000 for at, seen, _ in steps if since <= at < since + BESIDE_MS and seen is not None and seen >= since), None) for since in each]


def says_nothing(its, chance):
    """Whether as many would be known as soon, more than once in twenty times, with nobody noticed at all."""
    when = [one for one in its if one is not None]
    if not when or not chance:
        return True
    share = sum(one is not None and one <= max(when) for one in chance) / len(chance)
    return sum(math.comb(len(its), n) * share**n * (1 - share) ** (len(its) - n) for n in range(len(when), len(its) + 1)) > 0.05


def judge(steps, told, taps, only_new=False):
    """({kind: [seconds until it was known, or None]}, {still kind: (thoughts, of them by the clock, minutes)}, (taps at nothing that a thought followed, of), {kind: how many the ear never told})."""
    changes, still, deaf, blank, shown = {}, {}, {}, [], sorted(tap["shown"] for tap in taps.values())
    for one in SHEET:
        tap, kind = taps.get(one["id"]), one["kind"]
        if not tap or not tap.get("done"):
            continue
        if "for_s" in one:
            begin = tap["shown"] + SETTLES_MS
            its = [cause for at, _, cause in steps if begin <= at < tap["done"]]
            still[kind] = (len(its), its.count("clock"), (tap["done"] - begin) / 60_000)
            continue
        since = tap["done"]
        behind = min((at for at in shown if at > since), default=math.inf)
        if kind in told:
            since = next((at for at in sorted(told[kind]) if tap["shown"] <= at < min(tap["done"] + TOLD_MS, behind)), None)
            if since is None:
                deaf[kind] = deaf.get(kind, 0) + 1
                continue
        until = min(since + (BESIDE_MS if kind in BESIDE else WITHIN_MS), behind)
        if kind == "nothing":
            blank.append(any(since <= at < until and (only_new or cause == "change") for at, _, cause in steps))
            continue
        knows = next((at for at, seen, _ in steps if since <= at < until and (kind not in SEEN | BESIDE or seen is not None and seen >= since)), None)
        changes.setdefault(kind, []).append(None if knows is None else (knows - since) / 1000)
    return changes, still, (sum(blank), len(blank)), deaf


def show(changes, still, blank, deaf, chance=()):
    every = [one for kind, its in changes.items() if kind not in BESIDE for one in its]
    known = sorted(one for one in every if one is not None)
    print("| what changed | known | seconds until then, middle | the longest |\n|---|---:|---:|---:|")
    for kind, its in sorted(changes.items(), key=lambda one: one[0] in BESIDE):
        when = [one for one in its if one is not None]
        name = f"*{kind}, beside somebody: in no bar*" if kind in BESIDE else kind
        if kind in BESIDE and says_nothing(its, chance):
            name += " **says nothing**"
        print(f"| {name} | {len(when)} of {len(its)} | {f'{statistics.median(when):.1f}' if when else '–'} | {f'{max(when):.1f}' if when else '–'} |")
    if BESIDE & set(changes):
        came = sorted(one for one in chance if one is not None)
        print(f"\nwith the first one there alone a thought came within {BESIDE_MS // 1000} s of {100 * len(came) // len(chance)} of 100 moments, the middle {statistics.median(came) if came else 0:.1f} s" if chance else "\nthe minutes with the first one there alone are missing: nothing to hold the second one against")
    for kind, many in deaf.items():
        print(f"\n{kind}: {many} more that the ear never told, not counted")
    print(f"\nnothing was done, and a thought that a change began followed the tap: {blank[0]} of {blank[1]}")
    lost = "no verdict, too few steps" if len(every) < LEAST or blank[1] < 5 else "no verdict, it thinks at the tap or at anything" if blank[0] >= BY_THE_TAP else "held" if len(known) >= math.floor(KNOWN * len(every)) else "missed"
    if known:
        print(f"\nall: {len(known)} of {len(every)}, middle {statistics.median(known):.1f} s, nine in ten within {known[math.ceil(0.9 * len(known)) - 1]:.1f} s")
    print(f"nothing lost: {lost}\n\n| nothing changed | minutes | thoughts | of them by the clock |\n|---|---:|---:|---:|")
    for kind, (many, clock, minutes) in still.items():
        print(f"| {kind} | {minutes:.1f} | {many} | {clock} |")
    nobody = still.get("still, nobody there")
    rests = "no verdict" if not nobody or nobody[2] < 9 else "held" if nobody[0] <= RESTS else "missed"
    print(f"it rests: {rests}")
    return lost, rests


def test():
    host = 1_700_000_000_000
    taps, at = {}, 100_000
    for one in SHEET:
        taps[one["id"]] = {"id": one["id"], "shown": at, "done": at + one.get("for_s", 6) * 1000}
        at = taps[one["id"]]["done"] + (0 if "for_s" in one else 1000 * one.get("wait_s", 24))
    end, kinds = at, {one["id"]: one["kind"] for one in SHEET}
    done = {name: tap["done"] for name, tap in taps.items() if kinds[name] in SEEN | {"line", "sound"}}
    # The ear tells of a knock and of a line a second before the tap.
    ear = {kind: [ms - 1_000 for name, ms in done.items() if kinds[name] == kind] for kind in ("line", "sound")}

    def made(steps, taps=taps, ear=ear, only_new=False):
        """`steps`: [(began, picture taken, cause)]; each is told 3 s after it began."""
        found = [(round(began) + 3_000, STEP, {"at_us": round(began * 1000) + host, "cause": cause, **({} if seen is None else {"seen_at_us": round(seen * 1000) + host})}) for began, seen, cause in steps]
        return judge(thoughts([*found, (50_000, ACT, {"at_us": 50_000_000 + host})]), ear, taps, only_new)
    good = [(ms + 1_000, ms + 700, "change") for ms in done.values()]
    assert show(*made([(ms, ms - 300, "clock") for ms in range(90_000, end, 5_500)])) == ("held", "missed")
    assert show(*made(good)) == ("held", "held")
    # Look-up's two: it notices the hand that goes to the phone and nothing else; it is deaf, and thinks as the arm goes up.
    tapped = [(tap["done"] + 400, tap["done"] + 300, "change") for name, tap in taps.items() if "for_s" not in next(one for one in SHEET if one["id"] == name)]
    assert show(*made(tapped)) == ("no verdict, it thinks at the tap or at anything", "held")
    arm = [(ms - 2_500, ms - 2_800, "change") if kinds[name] in ("line", "sound") else (ms + 1_000, ms + 700, "change") for name, ms in done.items()]
    assert show(*made(arm))[0] == "missed" and made(arm)[0]["line"] == made(arm)[0]["sound"] == [None] * 3
    # The same hand on a build without a clock, where a new picture says `clock`: seen with `--only-new` alone.
    says = [(at, seen, "clock") for at, seen, _ in tapped]
    assert made(says)[2] == (0, 6) and made(says, only_new=True)[2] == (6, 6) and show(*made(says, only_new=True))[0] == "no verdict, it thinks at the tap or at anything"
    # It thinks while the hand moves and never again; a picture from before the tap is enough for a line and not for a cup.
    assert all(made([(ms - 1_000, ms - 1_300, "change") for ms in done.values()])[0][kind] == [None] * many for kind, many in (("comes", 3), ("goes", 3), ("cup", 4), ("light", 4)))
    old = made([(ms + 100, ms - 500, "change") for ms in done.values()])[0]
    assert old["cup"] == [None] * 4 and old["line"] == old["sound"] == [1.1] * 3, old
    # What the ear never told is left out, what it told long after the tap as well.
    assert made(good, ear={"line": [], "sound": ear["sound"]})[3] == {"line": 3} and show(*made(good, ear={"line": [], "sound": ear["sound"]}))[0] == "held"
    assert made(good, ear={"line": [ms + 7_000 for ms in ear["line"]], "sound": []})[3] == {"line": 3, "sound": 3}
    assert show(*made(good[:-1]))[0] == "held" and show(*made(good[:-2]))[0] == "missed"
    without = lambda *names: {name: tap for name, tap in taps.items() if name not in names}
    assert show(*made(good, without("c04", "c06", "c13", "c15")))[0] == "held" and show(*made(good, without("c01", "c02", "c03", "c05", "c08")))[0] == show(*made(good, without("n1", "n2")))[0] == "no verdict, too few steps"
    # A second one: known within 40 s, and lost or not it moves no bar.
    second = [(tap["done"] + 30_000, tap["done"] + 29_000, "change") for name, tap in taps.items() if kinds[name] == "joins"]
    seen = made(good + second)
    assert seen[0]["joins"] == [30.0] * 3 and seen[0]["leaves"] == [None] * 3 and show(*seen) == show(*made(good)) == ("held", "held")
    # Look-up's: it thinks only when the first one stirs, every five to sixty seconds. Three of three, and it says nothing; in a room where next to nobody stirs the same three say something.
    begin, last = taps["s02"]["shown"], end + 60_000
    for apart in (5_000, 10_000, 20_000, 30_000):
        stirs = [(ms, ms - 200, "change") for ms in range(int(begin), int(last), apart)]
        its = made(stirs)[0]
        assert says_nothing(its["joins"], by_chance(stirs, taps)) and says_nothing(its["leaves"], by_chance(stirs, taps)), apart
    calm = [(begin + ms, begin + ms - 200, "change") for ms in (100_000, 400_000)] + second
    assert not says_nothing(made(calm)[0]["joins"], by_chance(calm, taps)) and says_nothing(made(calm)[0]["leaves"], by_chance(calm, taps))
    assert says_nothing([1.0] * 3, []) and by_chance(calm, without("s02")) == []
    assert show(*made(good + second), by_chance(good + second, taps)) == ("held", "held")
    assert "joins" not in made(good, without(*(name for name in taps if name[0] == "b")))[0]
    # Later than 20 s, or behind the next step, is none; three thoughts in the empty ten minutes are too many, one just after they left isn't one.
    assert made([(done["c01"] + 21_000, done["c01"] + 20_900, "change")])[0]["comes"] == [None] * 3
    empty = taps["s01"]["shown"]
    for more, want in (((5_000, 60_000, 90_000), "held"), ((30_000, 60_000, 90_000), "missed")):
        assert show(*made(good + [(empty + ms, empty + ms, "change") for ms in more]))[1] == want
    counted = list(kinds.values())
    assert {kind: counted.count(kind) for kind in set(counted)} == {"comes": 3, "goes": 3, "cup": 4, "light": 4, "sound": 3, "line": 3, "nothing": 6, "still, nobody there": 1, "still, somebody reads": 1, "joins": 3, "leaves": 3}
    with tempfile.TemporaryDirectory() as folder:
        body = {"at_us": 7, "cause": "change"}
        plain, packed = pathlib.Path(folder, "a"), pathlib.Path(folder, "b.gz")
        plain.write_text(json.dumps({"at": 1, "t": STEP, "b": body}) + "\nno json thought/step\n" + json.dumps({"header": {"at_unix_ms": 2, "topic": STEP}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}))
        with gzip.open(packed, "wt") as out:
            out.write(plain.read_text())
        assert list(rows(plain)) == list(rows(packed)) == [(1, STEP, body), (2, STEP, body)]
    heard = [(5, LINE, {"line": "l", "final": True, "words": "x"}), (6, LINE, {"line": "l", "words": "x"}), (7, LINE, {"line": "t", "final": True, "words": "x", "called": {"why": "typed"}}), (8, SUDDEN, {})]
    assert ear_told(heard) == {"line": [5], "sound": [8]}
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--taps")
    ask.add_argument("--ahead", type=int, default=0)
    ask.add_argument("--only-new", action="store_true")
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.taps or not asked.files:
        ask.error("--taps and at least one file")
    taps = {}
    for text in pathlib.Path(asked.taps).read_text(encoding="utf-8").splitlines():
        if text.strip():
            one = json.loads(text)
            taps[one["id"]] = {key: value - asked.ahead if key in ("shown", "done") and value else value for key, value in one.items()}
    found = [row for name in asked.files for row in rows(name)]
    steps = thoughts(found)
    show(*judge(steps, ear_told(found), taps, asked.only_new), by_chance(steps, taps))


if __name__ == "__main__":
    sys.exit(main())
