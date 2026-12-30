#!/usr/bin/env python3
"""Does the thinking still notice what changes, and does it rest while nothing does? Twenty changes that somebody makes before a lamp, and twenty still minutes (`sheet.json`), so that what is true is known. For "ask only when something has
changed" (the product owner, 30 Dec, #13196, 8211017176): run it on today's build and on the new one, and lay the two beside each other. From the bus's record; no model, nothing written, kinds and seconds alone.

    python3 -B twenty.py --taps TAPS [--ahead MS] FILE...
    python3 -B twenty.py --test

FILE: the recording, packed or not, with `thought/step` and `act/progress`. TAPS: a line for each step of the sheet, {"id", "shown", "done"}, in milliseconds: when it stood on the screen, and when they tapped, the thing being done. For the
still ones `done` is their end. `--ahead`: how far that clock is ahead of the record's (the list's `run.json`).

**A change is known** once a thought begins that can know how it ended: after the tap, and where it is a thing to see (`comes`, `goes`, `cup`, `light`) with a picture taken after the tap too. A thought about the hand that is still moving isn't
one: a build that thinks at the movement and then lets the picture rest never sees the cup that stands there.
A knock and a line are over before the tap: there a thought that a change began counts from 3 s before it, as none late. It has to begin before the next change is shown, and within 20 s. The same for both builds, whatever began the thought.

**Bars, from before any run:**
- *nothing lost:* 19 of the 20 known
- *no later:* the middle and the nine in ten of the seconds from the tap to that thought, each at most a second over today's build
- *it rests:* ten minutes with nobody there and nothing going on: two thoughts at most. The first 20 s aren't counted, somebody has just left
- *somebody reads:* shown, without a bar. A page turned is a change
A step without a tap isn't counted, and under 16 counted there is no verdict on the first two: with nobody at the switch the four of the light are left out."""
import argparse
import base64
import gzip
import json
import math
import pathlib
import statistics
import sys
import tempfile

STEP, ACT = "thought/step", "act/progress"
SEEN = {"comes", "goes", "cup", "light"}
WITHIN_MS, SETTLES_MS, BEFORE_MS, LEAST, KNOWN, RESTS = 20_000, 20_000, 3_000, 16, 0.95, 2
SHEET = json.loads((pathlib.Path(__file__).resolve().parent / "sheet.json").read_text(encoding="utf-8"))


