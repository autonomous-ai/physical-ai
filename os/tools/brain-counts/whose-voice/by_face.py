#!/usr/bin/env python3
"""by_face.py FILE... [--day 2026-12-29 --from 08:02 --to 18:29] : over a day among people, does a voice keep its number? `by_face.py --test`

Nobody wrote down who spoke, so a face stands in for that: of a line all through which just one face was near, and always the same, that one is taken to have said it; surer where its lips fit the
sound (`speaking.lips`, over 0 in the middle). Two such lines behind each other of one face, within ten minutes: have they one number? And two faces that were in view together, so surely two
people: have they two? A line is one of a second and more with words. Whatever is told of it later counts too, a better reading as well as a number put right (`hearing/line`, `voices`).

FILE: a day laid into one, {"t", "at", "b"} a line, or files of `pai-bus record`, {"header", "payload_b64"}; packed or not. It needs hearing/line, humans/faces/tracked and world/state, and
call/verdict or a header's stamp for the lamp's clock. No model; prints counts alone: no word, no name, no number of a voice, no time.

Bars, written before it saw a day: by the lips, one number in 9 of 10 pairs of one face · two people with one number in at most 1 of 10. Under twenty pairs it says TOO FEW.
Only pairs in which both lines have 1.2 s and more count for the bars: from the evening of 29 December on shorter ones get a number too, the hardest there are, and the share could fall though
no voice is told worse (Look-up). What the shorter ones are worth stands apart.
Of the pairs of one face it tells besides, for nobody's bar: how loud the quieter of the two lines was over the room, how far apart they began, and how many numbers one face had.
What it can't tell: a face that sits there while somebody out of view speaks counts against the voices, where its lips aren't read. So `by the lips` decides, and the other row is told beside it."""
import argparse, base64, bisect, collections, datetime, gzip, json, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
FACES, LINE, VERDICT, WORLD = "humans/faces/tracked", "hearing/line", "call/verdict", "world/state"
NEAR, APART_MS, LONG_MS = 0.1, 600_000, 1_200


def rows(names, since, until):
    """(Unix ms, topic, body, the lamp's clock less Unix in us if the row says so), and how many rows couldn't be read as None."""
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
            for text in lines:
                if not any(topic in text[:900] or topic in text[-300:] for topic in (FACES, LINE, VERDICT, WORLD)):
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        head = one["header"]
                        at, topic, tie = head["at_unix_ms"], head["topic"], head["at_unix_ms"] * 1_000 - head["at_us"]
                        body = json.loads(base64.b64decode(one["payload_b64"])) if topic in (FACES, LINE, VERDICT, WORLD) else None
                    elif "b" in one:
                        at, topic, body, tie = one["at"], one["t"], one["b"], None
                    else:
                        continue
                except (ValueError, KeyError, TypeError):
                    yield None
                    continue
                if topic in (FACES, LINE, VERDICT, WORLD) and since <= at <= until:
                    yield at, topic, body, tie


def runs(zeros):
    """When the lamp's own clock was at zero, in Unix us, once for each time it began: a restart sets it back, by hours. What lies within a minute is one."""
    out = []
    for zero in sorted(zeros):
        if out and zero - out[-1][-1] < 60_000_000:
            out[-1].append(zero)
        else:
            out.append([zero])
    return out


