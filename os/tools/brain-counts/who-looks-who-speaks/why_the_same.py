#!/usr/bin/env python3
"""The small look was asked, and nothing had changed: what do those looks have in common that the lamp knew before it asked? In an hour among people 114 of 206 looks came to "changed: no" (the PM on #13331,
31 December). The lamp asks as soon as one cell of a place differs from the picture last asked of. Each fact here is one it has at that moment, without a model:

- **its own light** moves (`ring_moves.py`), or is another than as the older picture was taken
- **it moved itself** since the older picture: a move or a gesture of its own began or ended in between (`act/progress`)
- **the same are there:** by the numbers of the faces and by how many the world has in view, nobody came or went between the two pictures, and somebody is there
- **nobody was there** at either, nor in between
- **how old** the older picture is

For each fact, and for each set of them together: how many looks said "no" and how many "yes". A fact that stands beside many a "no" and hardly a "yes" could spare its looks; what it would lose stands beside it.
From the day's record and the bus's `world/state` and `act/progress`. No model is asked, no picture needed. Prints counts: no word, name, place or time of day.

    python3 -B -I why_the_same.py --day-record FOLDER [--from "YYYY-MM-DD HH:MM"] [--to "YYYY-MM-DD HH:MM"] FILE...     FOLDER: `day.*.jsonl`, FILE: the bus's, each packed or not
    python3 -B -I why_the_same.py --test

**Read so, set before any run:** a fact is worth a second look if it has 30 of 100 of the "no" and at most 1 of 20 of the "yes". None does: then the lamp's own facts don't part them, and only the picture can.
*What it can't tell:* where in the picture the change is; what a "yes" was worth; whether a "no" was right."""
import argparse, base64, bisect, collections, datetime, json, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import re  # noqa: E402

from ring_moves import WORLD, ZONE, why_it_moves  # noqa: E402
from three_models import opened  # noqa: E402

ACTS, STANDS_MS = "act/progress", 5_000
CHANGED = re.compile(r"^\W*changed\W*:\W*(yes|no)\b", re.I | re.M)
AGES = ((15, "under 15 s"), (60, "15 to 60 s"), (float("inf"), "a minute and more"))


def looks(folder):
    """[(ms asked, seconds between its two pictures, whether something had changed)] and how many were asked without an answer to that."""
    asked, out = {}, []
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        with opened(path) as lines:
            try:
                for line in lines:
                    if '-look"' not in line:
                        continue
                    try:
                        row = json.loads(line)
                    except ValueError:
                        continue
                    name, facts = str(row.get("id") or ""), row.get("facts") or {}
                    if not name.endswith("-look"):
                        continue
                    pictures = facts.get("pictures") or []
                    if row.get("what") == "asked" and len(pictures) == 2:
                        asked.setdefault((row.get("by"), name), (row["at_ms"], (pictures[1] - pictures[0]) / 1e6))
                    elif row.get("what") == "answered" and asked.get((row.get("by"), name)):
                        found = CHANGED.search((row.get("words") or {}).get("text") or "")
                        if found:
                            out.append((*asked[row.get("by"), name], found[1].lower() == "yes"))
                        asked[row.get("by"), name] = None
            except (EOFError, OSError):
                continue
    return sorted(out), sum(one is not None for one in asked.values())


def rows_of(name):
    with opened(name) as lines:
        try:
            for line in lines:
                if WORLD not in line and ACTS not in line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                head = row.get("header") or {}
                try:
                    body = json.loads(base64.b64decode(row["payload_b64"])) if "payload_b64" in row else row.get("b")
                except ValueError:
                    continue
                topic, at = head.get("topic") or row.get("t"), head.get("at_unix_ms") or row.get("at")
                if topic in (WORLD, ACTS) and isinstance(body, dict) and at:
                    yield at, topic, body
        except (EOFError, OSError):
            return


