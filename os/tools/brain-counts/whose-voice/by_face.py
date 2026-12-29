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


def read(names, since=0, until=1 << 60):
    looks, lines, track, reads, ties, soonest, bad = [], {}, {}, collections.defaultdict(list), [], [], 0
    for row in rows(names, since, until):
        if row is None:
            bad += 1
            continue
        at, topic, body, tie = row
        if topic == LINE:
            if tie is not None:
                ties.append(tie)
            if body.get("final") and body.get("words") and (body.get("sound") or {}).get("for_ms"):
                line = lines.setdefault(body["line"], dict(voice=None))
                line.update(since=body["start_us"], ms=body["sound"]["for_ms"])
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
                    reads[face["id"]].append((lips["end_us"], lips["fit"]))
        elif topic == VERDICT:
            if tie is None and body.get("at_us"):
                soonest.append(at * 1_000 - body["at_us"])
        else:
            for one in body.get("people") or []:
                for name in one.get("ids") or []:
                    track[name] = one["track"]
    if not ties and not soonest:
        sys.exit("no stamp of the lamp's clock in it, so nothing can be said")
    # With headers any of them; else what came soonest behind its own stamp.
    offset = sorted(ties)[len(ties) // 2] if ties else min(soonest)
    looks.sort(key=lambda look: look[0])
    return looks, {name: line for name, line in lines.items() if line.get("ms", 0) >= 1_000}, track, reads, offset, bad


def count(looks, lines, track, reads, offset):
    who = lambda name: track.get(name, name)
    times, together = [at for at, _ in looks], set()
    for _, near in looks:
        seen = sorted({str(who(name)) for name in near})
        together.update((a, b) for n, a in enumerate(seen) for b in seen[n + 1:])
    fits = collections.defaultdict(list)
    for name, all_ in reads.items():
        fits[str(who(name))] += sorted(all_)
    said = []
    for line in sorted(lines.values(), key=lambda line: line["since"]):
        begin, end = (line["since"] + offset) / 1_000, (line["since"] + offset) / 1_000 + line["ms"]
        there = [{str(who(name)) for name in near} for _, near in looks[bisect.bisect_left(times, begin):bisect.bisect_right(times, end)]]
        one = there[0] if len(there) >= 3 and len(there[0]) == 1 and all(seen == there[0] for seen in there) else set()
        face = next(iter(one), None)
        # A read is of the second that ends with it.
        of_it = sorted(fit for us, fit in fits.get(face, []) if line["since"] + 300_000 <= us <= line["since"] + line["ms"] * 1_000 + 500_000) if face else []
        said.append(dict(begin=begin, ms=line["ms"], voice=line["voice"], face=face, lips=bool(of_it) and of_it[(len(of_it) - 1) // 2] > 0))
    pairs = {}
    for how in ("lips", "short", "any"):
        last, kept, silent, two = {}, [0, 0], 0, [0, 0]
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
            for other, earlier in last.items():
                if other != line["face"] and of_it(earlier) and tuple(sorted((other, line["face"]))) in together and line["begin"] - earlier["begin"] <= APART_MS and None not in (earlier["voice"], line["voice"]):
                    two[0] += earlier["voice"] == line["voice"]
                    two[1] += 1
            last[line["face"]] = line
        pairs[how] = dict(kept=kept, silent=silent, two=two)
    return said, pairs


def show(said, pairs, bad):
    print(f"{len(said)} lines of a second and more; one near face all through {sum(line['face'] is not None for line in said)}, and its lips fit {sum(line['lips'] for line in said)}; {bad} rows not read")
    print("\n| the line was | lines | has a number |\n|---|---:|---:|")
    for low, high, name in ((1_000, 1_200, "1 to 1.2 s"), (1_200, 2_000, "to 2 s"), (2_000, 3_000, "to 3 s"), (3_000, 5_000, "to 5 s"), (5_000, 1 << 40, "longer")):
        of = [line for line in said if low <= line["ms"] < high]
        print(f"| {name} | {len(of)} | {sum(line['voice'] is not None for line in of)} |")
    print("\n| who said it, by | two lines of one face, one number | one of them without any | two people, one number |\n|---|---:|---:|---:|")
    for how, name in (("lips", "**the lips,** both of 1.2 s and more"), ("short", "the lips, one of them shorter"), ("any", "the one face there")):
        row = pairs[how]
        print(f"| {name} | {row['kept'][0]} of {row['kept'][1]} | {row['silent']} | {row['two'][0]} of {row['two'][1]} |")
    kept, two = pairs["lips"]["kept"], pairs["lips"]["two"]
    first = "TOO FEW" if kept[1] < 20 else "HELD" if kept[0] * 10 >= kept[1] * 9 else "MISSED"
    second = "TOO FEW" if two[1] < 20 else "HELD" if two[0] * 10 <= two[1] else "MISSED"
    print(f"\nby the lips: one number in 9 of 10: {first} · two people with one in at most 1 of 10: {second}")
    return first, second


def test():
    clock = 1_798_500_000_000_000

    def day(wrong, headers, short=0):
        """Two people in turns, a line each ten seconds, thirty each; `wrong` lines of the first have the other's number. Every fifth line's number comes only with its better reading."""
        out = []

        def put(us, topic, body):
            at = (clock + us) // 1_000
            out.append(json.dumps(dict(header=dict(topic=topic, at_us=us, at_unix_ms=at), payload_b64=base64.b64encode(json.dumps(body).encode()).decode()) if headers else dict(t=topic, at=at, b=body)))
        face = lambda name, fit, end: dict(id=name, ymin=0.2, ymax=0.5, **({} if fit is None else dict(speaking=dict(lips=dict(end_us=end, fit=fit)))))
        put(1_000_000, WORLD, dict(people=[dict(track=1, ids=["f1", "f3"]), dict(track=2, ids=["f2"])]))
        for look in range(4):
            put(2_000_000 + look * 200_000, FACES, dict(faces=[face("f1", None, 0), face("f2", None, 0)]))
        for n in range(60):
            since, first = 10_000_000 + n * 10_000_000, n % 2 == 0
            for look in range(10):
                put(since + look * 200_000, FACES, dict(faces=[face(("f1" if n % 4 else "f3") if first else "f2", 1.5, since + 1_000_000)]))
            voice = 7 if first and n // 2 >= wrong else 9
            line = dict(line=f"l{n}", final=True, words="x", start_us=since, sound=dict(for_ms=1_100 if n >= 60 - short else 2_000, voice=voice))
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
        *all_, bad = read([file.name])
        return show(*count(*all_), bad), count(*all_)
    for headers in (False, True):
        says, (said, pairs) = day(0, headers)
        assert says == ("HELD", "HELD") and pairs["lips"]["kept"] == [58, 58], pairs
        assert pairs["any"]["kept"] == [58, 59], "the one out of view counts against it, where no lips are asked"
        assert all(line["voice"] for line in said), "a number that came later counts"
        assert pairs["short"]["kept"] == [0, 0]
        says, (_, pairs) = day(8, headers)
        assert says == ("HELD", "MISSED") and pairs["lips"]["kept"] == [57, 58], pairs
    says, (_, pairs) = day(0, False, short=20)
    assert pairs["lips"]["kept"] == [38, 38] and pairs["short"]["kept"] == [20, 20], pairs
    print("OK")


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("files", nargs="+")
    asked.add_argument("--day"), asked.add_argument("--from", dest="since"), asked.add_argument("--to", dest="until")
    args = asked.parse_args()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day} {clock}").replace(tzinfo=ZONE).timestamp() * 1_000)
    *all_, bad = read(args.files, ms(args.since or "00:00") if args.day else 0, ms(args.until or "23:59") if args.day else 1 << 60)
    show(*count(*all_), bad)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
