"""The look: 206 an hour among people, 114 of them "changed: no" (the PM on #13331, 31 December). What did the lamp know as it asked, without any picture, by which it could have told these from the others?
No model, no picture; no word a look wrote is printed.
topics: world/state

    looks_without_news.py --day YYYY-MM-DD --from HH:MM --to HH:MM RECORD BUS...
    looks_without_news.py --test

RECORD: the folder of the thinking's day.*.jsonl; BUS: `world/state` of that stretch. Only looks over two pictures: a place it had seen before, and not one for a face that had turned to it.
**What a look brought:** `thing` (something is new, gone, moved or changed), `who` (somebody came or left), or only `doing` (what somebody does now); none of the three with "changed: no". Thing and who begin a thought, so those are what mustn't be lost.
**What it knew,** each by the world's word as it asked: who was there · whether anybody had spoken in the ten seconds before · whether its own light moved · whether it had moved itself since the older picture · how long ago it last looked there · how many "no" in a row that place had had.
The last table puts them together: what would be spared if looks of that kind weren't asked, and what would be lost with it. **A kind is worth a mend only if it loses nothing over two hours at least; what it finds in one hour is a hint.**"""
import argparse
import base64
import bisect
import collections
import datetime
import itertools
import json
import pathlib
import subprocess
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parent.parent / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402
from came_by_the_look import who  # noqa: E402
from head_to_whats_new import field  # noqa: E402

WORLD, HEARD, FEW = "world/state", 10_000, 20
NOTHING = ("", "no", "none", "nothing", "nobody")


def brought(text):
    """'no', 'thing', 'who', 'doing', or None for an answer that says neither yes nor no"""
    changed = field(text, "changed").lower().strip("*\"' .")
    if changed.startswith("no"):
        return "no"
    if not changed.startswith("yes"):
        return None
    if field(text, "thing").lower().strip("*\"' .") not in NOTHING:
        return "thing"
    return "who" if who(text) else "doing"


def looks(rows, since, until):
    """[(asked at in ms, the older picture's and the newest's time on the lamp's clock, what it brought)]"""
    asked, out = {}, []
    for row in rows:
        name, facts = row.get("id") or "", row.get("facts") or {}
        if row.get("by") != "stream" or not name.endswith("-look"):
            continue
        if row.get("what") == "asked" and facts.get("round") == 1:
            asked[name] = (row["at_ms"], facts.get("pictures") or [], facts.get("new"))
        elif row.get("what") == "answered" and facts.get("ended") == "whole" and name in asked:
            at, pictures, new = asked.pop(name)
            what = brought(with_me.of(row, "words", "text"))
            if since <= at < until and len(pictures) == 2 and new != "turned" and what:
                out.append((at, *pictures, what))
    return sorted(out)


def knew(world, older_us):
    here, me = world.get("here") or {}, world.get("self") or {}
    in_view = world.get("people_in_view") or 0
    light, spoke = me.get("light") or {}, with_me.of(world, "heard", "spoke_ms_ago")
    # Its body sits still since then; none where it moves just now. The place is the same, but it may stand a little otherwise.
    still = with_me.of(world, "signals", "sits_since_us")
    moved = still is None or still > older_us
    return {"there": "a face in view" if in_view else "somebody, no face" if here.get("someone") else "nobody", "heard": "a voice within 10 s" if spoke is not None and spoke < HEARD else "no voice",
            "light": "its own light moves" if light.get("pattern") or with_me.of(me, "mood", "felt") else "its light is still", "moved": "it had moved" if moved else "it had not moved"}


def told(looked, worlds):
    """Each look with what the lamp knew, or None where the world said nothing just then"""
    times, out, runs = [at for at, _ in worlds], [], collections.Counter()
    for at, older, newest, what in looked:
        n = bisect.bisect_right(times, at) - 1
        # The older picture is that of the look before, or of one further back if "no" came in between: then its time stays, and so the place.
        ago, row = newest - older, runs[older]
        if what == "no":
            runs[older] += 1
        if n < 0 or at - times[n] > 5_000:
            out.append((None, what))
            continue
        out.append(({**knew(worlds[n][1], older), "ago": "within 15 s" if ago < 15e6 else "within a minute" if ago < 60e6 else "longer ago", "run": "the last one said no" if row else "the first there"}, what))
    return out


NAMES = {"there": "who was there", "heard": "heard", "light": "its own light", "moved": "itself", "ago": "the older picture is from", "run": "at that place"}