def rows(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        for text in lines:
            if STEP not in text and ACT not in text:
                continue
            try:
                one = json.loads(text)
                if "payload_b64" in one:
                    one = {"at": one["header"]["at_unix_ms"], "t": one["header"]["topic"], "b": json.loads(base64.b64decode(one["payload_b64"]))}
                if one["t"] in (STEP, ACT) and one["b"].get("at_us"):
                    yield one["at"], one["t"], one["b"]
            except (ValueError, KeyError, TypeError, AttributeError):
                continue


def thoughts(found):
    """[(ms it began, ms its picture was taken or None, its cause)], on the record's clock. A step is told as it ends, so only its own stamp says when it began."""
    ahead = min((at * 1000 - body["at_us"] for at, _, body in found), default=0)
    return sorted((((body["at_us"] + ahead) / 1000, (body["seen_at_us"] + ahead) / 1000 if body.get("seen_at_us") else None, body["cause"]) for _, topic, body in found if topic == STEP), key=lambda one: one[0])


def judge(steps, taps):
    """({kind: [seconds until it was known, or None]}, {still kind: (thoughts, of them by the clock, minutes)})."""
    changes, still, shown = {}, {}, sorted(tap["shown"] for tap in taps.values())
    for one in SHEET:
        tap = taps.get(one["id"])
        if not tap or not tap.get("done"):
            continue
        if "for_s" in one:
            begin = tap["shown"] + SETTLES_MS
            its = [cause for at, _, cause in steps if begin <= at < tap["done"]]
            still[one["kind"]] = (len(its), its.count("clock"), (tap["done"] - begin) / 60_000)
            continue
        done = tap["done"]
        until = min([done + WITHIN_MS, *(at for at in shown if at > done)])
        if one["kind"] in SEEN:
            knows = next((at for at, seen, _ in steps if done <= at < until and seen is not None and seen >= done), None)
        else:
            early = max(tap["shown"], done - BEFORE_MS)
            knows = next((at for at, _, cause in steps if early <= at < until and (at >= done or cause == "change")), None)
        changes.setdefault(one["kind"], []).append(None if knows is None else max(0, knows - done) / 1000)
    return changes, still


def show(changes, still):
    every = [one for its in changes.values() for one in its]
    known = sorted(one for one in every if one is not None)
    print("| what changed | known | seconds until then, middle | the longest |\n|---|---:|---:|---:|")
    for kind, its in changes.items():
        when = [one for one in its if one is not None]
        print(f"| {kind} | {len(when)} of {len(its)} | {f'{statistics.median(when):.1f}' if when else '–'} | {f'{max(when):.1f}' if when else '–'} |")
    lost = "no verdict, too few steps with a tap" if len(every) < LEAST else "held" if len(known) >= math.floor(KNOWN * len(every)) else "missed"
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
        at = taps[one["id"]]["done"] + (0 if "for_s" in one else 24_000)
    end = at

    def made(steps):
        """`steps`: [(began, picture taken, cause)]; each is told 3 s after it began."""
        return thoughts([(round(began) + 3_000, STEP, {"at_us": round(began * 1000) + host, "cause": cause, **({} if seen is None else {"seen_at_us": round(seen * 1000) + host})}) for began, seen, cause in steps] + [(50_000, ACT, {"at_us": 50_000_000 + host})])
    done = {name: tap["done"] for name, tap in taps.items() if name[0] == "c"}
    clock = made([(ms, ms - 300, "clock") for ms in range(90_000, end, 5_500)])
    good = [(ms + 1_000, ms + 700, "change") for ms in done.values()]
    assert show(*judge(clock, taps)) == ("held", "missed")
    assert show(*judge(made(good), taps)) == ("held", "held")
    # It thinks while the hand moves and never again: each thing to see is lost. A knock and a line were over by then, and only what a change began is about them.
    for cause, want in (("change", 0), ("clock", None)):
        early = judge(made([(ms - 1_000, ms - 1_300, cause) for ms in done.values()]), taps)[0]
        assert all(one == (None if kind in SEEN else want) for kind, its in early.items() for one in its), early
    # A thought after the tap with a picture from before it: enough for a sound, not for a cup.
    old = judge(made([(ms + 100, ms - 500, "change") for ms in done.values()]), taps)[0]
    assert old["cup"] == [None] * 4 and None not in old["sound"] + old["line"], old
    assert show(*judge(made(good[:-1]), taps))[0] == "held" and show(*judge(made(good[:-2]), taps))[0] == "missed"
    assert show(*judge(made(good), {name: tap for name, tap in taps.items() if name not in ("c01", "c02", "c03", "c05", "c08")}))[0] == "no verdict, too few steps with a tap"
    assert show(*judge(made(good), {name: tap for name, tap in taps.items() if name not in ("c04", "c06", "c13", "c15")}))[0] == "held"
    # Later than 20 s, or behind the next change, is none; three thoughts in the empty ten minutes are too many, one just after they left isn't one.
    assert judge(made([(done["c01"] + 21_000, done["c01"] + 20_900, "change")]), taps)[0]["comes"] == [None] * 3
    empty = taps["s01"]["shown"]
    for more, want in (((5_000, 60_000, 90_000), "held"), ((30_000, 60_000, 90_000), "missed")):
        assert show(*judge(made(good + [(empty + ms, empty + ms, "change") for ms in more]), taps))[1] == want
    counted = [one["kind"] for one in SHEET]
    assert len(SHEET) == 22 and {kind: counted.count(kind) for kind in ("comes", "goes", "cup", "light", "sound", "line")} == {"comes": 3, "goes": 3, "cup": 4, "light": 4, "sound": 3, "line": 3}
    with tempfile.TemporaryDirectory() as folder:
        body = {"at_us": 7, "cause": "change"}
        plain, packed = pathlib.Path(folder, "a"), pathlib.Path(folder, "b.gz")
        plain.write_text(json.dumps({"at": 1, "t": STEP, "b": body}) + "\nno json thought/step\n" + json.dumps({"header": {"at_unix_ms": 2, "topic": STEP}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}))
        with gzip.open(packed, "wt") as out:
            out.write(plain.read_text())
        assert list(rows(plain)) == list(rows(packed)) == [(1, STEP, body), (2, STEP, body)]
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--taps")
    ask.add_argument("--ahead", type=int, default=0)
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
    show(*judge(thoughts([row for name in asked.files for row in rows(name)]), taps))


if __name__ == "__main__":
    sys.exit(main())
