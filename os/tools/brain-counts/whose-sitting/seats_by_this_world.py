#!/usr/bin/env python3
"""The real `pai-seen` over a day, with the numbers *this* build's `pai-world` gives: both halves as they run together on the lamp.

    python3 -B -I seats_by_this_world.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] [--fullest] PAI_WORLD SEAT_REPLAY FILE...
    python3 -B -I seats_by_this_world.py --test PAI_WORLD SEAT_REPLAY

`../seat-replay` (Rooms 16) runs the real `Seat`, but on the `world/state` the lamp's world said that day. `by_this_world.py` gives the day to this build's
world, but then goes through a likeness of `Seat` in Python. Here the day goes through this build's world, and what that says through the real `Seat`.

SEAT_REPLAY is `seat-replay` as it was sent for the PM's Mac, or built there with Cargo. It is run twice: on the world that day, and on this build's.

What the eyes said stays as it was that day, `again` and `unlike` too. The files made here lie in a folder that only this user can open, and are deleted at
the end. A record with headers keeps them, so a program that began anew is told apart; a plain one can't
tell that. Rooms 16's reader sees each file first, and where a line is broken or something was lost there is no count. Of the world's words only numbers, passing ids and `near` are written to the second one. Only counts are printed.

`--fullest` counts the two hours again, by themselves, in which two faces or more were in view for longest: a quiet afternoon must not hide what a full room
does. They're picked by the faces alone, before anything is counted. No bar of its own: the row's stays on the whole day.

Bars, before any run:
- on the world that day it gives what `seat-replay` gave for that day by itself: else the day was read differently here
- by this build's world at most 1 in 10 openings begins anew, at each of the four offsets: `pai-seen` is green, whose sitting it is
"""
import argparse, base64, datetime, gzip, importlib.util, json, pathlib, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ws = btw.ws

READER = HERE.parent / "seat-replay" / "replay.py"
KEPT = (ws.FACES, ws.PRESENCE, ws.WORLD, "room/stood_up", "memory/forgot")


def numbers(state):
    """What `pai-seen` reads of `world/state`, and nothing else of it."""
    return {"people": [{key: one[key] for key in ("track", "ids", "near") if key in one} for one in state.get("people") or []]}


def seats(program, names, *window):
    """The counter's own table for these files. It reads each line first, and gives none if something is broken or was lost."""
    run = subprocess.run([sys.executable, "-B", "-I", str(READER), "--binary", str(program), *window, *map(str, names)], capture_output=True, text=True)
    if run.returncode:
        sys.exit("No count, the record isn't whole. seat-replay: " + run.stderr[-400:].strip())
    head, *rows = run.stdout.strip().splitlines()[2:]
    return [dict(zip(head.split(), map(int, row.split()))) for row in rows], run.stderr.strip()


def packed(name):
    with open(name, "rb") as plain:
        zipped = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if zipped else open)(name, "rt") as lines:
        for line in lines:
            yield json.loads(line)


def within(names, ends):
    """The recording's own lines in the window: every header as it was, so a program that began anew is told apart, and what the recorder said was lost."""
    made_on = None
    for name in names:
        for one in packed(name):
            if "recording" in one:
                if made_on and made_on["boot"] != one["recording"]["boot"]:
                    sys.exit("No count: the lamp began anew between two files. One stretch at a time, please.")
                if not made_on:
                    made_on = one["recording"]
                    yield one
                continue
            if "header" in one:
                at, topic = one["header"]["at_unix_ms"], one["header"]["topic"]
            else:
                at, topic = made_on["recv_unix_ms"] + (one["recv_us"] - made_on["recv_us"]) // 1000 if "recv_us" in one else None, one["topic"]
            if not topic.startswith(btw.NOT_READ) and (at is None or (ends[0] is None or at >= ends[0]) and (ends[1] is None or at < ends[1])):
                yield one


