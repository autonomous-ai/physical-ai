#!/usr/bin/env python3
"""Acts and moves told on the bus as played while no joint shows a move: which, how they ended, and what the bus says of why. No model is asked, nothing is written.

    python3 -B -I told_as_played.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE_OR_FOLDER...
    python3 -B -I told_as_played.py --test

FILE: as for `how_big.py`. It prints counts, times of day and the names of the lamp's own acts: no word, no id.

- **Told as played:** `act/progress` says of an act or a move that it began and that it was done or stopped. One that failed, or was let go before it began, says so itself and isn't counted.
- **No joint shows it:** from its beginning to a second after its end nothing goes on that `living-score/idle.py` takes for a move. *A move on purpose as small as the breath is among them,* so beside it stands
  how far the joint that turned farthest went.
- **Its pieces:** what an act drew is told by itself, with the act as its cause. How those ended is what the act rested on.
- **Just stood up:** within 30 s after `body/now` last said that it was rising. *That limit is only for this table.*

No bar: it's a list for whoever owns the program, and says nothing of whose fault it is."""
import argparse, collections, datetime, importlib.util, os, pathlib, sys  # noqa: E401

found = importlib.util.spec_from_file_location("where_it_looked", pathlib.Path(__file__).resolve().parent / "where_it_looked.py")
where_it_looked = importlib.util.module_from_spec(found)
found.loader.exec_module(where_it_looked)
how_big, restless, idle = where_it_looked.how_big, where_it_looked.restless, where_it_looked.idle
RISEN_S = 30


def ending(body):
    """How it ended, by the bus: status, why, by whom, and what of it wasn't done."""
    says = [body["status"], body.get("why") and f"why {body['why']}", body.get("by") and f"by {body['by']}"]
    undone = collections.Counter(one.get("why") or "no why" for one in body.get("undone") or [])
    return ", ".join([one for one in says if one] + [f"{n} steps undone: {why}" for why, n in sorted(undone.items())])


def told(rows):
    """Of one run of the lamp: how many were told as played, and those no joint shows: [(ms, name, how it ended, s it lasted, degrees, just stood up, how its pieces ended)]."""
    begun, ends, rising = {}, {}, []
    for at, topic, body in rows:
        if topic == how_big.BODY and body.get("stand_motion") == "rising":
            rising.append(at)
        elif topic == "act/progress" and body.get("kind") == "move":
            if body.get("status") == "started":
                begun.setdefault(body["id"], at)
            elif body.get("status") in ("done", "stopped", "failed"):
                ends.setdefault(body["id"], (at, body))
    pieces = collections.defaultdict(list)
    for name, (_, body) in ends.items():
        pieces[body.get("cause")].append((name, ending(body)))
    runs = idle.even(how_big.joints(rows))
    spans = [(start + a / idle.HZ, start + b / idle.HZ) for start, path in runs for a, b in idle.moves(path) if b > a]
    many, still = 0, []
    for name, (until, body) in ends.items():
        if body["status"] == "failed" or not body.get("began", True) or body.get("cause") in ends:      # a piece stands with its act
            continue
        since = begun.get(name, until - (body.get("took_ms") or 0))
        a, b = since / 1000, until / 1000 + how_big.AFTER_S
        path = next((path[max(round((a - start) * idle.HZ), 0):round((b - start) * idle.HZ) + 1] for start, path in runs if start <= a and b <= start + (len(path) - 1) / idle.HZ), None)
        if not path:
            continue
        many += 1
        if not any(x <= b and y >= a for x, y in spans):
            far = max(max(one) - min(one) for one in zip(*path)) * 360 / 4096
            still.append((since, body.get("what") or "", ending(body), (until - since) / 1000, far, any(0 <= since - at <= RISEN_S * 1000 for at in rising),
                          sorted(how for piece, how in pieces[name] if piece != name)))
    return many, still


def show(parts, known):
    many, still = sum(one[0] for one in parts), [one for _, its in parts for one in its]
    print(f"told as played: {many}, and no joint shows a move for {len(still)}; {sum(one[5] for one in still)} of these within {RISEN_S} s after it stood up\n")
    whose = collections.defaultdict(list)
    for one in still:
        whose[how_big.called(one[1], known), one[2], " · ".join(f"{n} {how}" for how, n in collections.Counter(one[6]).items()) or "none told"].append(one)
    print("| act or move | it ended | its pieces | times | lasted, the middle | the farthest joint, the middle | just stood up |\n|---|---|---|---:|---:|---:|---:|")
    for (name, how, its), all_ in sorted(whose.items(), key=lambda one: -len(one[1])):
        print(f"| {name} | {how} | {its} | {len(all_)} | {how_big.share([one[3] for one in all_], .5):.1f} s | {how_big.share([one[4] for one in all_], .5):.1f} degrees | {sum(one[5] for one in all_)} |")
    clock = lambda ms: f"{datetime.datetime.fromtimestamp(ms / 1000, restless.ZONE):%H:%M:%S}"
    print("\nwhen: " + (" · ".join(f"{clock(one[0])} {how_big.called(one[1], known)}" for one in sorted(still)[:60]) or "never"))


def test():
    stand = [{"base_yaw": 0, "shoulder": 609, "elbow": 554, "head_roll": 0, "head_pitch": -276}[name] for name in idle.JOINTS]

    def body(at, turn):
        return at, how_big.JOINTS, {"name": list(idle.JOINTS), "position": [(count + (turn if name == "base_yaw" else 0)) / idle.COUNTS_A_RADIAN for name, count in zip(idle.JOINTS, stand)]}
    # The base turns from 20 s to 22 s, and not at all after.
    rows = [body(at, 512 * min(max((at - 20_000) / 2_000, 0), 1)) for at in range(0, 90_000, 80)]
    say = lambda at, name, status, what="act.tilt", **more: (at, "act/progress", {"id": name, "status": status, "kind": "move", "what": what, **more})
    rows += [say(20_000, "a", "started"), say(22_000, "a", "done"),                                                               # seen
             say(40_000, "b", "started"), say(43_000, "b", "done", undone=[{"why": "busy"}]), say(42_000, "b-1", "stopped", "move.drawn", cause="b", why="busy", by="body"),
             say(60_000, "c", "stopped", why="turn", began=False), say(61_000, "d", "failed", why="gone"), say(70_000, "e", "done", "move.look_up", took_ms=2_000),
             (30_000, how_big.BODY, {"stand_motion": "rising"})]
    many, still = told(sorted(rows, key=lambda row: row[0]))
    assert many == 3 and [(one[1], one[2], one[3], one[5], one[6]) for one in still] == [
        ("act.tilt", "done, 1 steps undone: busy", 3, True, ["stopped, why busy, by body"]), ("move.look_up", "done", 2, False, [])], still
    assert all(one[4] == 0 for one in still)
    show([(many, still)], {"tilt", "look_up"})
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS = ("act/progress", where_it_looked.FOCUS, how_big.JOINTS, how_big.BODY)
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    begin, end = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    rows = sorted((row for file in files for row in restless.rows(file) if begin <= row[0] < end), key=lambda row: row[0])
    show([told(run) for run in where_it_looked.runs_of(rows)], restless.ours())


if __name__ == "__main__":
    main()
