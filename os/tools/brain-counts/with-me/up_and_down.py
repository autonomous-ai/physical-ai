"""Row 3, "it is calm": each time it gets up from its fold and lies down again, two moves of some 12 cm. What lifted it, was anybody there, how long did it stand, and who laid it down?
No model; no word anybody said; no clock time, no name but the lamp's own moves'.
topics: world/state act/request call/verdict

    up_and_down.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...
    up_and_down.py --test

*Up* is `world/state`'s `self.posture.stand` going from `folded` to `rising` or `standing`, *down* its next `folding` or `folded`. For each, what had been told in the `BEFORE` s before, the first of these that fits:
- up: **a line taken for the lamp's** (`call/verdict`, open) · **an idea of its own**, by whom, an act, a move or a `stand` it chose (`act/request` without `asked_by`) · **somebody asked for it** (`asked_by`) · **nobody asked**: the body by itself, a hand, a tap
- down: **asked to fold**, by whom · **nobody asked**: the body by its own clock, its load, a hand, or `pai-act` while the mind can't think
*Somebody there*: a face in view or `here.someone` as it got up.
**No bar.** Row 3's is by `calm.py`, whose row "it lies folded, or gets up" has these moves; this says whose they are, and so where to look. Under ten times up nothing is said of shares.
**What it can't say:** whether getting up was right. For somebody who has just come it is."""
import argparse
import bisect
import collections
import datetime
import pathlib
import statistics
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

WORLD, ASK, VERDICT = "world/state", "act/request", "call/verdict"
BEFORE = 10_000
LINE, NOBODY = "a line taken for the lamp's", "nobody asked: the body by itself"


def times(rows):
    """[{lifted, there, up, down, laid}] in order; `down` is None where the record ends before"""
    lines, asks, out, stand = [], [], [], None
    for at, topic, body in rows:
        if topic == VERDICT and (body.get("called") or {}).get("open"):
            lines.append(at)
        elif topic == ASK and (body.get("action") or {}).get("kind") in ("act", "body", "skill"):
            asks.append((at, body))
        elif topic == WORLD:
            now = ((body.get("self") or {}).get("posture") or {}).get("stand")
            if stand == "folded" and now in ("rising", "standing"):
                out.append({"lifted": lifted(at, lines, asks), "there": (body.get("people_in_view") or 0) > 0 or (body.get("here") or {}).get("someone") is True, "up": at, "down": None, "laid": None})
            elif out and out[-1]["down"] is None and now in ("folding", "folded"):
                out[-1].update(down=at, laid=laid(at, asks))
            stand = now or stand
    return out


def near(at, asks, folds):
    """The asks of the last seconds for the fold, or for all else, the newest first; a look moves no arm up."""
    begin = bisect.bisect_left(asks, at - BEFORE, key=lambda one: one[0]) if sys.version_info >= (3, 10) else next((n for n, one in enumerate(asks) if one[0] >= at - BEFORE), len(asks))
    is_fold = lambda body: (body["action"].get("what") or "").strip() == "fold"  # noqa: E731
    return [body for _, body in reversed(asks[begin:]) if is_fold(body) == folds]


def lifted(at, lines, asks):
    if lines and at - lines[-1] <= BEFORE:
        return LINE
    for body in near(at, asks, False):
        if body.get("asked_by"):
            return "somebody asked for it"
        what = "a stand it chose" if (body["action"].get("what") or "").strip() == "stand" else {"act": "an act", "body": "a move or a look", "skill": "a skill"}[body["action"]["kind"]]
        return f"an idea of its own, {what}, by {body.get('from')}"
    return NOBODY


def laid(at, asks):
    for body in near(at, asks, True):
        return "somebody asked it to" if body.get("asked_by") else f"asked by {body.get('from')}"
    return NOBODY