def told(rows):
    """What the world said, [(ms, who by their numbers, how many in view, whether somebody is here, the light, whether it moves)], and when the lamp's own moves began or ended."""
    world, moves = [], []
    for ms, topic, body in rows:
        if topic == ACTS:
            if body.get("kind") in ("move", "gesture", "act", "body", "posture") and body.get("status") in ("started", "done", "stopped"):
                moves.append(ms)
            continue
        lamp, people = body.get("self") or {}, body.get("people") or []
        light, sign = lamp.get("light") or {}, lamp.get("sign") or {}
        who = frozenset(str((one.get("face") or {}).get("n")) for one in people)
        world.append((ms, who, len(people), bool((body.get("here") or {}).get("someone") or people or body.get("people_in_view")),
                      (light.get("on"), light.get("colour"), light.get("level"), sign.get("what")), why_it_moves(lamp) not in (None, False)))
    return sorted(world, key=lambda one: one[0]), sorted(moves)


def facts(look, world, moves):
    """The facts of one look, or None where the world says nothing at one of its two pictures."""
    ms, age, _ = look
    times, before = [one[0] for one in world], ms - age * 1_000

    def at(when):
        n = bisect.bisect_right(times, when) - 1
        return world[n] if n >= 0 and when - times[n] <= STANDS_MS else None
    then, now = at(before), at(ms)
    if then is None or now is None:
        return None
    between = world[max(0, bisect.bisect_right(times, before) - 1):bisect.bisect_right(times, ms)]
    out = set()
    if now[5] or then[5] or now[4] != then[4]:
        out.add("its own light")
    if bisect.bisect_right(moves, ms) > bisect.bisect_left(moves, before):
        out.add("it moved itself")
    if then[2] and then[1:3] == now[1:3]:
        out.add("the same are there")
    if not any(one[3] for one in between):
        out.add("nobody was there")
    return out


def report(asked, world, moves, silent=0):
    each, sets, ages, blind = (collections.defaultdict(lambda: [0, 0]) for _ in range(3)), None, None, 0
    each, sets, ages = each
    for look in asked:
        ages[next(name for most, name in AGES if look[1] < most)][look[2]] += 1
        its = facts(look, world, moves)
        if its is None:
            blind += 1
            continue
        sets[" + ".join(sorted(its)) or "none of these"][look[2]] += 1
        for one in its:
            each[one][look[2]] += 1
    no, yes = sum(not one[2] for one in asked), sum(one[2] for one in asked)
    print(f"{len(asked)} looks answered: {no} \"no\", {yes} \"yes\" · {silent} without an answer to that · {blind} of which the world says too little\n")
    share = lambda n, of: f"{n} ({100 * n / of:.0f})" if of else "0"  # noqa: E731
    seen_no, seen_yes = sum(one[0] for one in sets.values()), sum(one[1] for one in sets.values())
    for title, table, of in (("known before it asked", each, (seen_no, seen_yes)), ("together", sets, (seen_no, seen_yes)), ("the older picture is", ages, (no, yes))):
        print(f"| {title} | \"no\", of 100 | \"yes\", of 100 |\n|---|---:|---:|")
        for name, (n, y) in sorted(table.items(), key=lambda one: -one[1][0]):
            print(f"| {name} | {share(n, of[0])} | {share(y, of[1])} |")
        print()
    good = [name for table in (each, sets) for name, (n, y) in table.items() if seen_no and n >= 0.3 * seen_no and y <= 0.05 * seen_yes]
    word = "no verdict: under thirty of either" if min(seen_no, seen_yes) < 30 else "worth a second look: " + "; ".join(good) if good else "none of its own facts parts them: only the picture can"
    print(f"**{word}**")
    return word