def both(world, program, names, ends, window=()):
    """The table by the world that day, and by this build's; what isn't in the record; and what the reader had to say."""
    that_day, said_of_it = seats(program, names, *window)
    kinds = {"t" in next(packed(name)) for name in names}
    if len(kinds) > 1:
        sys.exit("No count: two kinds of record in one run.")
    plain = kinds.pop()
    with tempfile.TemporaryDirectory(prefix="this-world-") as folder:
        folder = pathlib.Path(folder)
        if plain:
            _, _, topics = btw.record(names, ends, folder / "rec.jsonl")
        else:
            topics = set()
            with open(folder / "rec.jsonl", "w") as to:
                for one in within(names, ends):
                    topics.add(one.get("header", {}).get("topic"))
                    to.write(json.dumps(one) + "\n")
        with open(folder / "said", "w+") as said:
            run = subprocess.run([world, "replay", str(folder / "rec.jsonl")], stdout=said, stderr=subprocess.PIPE, text=True)
            if run.returncode:
                sys.exit("pai-world: " + run.stderr[-300:])
            said.seek(0)
            new = [numbers(json.loads(line)["replayed"]) for line in said]
        fresh, asked = iter(new), 0
        with open(folder / "anew.jsonl", "w") as to:
            if plain:
                for name in names:
                    for at, _, topic, body in btw.lines(name):
                        if topic in KEPT and (ends[0] is None or at >= ends[0]) and (ends[1] is None or at < ends[1]):
                            asked += topic == ws.WORLD
                            to.write(json.dumps({"t": topic, "at": at, "b": next(fresh, None) if topic == ws.WORLD else json.loads(body)}) + "\n")
            else:
                for one in within(names, ends):
                    if one.get("header", {}).get("topic") in KEPT:
                        if one["header"]["topic"] == ws.WORLD:
                            asked += 1
                            one["payload_b64"] = base64.b64encode(json.dumps(next(fresh, None)).encode()).decode()
                        to.write(json.dumps(one) + "\n")
        # `record` keeps a message at the very last millisecond, the counter doesn't.
        if not asked or not 0 <= len(new) - asked <= plain:
            sys.exit(f"the world was asked {asked} times and answered {len(new)}")
        anew, _ = seats(program, [folder / "anew.jsonl"])
    if plain:
        said_of_it = "A plain record: whether the eyes began anew in between can't be told, and it's taken as if they hadn't. " + said_of_it
    return that_day, anew, [topic for topic in btw.WANTED if topic not in topics], said_of_it


