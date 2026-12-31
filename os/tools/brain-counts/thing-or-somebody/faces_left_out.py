#!/usr/bin/env python3
"""A face is to be asked about only while it is turned to the lamp (`moves/face-at-a-turn`). Of the questions of a real hour that this leaves out: how many answers held a smile, a laugh or a look? The measure is the PM's (8247088539 on #13331): 0, and one is too many.

    python3 -B faces_left_out.py --day 2026-12-31 --from 13:30 --to 14:30 FOLDER --bus FILE...     FOLDER: the thinking's day.*.jsonl; bus: world/state
    python3 -B faces_left_out.py --test

Each question asked in that hour is laid beside `world/state`'s `people[]` as it stood then, by the new rule word for word: somebody near is turned `to` it, and that stands while the eyes can't tell, until all are `away`. One at a turn is always kept.
- **Lost:** an answer that says "smiles" or "laughs" where the answer before it, asked or left out, had neither. Whether it is meant for the lamp the answer says only by "at you", so all count, and those stand beside.
- **Only later:** the next question that is kept says it as well, within a minute. That is written beside it, and it still counts as lost.
- "Looks at you" in an answer that is left out never counted: the program wants the eyes to have seen the turn, then as now.
- What the record can't say: a moment in which `world/state` is missing for more than five seconds. Such a question is counted apart, and with one of them there is no 0.
It prints times and numbers and no word of an answer."""
import argparse, bisect, datetime, json, os, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import faces_on_the_lamp as faces  # noqa: E402
import real_talk  # noqa: E402
import them  # noqa: E402

GLAD, STALE_MS, LATER_MS = {"smiles", "laughs"}, 5_000, 60_000


def turned(worlds):
    """[(when, whether the rule has somebody turned to it)], one for each `world/state`."""
    out, so = [], False
    for at, view in sorted(worlds, key=lambda one: one[0]):
        people = view.get("people") or []
        so = so or any(one.get("near") is True and one.get("turned") == "to" for one in people)
        if all(one.get("turned") == "away" for one in people):
            so = False
        out.append((at, so))
    return out


def count(rows, worlds):
    """[{at, kept: True, False or None where nobody can say, has: the kinds or None}] of each question, oldest first."""
    stood = turned(worlds)
    times = [at for at, _ in stood]
    asked, out = {}, []
    for row in rows:
        if row.get("what") == "asked":
            n = bisect.bisect_right(times, row["at_ms"]) - 1
            kept = True if (row.get("facts") or {}).get("new") == "turned" else stood[n][1] if n >= 0 and row["at_ms"] - times[n] <= STALE_MS else None
            out.append({"at": row["at_ms"], "kept": kept, "has": None, "you": False})
            asked[row["id"]] = out[-1]
        elif row.get("what") == "answered" and row["id"] in asked:
            text = (row.get("words") or {}).get("text") or ""
            if (row.get("facts") or {}).get("ended") == "whole" and text.strip():
                asked[row["id"]].update(has=them.kinds(text), you="at you" in text.lower())
    return out


def lost(its):
    """[(when, whether it says "at you", in how many seconds a kept one says it too or None)]"""
    out, glad = [], False
    for n, one in enumerate(its):
        if one["has"] is None:
            continue
        now = bool(one["has"] & GLAD)
        if now and not glad and not one["kept"]:
            later = next((next_["at"] - one["at"] for next_ in its[n + 1:] if next_["kept"] and next_["has"] and next_["has"] & GLAD and next_["at"] - one["at"] <= LATER_MS), None)
            out.append((one["at"], one["you"], None if later is None else later / 1_000))
        glad = now
    return out


def show(its):
    left, unknown, gone = [one for one in its if one["kept"] is False], sum(one["kept"] is None for one in its), lost(its)
    print(f"| | |\n|---|---:|\n| asked | {len(its)} |\n| **left out by the rule** | **{len(left)}** |\n| still asked | {sum(one['kept'] is True for one in its)} |\n| nobody can say | {unknown} |\n| an answer that can't be read, or none, of those left out | {sum(one['has'] is None for one in left)} |\n| **a smile or a laugh that would be lost** | **{len(gone)}** |\n| of these \"at you\" | {sum(you for _, you, _ in gone)} |")
    for at, you, later in gone:
        print(f"- {datetime.datetime.fromtimestamp(at / 1_000, faces.ZONE):%H:%M:%S}{' · at you' if you else ''} · {'never' if later is None else f'{later:.0f} s later'}")
    said = "no verdict: nothing asked" if not its else "0 LOST" if not gone and not unknown else f"{len(gone)} LOST" if gone else "no verdict: the world is missing"
    print(f"\n**{said}**")
    return said


def test():
    def play(steps):
        """(second, how the one near is turned, asked at a turn?, the answer)"""
        rows, worlds = [], []
        for n, (at, to, new, text) in enumerate(steps):
            worlds.append((at * 1_000 - 100, {"people": [] if to == "nobody" else [{"near": True, "turned": to}]}))
            rows += [{"what": "asked", "id": f"r-{n}-face", "at_ms": at * 1_000, "facts": {"new": new}}, {"what": "answered", "id": f"r-{n}-face", "at_ms": at * 1_000 + 900, "facts": {"ended": "whole" if text else "failed"}, "words": {"text": text}}]
        return rows, worlds
    its = count(*play([(10, "to", "turned", "looks at you"), (20, None, "another", "smiles at you"), (30, "away", "another", "smiles (left)"), (40, "away", "another", "no"), (50, None, "another", "laughs"), (60, "to", "turned", "them: smiles at you"),
                       (70, "away", "another", None), (80, "nobody", "another", "no")]))
    assert [one["kept"] for one in its] == [True, True, False, False, False, True, False, False]
    # The smile of the 20th second goes on in the 30th, that is none lost; the laugh of the 50th is, and is seen ten seconds later.
    assert lost(its) == [(50_000, False, 10.0)] and show(its) == "1 LOST"
    assert show(count(*play([(10, "to", "turned", "smiles"), (20, "away", "another", "no")]))) == "0 LOST"
    rows, worlds = play([(10, "to", "another", "no"), (20, "to", "another", "no")])
    assert show(count(rows, worlds[:1])).startswith("no verdict") and show([]).startswith("no verdict")
    # Two there: one looks at it, the other has turned away.
    assert turned([(1, {"people": [{"near": True, "turned": "to"}, {"near": True, "turned": "away"}]}), (2, {"people": [{"near": True, "turned": "away"}, {"near": True}]}), (3, {"people": [{"near": True, "turned": "away"}] * 2})]) == [(1, True), (2, True), (3, False)]
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder) / "bus.jsonl"
        name.write_text("".join(json.dumps({"t": "world/state", "at": at, "b": body}) + "\n" for at, body in worlds), encoding="utf-8")
        assert read([str(name)]) == worlds
    print("\ntest: green")


def read(files):
    real_talk.WANTED = ("world/state",)
    # Only what is wanted of each: an hour of it is large.
    return [(at, {"people": [{key: one[key] for key in ("near", "turned") if key in one} for one in body.get("people") or []]}) for name in files for at, _, body in real_talk.rows(name)]


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--bus", nargs="+", default=[])
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=faces.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    worlds = read(given.bus)
    if not worlds:
        sys.exit("no world/state in " + " ".join(map(os.path.basename, given.bus)))
    show(count(faces.rows(given.folder, since, until), worlds))


if __name__ == "__main__":
    main()