def tell(found, hours):
    over = [one for one in found if one["down"] is not None]
    print(f"up {len(found)} times in {hours:.1f} h, so {len(found) + len(over)} large moves, {(len(found) + len(over)) / hours:.0f} an hour" + ("" if len(found) == len(over) else "; the last one still stood at the end") + "\n")
    print("| lifted by | somebody there | times | it stood, s, the middle · the longest | laid down by |\n|---|---|---:|---:|---|")
    groups = collections.defaultdict(list)
    for one in found:
        groups[one["lifted"], one["there"]].append(one)
    for (name, there), its in sorted(groups.items(), key=lambda item: -len(item[1])):
        stood = [(one["down"] - one["up"]) / 1000 for one in its if one["down"] is not None]
        who = collections.Counter(one["laid"] for one in its if one["laid"])
        print(f"| {name} | {'yes' if there else 'no'} | {len(its)} | " + (f"{statistics.median(stood):.0f} · {max(stood):.0f}" if stood else "–") + " | " + (" · ".join(f"{name} {n}" for name, n in who.most_common()) or "–") + " |")
    if len(found) < 10:
        print("\n*Fewer than ten: these times and no rate.*")


def test():
    say = lambda at, stand, **more: (at * 1000, WORLD, {"self": {"posture": {"stand": stand}}, **more})  # noqa: E731
    ask = lambda at, kind, what, by, **more: (at * 1000, ASK, {"from": by, "action": {"kind": kind, "what": what}, **more})  # noqa: E731

    def one(*rows, there=0):
        own = [say(t, "folded" if t < 100 else "rising" if t < 104 else "standing" if t < 160 else "folding" if t < 164 else "folded", people_in_view=there) for t in range(200)]
        return times(sorted([*own, *rows], key=lambda row: row[0]))[0]
    plain = one()
    assert (plain["lifted"], plain["laid"], plain["there"], plain["down"] - plain["up"]) == (NOBODY, NOBODY, False, 60_000)
    own = one(ask(97, "act", "stretching", "thought"), ask(158, "body", "fold", "thought"), there=1)
    assert (own["lifted"], own["laid"], own["there"]) == ("an idea of its own, an act, by thought", "asked by thought", True)
    assert one(ask(97, "body", "stand", "thought"))["lifted"] == "an idea of its own, a stand it chose, by thought"
    theirs = one(ask(97, "act", "nod", "talk", asked_by="l-1"), ask(158, "body", "fold", "talk", asked_by="l-2"))
    assert (theirs["lifted"], theirs["laid"]) == ("somebody asked for it", "somebody asked it to")
    # A line goes first, and what lies longer back says nothing. A fold asked for just before lifts nothing.
    assert one(ask(97, "act", "nod", "thought"), (95_000, VERDICT, {"called": {"open": True}}))["lifted"] == LINE
    assert one((95_000, VERDICT, {"called": {"open": False}}))["lifted"] == one(ask(80, "act", "nod", "thought"))["lifted"] == one(ask(97, "body", "fold", "thought"))["lifted"] == NOBODY
    # Down and up again before it lay is no getting up; one that still stands at the end is told so.
    assert times([say(1, "standing"), say(2, "folding"), say(3, "rising")]) == [] and times([say(1, "folded"), say(2, "rising")])[0]["down"] is None
    tell([own, plain, *times([say(1, "folded"), say(2, "rising")])], 1.0)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    for name in ("--day", "--to"):
        given.add_argument(name)
    given.add_argument("--from", dest="begin")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ot.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    until += 86_400_000 * (until < since)
    slim = lambda topic, body: {"self": {"posture": (body.get("self") or {}).get("posture")}, "here": {"someone": (body.get("here") or {}).get("someone")}, "people_in_view": body.get("people_in_view")} if topic == WORLD else body  # noqa: E731
    rows = ot.need(sorted(((one[0], one[1], slim(one[1], one[2])) for name in given.files for one in ot.messages(name, (WORLD, ASK, VERDICT)) if one[1] in (WORLD, ASK, VERDICT) and since <= one[0] <= until), key=lambda one: one[0]), WORLD, ASK, VERDICT)
    tell(times(rows), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