def fullest(names, ends, hours=2):
    """The two whole hours in which two faces or more were in view for longest, and for how many minutes: from the half hours, from the record's first minute
    and up to its last. The earliest of equals. None in a day no longer than that."""
    minute, together, last, first = 60_000, [], None, None
    for name in names:
        for at, _, topic, body in btw.lines(name):
            if topic != ws.FACES or ends[0] is not None and at < ends[0] or ends[1] is not None and at >= ends[1]:
                continue
            first = at if first is None else first
            if last and last[1] > 1:
                together.append((last[0], min(max(at, last[0]), last[0] + ws.STALE)))
            last = at, len(json.loads(body).get("faces") or [])
    if last is None:
        return None
    # Whole minutes, as the counter takes them; and the window's own edge where the record reaches to within a minute of it.
    since = int(ends[0]) if ends[0] is not None and first - ends[0] < minute else -(-first // minute) * minute
    to = int(ends[1]) if ends[1] is not None and ends[1] - last[0] < minute else last[0] // minute * minute
    length, half = hours * 60 * minute, 30 * minute
    if to - since <= length:
        return None
    begins = sorted({since, to - length, *range(-(-since // half) * half, to - length + 1, half)})
    within_it = lambda begin: sum(max(min(b, begin + length) - max(a, begin), 0) for a, b in together)  # noqa: E731
    best = max(begins, key=within_it)
    return best, best + length, round(within_it(best) / minute)


def show(that_day, anew, missing, said_of_it, bar=True):
    if said_of_it:
        print(said_of_it)
    print("All the world leans on is in the record." if not missing else f"**Not in the record: {', '.join(missing)}**")
    for name, rows in (("the world that day", that_day), ("this build's world", anew)):
        print(f"\n**The real `pai-seen`, by {name}**\n")
        print("| offset, ms | " + " | ".join(key.replace("_", " ") for key in rows[0] if key != "phase_ms") + " | anew, of 100 |")
        print("|---" * (len(rows[0]) + 1) + "|")
        for row in rows:
            print("| " + " | ".join(str(value) for value in row.values()) + f" | {100 * row['fresh'] / row['openings']:.1f} |")
    if not bar:
        return
    held = all(row["fresh"] * 10 <= row["openings"] for row in anew)
    print(f"\n- by this build's world at most 1 in 10 anew at each offset: {'held' if held else '**missed**'}")


def played(folder, is_packed, restart=False, lose=False, cut=False):
    """Nine times somebody leaves and is back, and the eyes know them again. With `restart` the eyes begin anew in the first gap, and a passing id comes a
    second time for whoever is there then."""
    start, boot, counts, lost = 1_798_110_000_000, "a" * 16, {}, 0
    name = pathlib.Path(folder) / "bus.jsonl"
    visits = [("f1", {}, 4, 0 if restart else 3), ("f2", {"f2": "f1"}, 5, 62 if restart else 3)] + ([("f2", {}, 9, 3)] if restart else [])
    visits += [(f"f{n}", {f"f{n}": f"f{n - 1}"}, 9, 3) for n in range(3, 11)]
    with open(name, "w") as to:
        if is_packed:
            to.write(json.dumps({"recording": {"format": 1, "boot": "b" * 16, "recv_us": 10**9, "recv_unix_ms": start}}) + "\n")

        def say(at, topic, body):
            nonlocal lost
            own = boot if topic == ws.FACES else "a" * 16
            counts[topic, own] = counts.get((topic, own), 0) + 1
            if lose and topic == ws.FACES and counts[topic, own] in (30, 31):
                lost += 1
                return
            if not is_packed:
                to.write(json.dumps({"t": topic, "at": at, "b": body}) + "\n")
                return
            source = {ws.WORLD: "lamp_world", ws.FACES: "lamp_eyes"}.get(topic, "record")
            at_us = 10**9 + (at - start) * 1000
            row = {"n": sum(counts.values()), "recv_us": at_us, "header": {"topic": topic, "kind": "latest", "enc": "json", "source": source,
                   "boot": own, "seq": counts[topic, own], "at_us": at_us, "at_unix_ms": at}}
            if lost and topic == ws.FACES:
                row["gap"], lost = lost, 0
            to.write(json.dumps({**row, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n")
        at = start
        for n, (face, again, stays_s, gone_s) in enumerate(visits):
            for quarter in range(4 * (stays_s + gone_s)):
                away = quarter >= 4 * stays_s
                if restart and n == 2 and not quarter:
                    boot = "c" * 16
                say(at, ws.PRESENCE, {"someone": True, "nobody_s": 0})
                look = {"faces": [] if away else [{"id": face, "xmin": .3, "xmax": .5, "ymin": .3, "ymax": .6, "confidence": .95}]}
                say(at + 1, ws.FACES, {**look, **({"again": again} if again and not away else {})})
                say(at + 2, ws.WORLD, {"people": [] if away else [{"track": f"{face}-{n}", "ids": [face], "near": True}]})
                at += 250
        if cut:
            to.write('{"t": "humans/fa')
    return name


def by_topic(name):
    """The same recording as one file a topic."""
    files = {}
    for line in open(name):
        one = json.loads(line)
        files.setdefault(one.get("t") or one.get("header", {}).get("topic", ""), []).append(line)
    names = [name.with_name(f"{n}.jsonl") for n in range(len(files))]
    for to, topic in zip(names, sorted(files)):
        to.write_text("".join(files[topic]))
    return names


def swapped(name):
    """Every face told in the same millisecond as the world, 300 us before it; the file has them the other way round, as sorting by the time sent may do."""
    head, *rows = [json.loads(line) for line in open(name)]
    faces = None
    for row in rows:
        if row["header"]["topic"] == ws.FACES:
            faces = row
        elif row["header"]["topic"] == ws.WORLD:
            faces["recv_us"], faces["header"]["at_us"], faces["header"]["at_unix_ms"] = row["recv_us"] - 300, row["header"]["at_us"] - 300, row["header"]["at_unix_ms"]
    mixed = name.with_name("mixed.jsonl")
    for to, order in ((name, lambda row: (row["recv_us"], row["n"])), (mixed, lambda row: (row["header"]["at_unix_ms"], row["header"]["topic"] == ws.FACES))):
        to.write_text("".join(json.dumps(row) + "\n" for row in [head, *sorted(rows, key=order)]))
    return mixed


def test(world, program):
    with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
        name = played(folder, True)
        mixed = swapped(name)
        as_it_came = name.read_text()
        assert mixed.read_text() != as_it_came, "the test's own file isn't out of order"
        for files in ([name], [mixed], by_topic(mixed), by_topic(mixed)[::-1]):
            assert btw.in_order(files, folder)[0].read_text() == as_it_came, "two rows of one millisecond (Arena on #13080)"
    with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
        # A power cut: half an hour later the same again, by a clock that began anew. Each stretch by itself is as it was; both together are none.
        name = played(folder, True)
        rows = [json.loads(line) for line in open(name)]
        alone, start = both(world, program, [name], (None, None))[:2], rows[1]["header"]["at_unix_ms"]
        for row in rows[1:]:
            row["recv_us"] -= 990_000_000
            row["header"].update(boot="d" * 16, at_us=row["header"]["at_us"] - 990_000_000, at_unix_ms=row["header"]["at_unix_ms"] + 1_800_000)
        for opener in ([], [{"recording": {**rows[0]["recording"], "boot": "e" * 16, "recv_us": 10_000_000, "recv_unix_ms": start + 1_800_000}}]):
            day = name.with_name(f"day-{len(opener)}.jsonl")
            day.write_text(name.read_text() + "".join(json.dumps(row) + "\n" for row in opener + rows[1:]))
            for ends in ((None, start + 900_000), (start + 900_000, None)):
                assert both(world, program, btw.in_order([day], folder, ends), ends)[:2] == alone, "a stretch by itself (Results on #13080)"
            try:
                btw.in_order([day], folder)
            except SystemExit as no:
                assert str(no).startswith("No count: the lamp began anew"), no
            else:
                raise AssertionError("counted across a power cut")
    for is_packed in (False, True):
        with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
            name = played(folder, is_packed)
            assert both(world, program, btw.in_order(by_topic(name), folder), (None, None)) == both(world, program, [name], (None, None)), "one file a topic"
    for is_packed in (False, True):
        with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
            # What nobody here reads is passed over, and a name that only looks like one, within a payload, passes nothing over.
            name = played(folder, is_packed)
            alone, kept = both(world, program, [name], (None, None)), name.read_text().splitlines(True)
            named = lambda topic: json.dumps({"t": topic, "at": 1_798_110_001_000, "b": {}} if not is_packed else {"n": 0, "recv_us": 1_001_000_000, "header": {
                "topic": topic, "kind": "latest", "enc": "json", "source": "o", "boot": "a" * 16, "seq": 7, "at_us": 1_001_000_000, "at_unix_ms": 1_798_110_001_000},
                "payload_b64": "e30="}) + "\n"  # noqa: E731
            name.write_text("".join(kept[:9] + [named("body/joint_states"), named("camera/image")] * 3 + kept[9:]))
            read = btw.in_order([name], folder)
            assert not {"body/joint_states", "camera/image"} & {json.loads(line).get("t") or json.loads(line).get("header", {}).get("topic") for line in open(read[0])}
            assert both(world, program, read, (None, None)) == alone
    for is_packed in (False, True):
        with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
            that_day, anew, _, _ = both(world, program, [played(folder, is_packed)], (None, None))
        assert all(row["openings"] == row["fresh"] == 9 for row in that_day), that_day
        assert all((row["openings"], row["fresh"]) == (9, 0) for row in anew), anew
    with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
        _, anew, _, _ = both(world, program, [played(folder, True, restart=True)], (None, None))
    assert all(row["fresh"] == 1 for row in anew), f"whoever has an id after the eyes began anew isn't who had it before (Arena on #13080): {anew}"
    with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
        # One face every second from 10:45 to 18:17 by its own clock, a second one here and there: always two whole hours (Learn on #13122).
        name, start = pathlib.Path(folder) / "faces.jsonl", 1_798_110_000_000 // 86_400_000 * 86_400_000 + (3 * 60 + 45) * 60_000
        day, (morning, noon, evening) = 452 * 60, (0, 115 * 60, 435 * 60)
        def found(two, since=start, to=start + day * 1000, gap=(0, 0)):  # noqa: E306
            name.write_text("".join(json.dumps({"t": ws.FACES, "at": start + s * 1000, "b": {"faces": [{"id": "a"}] + [{"id": "b"}] * any(a <= s < b for a, b in two)}})
                                    + "\n" for s in range(day) if not gap[0] <= s < gap[1]))
            full = fullest([name], (since, to))
            return full and tuple((at - start) // 60_000 for at in full[:2]) + full[2:]
        assert found([(morning, morning + 1200)]) == (0, 120, 20), "from the record's own beginning"
        assert found([(evening, day)]) == (332, 452, 17), "up to its end"
        assert found([(noon, noon + 2400)]) == (45, 165, 40), "by the half hours"
        assert found([(900, 1200), (15_300, 15_600)]) == (0, 120, 5) and found([]) == (0, 120, 0), "the earliest of equals"
        assert found([(0, 2), (11_700, 12_900)], gap=(2, 2_582)) == (105, 225, 20), "a hole in the record isn't somebody"
        assert found([(morning, morning + 1200)], None, None) == (0, 120, 20) and found([(evening, day)], None, None)[1] == 451, "no window given"
        assert found([(noon, noon + 2400)], to=start + 7_200_000) is None, "two hours are no part of two hours"
    for broken in ({"is_packed": True, "lose": True}, {"is_packed": False, "cut": True}):
        with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
            try:
                both(world, program, [played(folder, **broken)], (None, None))
            except SystemExit as no:
                assert str(no).startswith("No count"), no
            else:
                raise AssertionError(f"counted although {broken}")
    print("test: green. Of 9 back again: by the world that day 9 anew, by this build's 0; 1 where the eyes began anew; no count where something was lost or cut; one file a topic is the same day, and so is one sorted by the time sent; each stretch by itself around a power cut; the fullest two hours are found by the faces")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("world")
    ask.add_argument("seats")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("--fullest", action="store_true")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test(args.world, args.seats)
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    window = ["--day", day, *(["--from", args.since] if args.since else []), *(["--to", args.to] if args.to else [])]
    with tempfile.TemporaryDirectory(prefix="this-world-") as folder:
        read = btw.in_order(args.files, folder, ends)
        found = both(args.world, args.seats, read, ends, window)
        if len(args.files) > 1 and "t" in next(packed(args.files[0])):
            # Nothing says which of two files had a millisecond first: it counts only if that doesn't matter.
            if both(args.world, args.seats, btw.in_order(args.files[::-1], folder, ends), ends, window)[:2] != found[:2]:
                sys.exit("No count: it hangs on which of two messages of one millisecond came first, and a plain record can't tell.")
        show(*found)
        if args.fullest:
            full = fullest(read, ends)
            if not full:
                print("\n**The fullest two hours:** the record isn't longer than that.")
                return
            part = full[:2]
            since, to = (datetime.datetime.fromtimestamp(at / 1000, ws.ZONE).strftime("%H:%M") for at in part)
            print(f"\n## The fullest two hours, {since} to {to}: two faces or more in view for {full[2]} minutes of them. Shown, no bar\n")
            kept = pathlib.Path(folder) / "fullest"
            kept.mkdir()
            show(*both(args.world, args.seats, btw.in_order(args.files, kept, part), part, ["--day", day, "--from", since, "--to", to]), bar=False)


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)  # why there's no count belongs in the print, and not only beside it
        raise