def test():
    import tempfile
    state = lambda people=(), level=2, mood=False: {"self": {"light": {"on": True, "level": level, "colour": "warm", "whose": "mood" if mood else "person"}}, "here": {"someone": bool(people)}, "people": [{"face": {"n": n}} for n in people]}  # noqa: E731
    # Forty looks with one who sits there all along say "no"; forty as somebody has come say "yes".
    rows = [(s * 1_000, WORLD, state((1,) if s < 400 else (1,) if s % 20 < 10 else (1, 2))) for s in range(800)]
    asked = [(s * 1_000 + 9_500, 9.0, False) for s in range(0, 390, 9)] + [(s * 1_000 + 12_000, 9.0, True) for s in range(400, 780, 9) if True]
    world, moves = told(rows)
    assert facts(asked[0], world, moves) == {"the same are there"}, facts(asked[0], world, moves)
    came = (412_000, 9.0, True)
    assert facts(came, world, moves) == set(), facts(came, world, moves)
    assert "the same are there" in report([one for one in asked if not one[2]] + [came] * 40, world, moves)
    assert "only the picture can" in report([one for one in asked if not one[2]] + [(ms, age, True) for ms, age, _ in asked[:40]], world, moves)
    assert "no verdict" in report(asked[:5], world, moves)
    # Its own light and its own move, each between the two pictures; nobody there; a world that is silent.
    world, moves = told([(s * 1_000, WORLD, state((), 2 if s < 50 else 4)) for s in range(100)] + [(70_000, ACTS, {"kind": "move", "status": "started"}), (71_000, ACTS, {"kind": "speech", "status": "started"})])
    assert facts((55_000, 9.0, False), world, moves) == {"its own light", "nobody was there"}
    assert facts((75_000, 9.0, False), world, moves) == {"it moved itself", "nobody was there"} and moves == [70_000]
    assert facts((90_000, 9.0, False), world, moves) == {"nobody was there"} and facts((300_000, 9.0, False), world, moves) is None
    with tempfile.TemporaryDirectory() as folder:
        row = lambda name, what, at, **more: json.dumps({"by": "stream", "id": name, "what": what, "at_ms": at, **more})  # noqa: E731
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join([
            row("a-look", "asked", 5_000, facts={"pictures": [1_000_000]}), row("a-look", "answered", 6_000, words={"text": "seen: a desk"}),
            row("b-look", "asked", 20_000, facts={"pictures": [1_000_000, 13_000_000]}), row("b-look", "answered", 21_000, words={"text": "changed: no\nthing:"}),
            row("c-look", "asked", 30_000, facts={"pictures": [1_000_000, 31_000_000]}), row("c-look", "answered", 31_000, words={"text": "**changed:** yes"}), row("d-look", "asked", 40_000, facts={"pictures": [1, 2]}), "{"]))
        assert looks(folder) == ([(20_000, 12.0, False), (30_000, 30.0, True)], 1), looks(folder)
        bus = pathlib.Path(folder) / "bus.jsonl"
        bus.write_text(json.dumps({"t": WORLD, "at": 1_000, "b": state((3,))}) + "\n" + json.dumps({"t": ACTS, "at": 2_000, "b": {"kind": "gesture", "status": "done"}}) + "\n"
                       + json.dumps({"header": {"topic": ACTS, "at_unix_ms": 3_000}, "payload_b64": base64.b64encode(b'{"kind": "move", "status": "done"}').decode()}) + "\n{")
        assert [one[:2] for one in rows_of(str(bus))] == [(1_000, WORLD), (2_000, ACTS), (3_000, ACTS)] and told(rows_of(str(bus)))[1] == [2_000, 3_000]
    print("test: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--day-record")
    ask.add_argument("--from", dest="begin")
    ask.add_argument("--to", dest="end")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("files", nargs="*")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not ask.files or not ask.day_record:
        raise SystemExit("which records?")
    at = lambda text, other: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000 if text else other  # noqa: E731
    begin, end = at(ask.begin, 0), at(ask.end, float("inf"))
    asked, silent = looks(ask.day_record)
    world, moves = told(row for name in ask.files for row in rows_of(name))
    if not world:
        raise SystemExit("no world/state in these files")
    report([one for one in asked if begin <= one[0] < end], world, moves, silent)


if __name__ == "__main__":
    main()