def parts(names, since=0, until=1 << 60):
    """The day, each run of the lamp by itself, as the numbers of faces and voices may begin anew with it (the power cut of 29 December, 10:04)."""
    all_ = list(rows(names, since, until))
    ties = [row[3] for row in all_ if row and row[3] is not None and row[1] == LINE]
    soonest = [row[0] * 1_000 - row[2]["at_us"] for row in all_ if row and row[3] is None and row[1] == VERDICT and row[2].get("at_us")]
    if not ties and not soonest:
        sys.exit("no stamp of the lamp's clock in it, so nothing can be said")
    # With headers any of them; else what came soonest behind its own stamp.
    began = [run[len(run) // 2] if ties else run[0] for run in runs(ties or soonest)]
    # A row is of the run that had begun by then; one from before the first is that one's too.
    of = lambda row: max(0, bisect.bisect_right(began, row[0] * 1_000) - 1) if row else 0
    return [read([row for row in all_ if of(row) == n], offset) for n, offset in enumerate(began)]


def added(all_):
    """Each run counted by itself, and added up."""
    said, sums, unresolved = [], {}, 0
    for looks, lines, faces, reads, offset, _ in all_:
        more, pairs, left = count(looks, lines, faces, reads, offset)
        said, unresolved = said + more, unresolved + left
        for how, one in pairs.items():
            sums[how] = {key: [a + b for a, b in zip(sums[how][key], value)] if isinstance(value, list) else sums[how][key] + value for key, value in one.items()} if how in sums else one
    return said, sums, unresolved


def read(rows_, offset):
    looks, lines, faces, reads, bad = [], {}, [], {}, 0
    for row in rows_:
        if row is None:
            bad += 1
            continue
        at, topic, body, _ = row
        if topic == LINE:
            if body.get("final") and body.get("words") and (body.get("sound") or {}).get("for_ms"):
                line = lines.setdefault(body["line"], dict(voice=None))
                line.update(since=body["start_us"], ms=body["sound"]["for_ms"], loud=body["sound"].get("over_room_db"))
                if body["sound"].get("voice") is not None and not line.get("righted"):
                    line["voice"] = body["sound"]["voice"]
            for one in body.get("voices") or []:
                lines.setdefault(one["of"], {}).update(voice=one.get("voice"), righted=True)
        elif topic == FACES:
            near = [face for face in body.get("faces") or [] if face["ymax"] - face["ymin"] >= NEAR]
            looks.append((at, [face["id"] for face in near]))
            for face in near:
                lips = (face.get("speaking") or {}).get("lips")
                if lips and lips.get("fit") is not None:
                    # Said again with every look until the next is read: a second counts once.
                    reads[face["id"], lips["end_us"]] = lips["fit"]
        elif topic == WORLD:
            for one in body.get("people") or []:
                # `track` and `ids` go on for whoever sits down where another has just been; their very face doesn't (0.270).
                very = one.get("face") or {}
                for name in very.get("ids") or []:
                    faces.append((name, at, str(very["n"])))
    looks.sort(key=lambda look: look[0])
    return looks, {name: line for name, line in lines.items() if line.get("ms", 0) >= 1_000}, sorted(faces), reads, offset, bad


LOUD = (("under 6 dB", -99, 6), ("6 to 12 dB", 6, 12), ("12 to 20 dB", 12, 20), ("20 dB and more", 20, 999))
APART = (("within 15 s", 0, 15_000), ("15 s to a minute", 15_000, 60_000), ("a minute to ten", 60_000, 1 << 40))
FACES_OF = (("2 to 4 lines", 2, 5), ("5 to 9 lines", 5, 10), ("10 lines and more", 10, 1 << 40))


def kinds(each):
    """Of the pairs, by how loud the quieter was and by how far apart they are: [with one number, all]."""
    out = {name: [sum(same for same, loud, _ in each if loud is not None and low <= loud < high), sum(loud is not None and low <= loud < high for _, loud, _ in each)] for name, low, high in LOUD}
    out.update({name: [sum(same for same, _, gap in each if low <= gap < high), sum(low <= gap < high for _, _, gap in each)] for name, low, high in APART})
    return out


def count(looks, lines, faces, reads, offset):
    told = collections.defaultdict(list)
    for name, at, very in faces:
        told[name].append((at, very))

    def who(name, at):
        """Whose very face a passing id was at that time, by the world's telling nearest to it; None where it told of none within two seconds, or of two."""
        all_ = told.get(name) or []
        near = {very for _, very in all_[bisect.bisect_left(all_, (at - 2_000, "")):bisect.bisect_right(all_, (at + 2_001, ""))]}
        return near.pop() if len(near) == 1 else None
    times, together = [at for at, _ in looks], set()
    for at, near in looks:
        seen = sorted({who(name, at) for name in near} - {None})
        together.update((a, b) for n, a in enumerate(seen) for b in seen[n + 1:])
    # As the world has it: whose face it was as that second ended, however often and under whichever passing id it is said again.
    fits = collections.defaultdict(dict)
    for (name, end_us), fit in reads.items():
        fits[who(name, (end_us + offset) // 1_000)][end_us] = fit
    said, unresolved = [], 0
    for line in sorted(lines.values(), key=lambda line: line["since"]):
        begin, end = (line["since"] + offset) / 1_000, (line["since"] + offset) / 1_000 + line["ms"]
        there = [{who(name, at) for name in near} for at, near in looks[bisect.bisect_left(times, begin):bisect.bisect_right(times, end)]]
        one = there[0] if len(there) >= 3 and len(there[0]) == 1 and all(seen == there[0] for seen in there) else set()
        face = next(iter(one), None)
        unresolved += face is None and len(there) >= 3 and all(len(seen) == 1 for seen in there) and None in set().union(*there)
        # A read is of the second that ends with it: more than half of that has to lie in the line, as the world has it.
        inside = lambda us: min(us, line["since"] + line["ms"] * 1_000) - max(us - 1_000_000, line["since"]) > 500_000
        of_it = sorted(fit for us, fit in fits.get(face, {}).items() if inside(us)) if face else []
        said.append(dict(begin=begin, ms=line["ms"], voice=line["voice"], loud=line.get("loud"), face=face, lips=bool(of_it) and of_it[(len(of_it) - 1) // 2] > 0))
    pairs = {}
    for how in ("lips", "short", "any"):
        last, kept, silent, two, each, numbers = {}, [0, 0], 0, [0, 0], [], collections.defaultdict(list)
        for line in said:
            if not line["face"] or how != "any" and not line["lips"]:
                continue
            # Each pair is one of long lines or has a short one in it. In between them nothing is left out: the line before is the line before.
            of_it = lambda other: how == "any" or (min(other["ms"], line["ms"]) >= LONG_MS) == (how == "lips")
            before = last.get(line["face"])
            if before and of_it(before) and line["begin"] - before["begin"] <= APART_MS:
                if None in (before["voice"], line["voice"]):
                    silent += 1
                else:
                    kept[0] += before["voice"] == line["voice"]
                    kept[1] += 1
                    louds = [before["loud"], line["loud"]]
                    each.append((before["voice"] == line["voice"], None if None in louds else min(louds), line["begin"] - before["begin"]))
            for other, earlier in last.items():
                if other != line["face"] and of_it(earlier) and tuple(sorted((other, line["face"]))) in together and line["begin"] - earlier["begin"] <= APART_MS and None not in (earlier["voice"], line["voice"]):
                    two[0] += earlier["voice"] == line["voice"]
                    two[1] += 1
            last[line["face"]] = line
            if line["voice"] is not None:
                numbers[line["face"]].append(line["voice"])
        pairs[how] = dict(kept=kept, silent=silent, two=two, **kinds(each), **{f"face of {name}": [sum(low <= len(of) < high for of in numbers.values()), sum(len(set(of)) for of in numbers.values() if low <= len(of) < high)]
                                                                               for name, low, high in FACES_OF})
    return said, pairs, unresolved


def show(said, pairs, unresolved, bad):
    print(f"{len(said)} lines of a second and more; one near face all through {sum(line['face'] is not None for line in said)}, and its lips fit {sum(line['lips'] for line in said)}; one face whose number the world didn't tell {unresolved}; {bad} rows not read")
    print("\n| the line was | lines | has a number |\n|---|---:|---:|")
    for low, high, name in ((1_000, 1_200, "1 to 1.2 s"), (1_200, 2_000, "to 2 s"), (2_000, 3_000, "to 3 s"), (3_000, 5_000, "to 5 s"), (5_000, 1 << 40, "longer")):
        of = [line for line in said if low <= line["ms"] < high]
        print(f"| {name} | {len(of)} | {sum(line['voice'] is not None for line in of)} |")
    print("\n| who said it, by | two lines of one face, one number | one of them without any | two people, one number |\n|---|---:|---:|---:|")
    for how, name in (("lips", "**the lips,** both of 1.2 s and more"), ("short", "the lips, one of them shorter"), ("any", "the one face there")):
        row = pairs[how]
        print(f"| {name} | {row['kept'][0]} of {row['kept'][1]} | {row['silent']} | {row['two'][0]} of {row['two'][1]} |")
    print("\n| pairs of one face with one number | by the lips | by the one face there |\n|---|---:|---:|")
    for name, *_ in LOUD + APART:
        print(f"| {name} | " + " | ".join("{} of {}".format(*pairs[how][name]) for how in ("lips", "any")) + " |")
    print("\n| a face with | such faces | numbers they had, all together |\n|---|---:|---:|")
    for name, *_ in FACES_OF:
        print(f"| {name} | {pairs['any'][f'face of {name}'][0]} | {pairs['any'][f'face of {name}'][1]} |")
    kept, two = pairs["lips"]["kept"], pairs["lips"]["two"]
    first = "TOO FEW" if kept[1] < 20 else "HELD" if kept[0] * 10 >= kept[1] * 9 else "MISSED"
    second = "TOO FEW" if two[1] < 20 else "HELD" if two[0] * 10 <= two[1] else "MISSED"
    print(f"\nby the lips: one number in 9 of 10: {first} · two people with one in at most 1 of 10: {second}")
    return first, second


def test():
    clock = 1_798_500_000_000_000

    def day(wrong, headers, short=0, swap=False, lips=None, again=None, cut=0):
        """Two people in turns, a line each ten seconds, thirty each; `wrong` lines of the first have the other's number. Every fifth line's number comes only with its better reading."""
        out = []

        def back(body):
            """As the lamp tells it whose clock began anew at `cut`."""
            if isinstance(body, dict):
                return {key: value - cut if key in ("start_us", "end_us", "at_us") else back(value) for key, value in body.items()}
            return [back(one) for one in body] if isinstance(body, list) else body

        def put(us, topic, body):
            at = (clock + us) // 1_000
            if cut and us > cut:
                us, body = us - cut, back(body)
            out.append(json.dumps(dict(header=dict(topic=topic, at_us=us, at_unix_ms=at), payload_b64=base64.b64encode(json.dumps(body).encode()).decode()) if headers else dict(t=topic, at=at, b=body)))
        face = lambda name, fit, end: dict(id=name, ymin=0.2, ymax=0.5, **({} if fit is None else dict(speaking=dict(lips=dict(end_us=end, fit=fit)))))
        # The world tells once a second. In the first one's place sits, all day, one track; `swap` gives it to a new face half way.
        for second in range(1, 760):
            very = 8 if swap and second > 305 else 1
            put(second * 1_000_000, WORLD, dict(people=[dict(track="a", ids=["f1", "f3"], face=dict(n=very, ids=["f1", "f3"])), dict(track="b", ids=["f2"], face=dict(n=2, ids=["f2"]))]))
        for look in range(4):
            put(2_000_000 + look * 200_000, FACES, dict(faces=[face("f1", None, 0), face("f2", None, 0)]))
        for n in range(60):
            since, first = 10_000_000 + n * 10_000_000, n % 2 == 0
            for look in range(10):
                put(since + look * 200_000, FACES, dict(faces=[face(("f1" if n % 4 else "f3") if first else "f2", (lips or (lambda n, look: (1.5, 1_000_000)))(n, look)[0], since + (lips or (lambda n, look: (1.5, 1_000_000)))(n, look)[1])]))
            for late, name in again or []:
                put(since + late, FACES, dict(faces=[face(name, *[lips(n, 9)[0], since + lips(n, 9)[1]])]))
            voice = (5 if swap and n >= 30 else 7) if first and n // 2 >= wrong else 9
            line = dict(line=f"l{n}", final=True, words="x", start_us=since, sound=dict(for_ms=1_100 if n >= 60 - short else 2_000, voice=voice, over_room_db=4.0 if n < 20 else 15.0))
            if n % 5 == 0:
                put(since + 2_600_000, LINE, dict(line, sound=dict(for_ms=2_000)))
            put(since + 3_000_000, LINE, line)
            put(since + 3_000_000, VERDICT, dict(line=f"l{n}", at_us=since + 3_000_000))
        # Somebody out of view: a face sits there, and its lips don't fit.
        since = 700_000_000
        for look in range(10):
            put(since + look * 200_000, FACES, dict(faces=[face("f2", -2.0, since + 1_000_000)]))
        put(since + 3_000_000, LINE, dict(line="tv", final=True, words="x", start_us=since, sound=dict(for_ms=2_000, voice=33)))
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as file:
            file.write("\n".join(out) + "\n")
        all_ = parts([file.name])
        assert len(all_) == 1 + bool(cut)
        return show(*added(all_), sum(part[-1] for part in all_)), added(all_)
    for headers in (False, True):
        says, (said, pairs, unresolved) = day(0, headers)
        assert says == ("HELD", "HELD") and pairs["lips"]["kept"] == [58, 58], pairs
        assert pairs["any"]["kept"] == [58, 59], "the one out of view counts against it, where no lips are asked"
        assert all(line["voice"] for line in said), "a number that came later counts"
        assert pairs["short"]["kept"] == [0, 0] and unresolved == 0
        # The lamp loses its power half way, and its clock begins at nothing: no line is lost, and no pair goes across it.
        says, (said, pairs, _) = day(0, headers, cut=305_000_000)
        assert len(said) == 61 and sum(line["lips"] for line in said) == 60 and pairs["lips"]["kept"] == [56, 56], pairs
        says, (_, pairs, _) = day(8, headers)
        assert says == ("HELD", "MISSED") and pairs["lips"]["kept"] == [57, 58], pairs
        # The one that parts is the first's ninth line, n 16, behind n 14: both are among the quiet ones, and each has its line 20 s behind the last.
        lips = pairs["lips"]
        assert lips["under 6 dB"] == [19, 20], lips  # n 2 to 21, as the quieter of the two counts
        assert lips["12 to 20 dB"] == [38, 38], lips
        assert lips["15 s to a minute"] == [57, 58] and lips["within 15 s"] == lips["a minute to ten"] == [0, 0], lips
        assert lips["face of 10 lines and more"] == [2, 3], lips
    says, (_, pairs, _) = day(0, False, short=20)
    assert pairs["lips"]["kept"] == [38, 38] and pairs["short"]["kept"] == [20, 20], pairs
    # Learn's: another sits down in the same place and speaks with a voice of their own. That is nobody's number lost.
    says, (_, pairs, _) = day(0, False, swap=True)
    assert pairs["lips"]["kept"] == [57, 57], pairs
    # Learn's: one second of lips, said again with each look, is one. Two say no and one yes: no.
    says, (said, _, _) = day(0, False, lips=lambda n, look: ((-1.0, 800_000), (-1.0, 1_400_000), (1.0, 1_900_000))[min(look, 2)])
    assert not any(line["lips"] for line in said)
    # And a second that lies mostly before the line says nothing of it.
    says, (said, _, _) = day(0, False, lips=lambda n, look: (1.0, 300_000))
    assert not any(line["lips"] for line in said)
    # Learn's: the same second said again under the face's other passing id is no second one.
    says, (said, _, _) = day(0, False, lips=lambda n, look: ((-1.0, 1_000_000) if look < 5 else (1.0, 1_900_000)), again=[(2_400_000, "f1"), (2_500_000, "f3")])
    assert not any(line["lips"] for line in said if line["face"] == "1")
    print("OK")


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("files", nargs="+")
    asked.add_argument("--day"), asked.add_argument("--from", dest="since"), asked.add_argument("--to", dest="until")
    args = asked.parse_args()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day} {clock}").replace(tzinfo=ZONE).timestamp() * 1_000)
    all_ = parts(args.files, ms(args.since or "00:00") if args.day else 0, ms(args.until or "23:59") if args.day else 1 << 60)
    if len(all_) > 1:
        print(f"The lamp began anew {len(all_) - 1} time(s) in it; each run is counted by itself.")
    show(*added(all_), sum(part[-1] for part in all_))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