def show(rows, hours):
    known = [one for one in rows if one[0]]
    sums = collections.Counter(what for _, what in rows)
    out = [f"{len(rows)} looks over two pictures, {len(rows) / hours:.0f} an hour: \"changed: no\" {sums['no']}, a thing {sums['thing']}, somebody came or left {sums['who']}, only what they do {sums['doing']}. The world's word is missing for {len(rows) - len(known)}.",
           "", "| it knew | | looks | \"no\" | thing | who | only doing |", "|---|---|---:|---:|---:|---:|---:|"]
    for key, name in NAMES.items():
        for value in sorted({one[key] for one, _ in known}):
            of = collections.Counter(what for one, what in known if one[key] == value)
            out.append(f"| {name} | {value} | {sum(of.values())} | {of['no']} | {of['thing']} | {of['who']} | {of['doing']} |")
    kinds = {}
    for many in (1, 2, 3):
        for keys in itertools.combinations(NAMES, many):
            for value in {tuple(one[key] for key in keys) for one, _ in known}:
                of = collections.Counter(what for one, what in known if tuple(one[key] for key in keys) == value)
                if of["no"] + of["doing"] >= FEW and not of["thing"] + of["who"]:
                    kinds[keys, value] = of
    # Of kinds within one another the widest alone.
    wide = [one for one in kinds if not any(other != one and set(zip(*other)) < set(zip(*one)) for other in kinds)]
    out += ["", f"kinds of {FEW} looks and more that brought neither a thing nor anybody:"]
    for keys, value in sorted(wide, key=lambda one: -sum(kinds[one].values())):
        of = kinds[keys, value]
        out.append(f"- {' · '.join(value)}: {sum(of.values())}, {sum(of.values()) / hours:.0f} an hour ({of['no']} \"no\", {of['doing']} only doing)")
    return "\n".join(out + ([] if wide else ["- none"]))


def test():
    assert [brought(text) for text in ("changed: no\nnext: x", "changed: yes\nthing: new, a cup\nwho: no", "changed: yes\nthing: no\nwho: came, one", "changed: yes\nthing: no\nwho: no\ndoing: they type", "seen: a desk")] == ["no", "thing", "who", "doing", None]
    S = 1_000_000

    def row(n, older, text, new="another"):
        return [{"by": "stream", "what": "asked", "id": f"r-{n}-look", "at_ms": n * 1000, "facts": {"round": 1, "pictures": [older * S, n * S], "new": new}},
                {"by": "stream", "what": "answered", "id": f"r-{n}-look", "at_ms": n * 1000 + 900, "facts": {"ended": "whole"}, "words": {"text": text}}]
    rows = [one for n in range(10, 40) for one in row(n, 5, "changed: no")] + row(50, 5, "changed: yes\nthing: new, a cup") + row(60, 50, "changed: no", "turned")
    looked = looks(rows, 0, 10**9)
    assert len(looked) == 31 and looked[-1][3] == "thing"
    quiet = {"people_in_view": 0, "here": {"someone": False}, "signals": {"sits_since_us": 6 * S}}
    busy = {"people_in_view": 1, "heard": {"spoke_ms_ago": 100}, "self": {"light": {"pattern": "breathe"}}}
    found = told(looked, [(n * 1000, quiet if n < 45 else busy) for n in range(0, 55)])
    assert found[0][0] == {"there": "nobody", "heard": "no voice", "light": "its light is still", "moved": "it had moved", "ago": "within 15 s", "run": "the first there"} and found[1][0]["run"] == "the last one said no"
    assert found[-1][0]["there"] == "a face in view" and found[-1][0]["light"] == "its own light moves"
    said = show(found, 1)
    for line in ("31 looks over two pictures, 31 an hour: \"changed: no\" 30, a thing 1", "| who was there | nobody | 30 | 30 | 0 | 0 | 0 |", "| heard | a voice within 10 s | 1 | 0 | 1 | 0 | 0 |", "- nobody: 30, 30 an hour (30 \"no\", 0 only doing)"):
        assert line in said, (line, said)
    assert told(looked[:1], []) == [(None, "no")]
    # As it is called: a record and a bus on the disk (tests-9674).
    at = datetime.datetime(2026, 12, 31, 9, 45, tzinfo=with_me.ZONE).timestamp() * 1000
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps({**one, "at_ms": one["at_ms"] + at}) for one in rows), encoding="utf-8")
        bus = pathlib.Path(folder, "bus.jsonl")
        body = base64.b64encode(json.dumps(quiet).encode()).decode()
        bus.write_text("\n".join(json.dumps({"header": {"topic": WORLD, "at_us": n, "at_unix_ms": int(at) + n * 1000}, "payload_b64": body}) for n in range(0, 55)), encoding="utf-8")
        ran = subprocess.run([sys.executable, "-B", __file__, "--day", "2026-12-31", "--from", "09:45", "--to", "10:45", folder, str(bus)], capture_output=True, text=True, check=False)
        assert "31 looks over two pictures" in ran.stdout and "| who was there | nobody | 31 |" in ran.stdout, ran
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("bus", nargs="*")
    for name in ("--day", "--to"):
        given.add_argument(name)
    given.add_argument("--from", dest="begin")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    worlds = sorted(((one[0], one[2]) for name in given.bus for one in ot.messages(name, (WORLD,)) if one[1] == WORLD and since - 5_000 <= one[0] <= until), key=lambda one: one[0])
    if not worlds:
        sys.exit("**No world/state in that time: nothing can be said.**")
    looked = looks(with_me.rows(given.record), since, until)
    if not looked:
        sys.exit("**This record has no look over two pictures in that time.**")
    print(show(told(looked, worlds), (until - since) / 3_600_000))


if __name__ == "__main__":
    main()
