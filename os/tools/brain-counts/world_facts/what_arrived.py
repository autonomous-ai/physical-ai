#!/usr/bin/env python3
"""The world says that somebody has arrived. By what?

    what_arrived.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    what_arrived.py --test

Somebody is here once the eyes see them near, once they say something to the lamp, or once a hand is on it (docs/world.md, `here`). So for each `arrived`, by its number, from BEFORE seconds ahead of its `since_us` until it was told:
in how many looks the eyes had a face, how tall the tallest and how sure the surest, *where across the picture that one stood, and how far the head had turned meanwhile;* the surest body; how many lines were judged to be for the
lamp, by its name or not, *and how many of them were a "stop" or a "wait": those open no talk (`called.open` is false), and are taken for somebody all the same (`CallVerdict::to_the_lamp`);*
whether the lamp was at anything then (`over`); how long the shortest of all these lines sounded; how many touches; and of an arrival with no face, whether the line it stood on was taken back once its better words were there, how many seconds on, *and whether the world knew as it told it that they were on their way* (`again: coming`). And in how many looks of the AFTER seconds behind it a face was there: somebody who comes stays longer than a few looks.
Reads `world/events`, `humans/faces/tracked`, `humans/bodies/tracked`, `call/verdict`, `controls/touch`, `body/joint_states`. Numbers alone, no words, no clock times: prints are public. Whether anybody was there it can't say.
"""
import argparse, datetime, functools, glob, gzip, lzma, heapq, base64, json, math, re, sys  # noqa: E401

from looked_there import ICT, joints, turn

TOPICS = ("world/events", "humans/faces/tracked", "humans/bodies/tracked", "call/verdict", "controls/touch", "body/joint_states", "hearing/line")
BEFORE, AFTER, BACK = 3_000, 10_000, 10_000  # ms


def lines(path, topics=TOPICS):
    """Read plain, .gz or .xz bus records. Callers can select just their topics."""
    reader = lzma.open if path.endswith(".xz") else gzip.open if path.endswith(".gz") else open
    with reader(path, "rt", errors="replace") as rows:
        try:
            for row in rows:
                if not any(f'"{topic}"' in row[:600] or f'"{topic}"' in row[-300:] for topic in topics):
                    continue
                try:
                    one = json.loads(row)
                except ValueError:
                    continue
                if "header" in one and "payload_b64" in one:
                    topic, at, body = one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
                elif "b" in one and "at" in one:
                    topic, at, body = one["t"], one["at"], one["b"]
                else:
                    continue
                if topic in topics:
                    yield at, topic, body
        except EOFError:
            if reader is lzma.open:
                raise


def count(rows, start, end):
    held = {topic: [] for topic in TOPICS}
    aims = []
    for at, topic, body in rows:
        if start - 60_000 <= at <= end:
            # By when the look was taken: what was seen before it was told may be said behind it.
            taken = at - body["age_ms"] if topic == "humans/faces/tracked" and body.get("age_ms") is not None else body["stamp"] * 1000 if topic == "humans/bodies/tracked" and body.get("stamp") else at
            held[topic].append((taken, body))
            if topic == "body/joint_states":
                turn(aims, at, body)
    for its in held.values():
        its.sort(key=lambda row: row[0])
    if not any(held.values()):
        sys.exit("NOTHING READ: none of its topics in that stretch")
    missing = [topic for topic in TOPICS if not held[topic]]
    out = ["| arrived | looks with a face · all | the tallest, of the picture | the surest | across | the head turned, degrees | the surest body | lines for the lamp · by its name · **a stop or a wait, said to a lamp that was still and silent** | the shortest of them, s | touches | **taken back, s on · better words were on the way** | looks with a face in the 10 s behind · all |", "|---|---|---:|---:|---:|---:|---:|---|---:|---:|---|---|"]
    word = lambda value, form=".2f": "–" if value is None else format(value, form)
    came = [(at, at - (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000) for at, body in held["world/events"] if body.get("kind") == "arrived" and at >= start]
    by_voice = []
    for number, (told, since) in enumerate(came, 1):
        within = lambda topic, first, last: [body for at, body in held[topic] if first <= at <= last]
        now = functools.partial(within, first=since - BEFORE, last=told)
        looks = [body.get("faces") or [] for body in now("humans/faces/tracked")]
        faces = [face for look in looks for face in look]
        tall = max(faces, key=lambda face: face["ymax"] - face["ymin"], default=None)
        bodies = [one["score"] for body in now("humans/bodies/tracked") for one in body.get("bodies") or []]
        halts = {body["line"]: body for body in now("call/verdict") if body.get("settled") and body.get("kind") in ("stop", "pause")}
        calls = [*{body.get("line"): body for body in now("call/verdict") if (body.get("called") or {}).get("open")}.values()]
        its = {body.get("line") for body in calls} | set(halts)
        long = [body["sound"]["for_ms"] / 1000 for _, body in held["hearing/line"] if body.get("final") and body.get("line") in its and (body.get("sound") or {}).get("for_ms")]
        back = "–"
        if its and not faces:
            no = [at for at, body in held["call/verdict"] if told < at <= told + BACK and body.get("line") in its and body.get("settled") and not (body.get("called") or {}).get("open") and body.get("kind") not in ("stop", "pause")]
            coming = any(body.get("line") in its and body.get("again") == "coming" for at, body in held["hearing/line"] if at <= told)
            back = f"{f'**{(no[0] - told) / 1000:.1f}**' if no else 'no'} · {'yes' if coming else 'no'}"
            by_voice.append((bool(no), coming))
        idle = sum(not body.get("over") for body in halts.values())
        by_name = sum(body["called"].get("why") == "name" for body in calls)
        turned = [aim[1:] for aim in aims if since - BEFORE <= aim[0] <= told]
        behind = [bool(body.get("faces")) for body in within("humans/faces/tracked", told + 1, told + AFTER)]
        out.append(f"| no. {number} | {sum(map(bool, looks))} · {len(looks)} | {word(tall and tall['ymax'] - tall['ymin'])} | {word(max((face.get('confidence', 0) for face in faces), default=None))} | {word(tall and (tall['xmin'] + tall['xmax']) / 2)} | "
                   f"{word(max((math.dist(turned[0], one) for one in turned), default=None), '.0f')} | {word(max(bodies, default=None))} | {len(calls) + len(halts)} · {by_name} · **{len(halts)}**, {idle} of them | {word(min(long, default=None))} | {len(now('controls/touch'))} | {back} | {sum(behind)} · {len(behind)} |")
    if missing:
        out += ["", f"**Not in that stretch: {', '.join(missing)}**"]
    taken = [coming for no, coming in by_voice if no]
    kept = [coming for no, coming in by_voice if not no]
    out += ["", f"By a voice, with no face: {len(by_voice)}. **Taken back within {BACK // 1000} s: {len(taken)}, and at {sum(taken)} of them better words were on the way as it was told.** Of the {len(kept)} that stood, {sum(kept)} would have waited for theirs"]
    return "\n".join(out + ["", f"Told {len(came)} times"])


def test():
    t0 = 1_798_600_000_000
    look = lambda s, tall=0: (t0 + int(s * 1000), "humans/faces/tracked", {"faces": [{"id": "a", "xmin": 0.7, "xmax": 0.8, "ymin": 0.3, "ymax": 0.3 + tall, "confidence": 0.71}] if tall else []})
    came = lambda s, since: (t0 + int(s * 1000), "world/events", {"kind": "arrived", "at_us": int(s * 1e6), "since_us": int(since * 1e6)})
    # Three looks with a face while the head turns, and never again; then a call by name with nobody seen; then a hand.
    rows = [look(n / 10, 0.12 if n in (100, 101, 102) else 0) for n in range(900)] + [came(10.3, 10.0), came(40.2, 40.0), came(70.1, 70.0)]
    rows += [(t0 + n * 100, "body/joint_states", joints(20 if n > 99 else 0)) for n in range(900)]
    rows += [(t0 + 39_900, "call/verdict", {"called": {"open": True, "why": "name"}, "line": "x"}), (t0 + 39_950, "call/verdict", {"called": {"open": False}}), (t0 + 69_990, "controls/touch", {})]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 90_000)
    one, two, three = told.splitlines()[2:5]
    assert one.startswith("| no. 1 | 3 · 34 | 0.12 | 0.71 | 0.75 | 20 | – | 0 · 0 · **0**, 0 of them | – | 0 | – | 0 · 100 |") or one.startswith("| no. 1 | 3 · 34 | 0.12 | 0.71 | 0.75 | 20 | – | 0 · 0 · **0**, 0 of them | – | 0 | – | 0 · 99 |"), told
    assert "| 0 · 32 |" in two or "| 0 · 33 |" in two, told
    assert "| 1 · 1 · **0**, 0 of them | – | 0 | no · no |" in two and "| 0 · 0 · **0**, 0 of them | – | 1 | – |" in three, told
    assert "Not in that stretch: humans/bodies/tracked, hearing/line" in told and "Told 3 times" in told and not re.search(r"\d\d:\d\d", told), told
    # A noise of 0.17 s that is read as "wait": no call, and somebody all the same.
    noise = [(t0 + 4_800, "hearing/line", {"line": "n", "final": True, "sound": {"for_ms": 170}}), (t0 + 4_950, "call/verdict", {"line": "n", "settled": True, "kind": "pause", "called": {"open": False}})]
    assert "| 1 · 0 · **1**, 1 of them | 0.17 | 0 |" in count([*noise, came(5, 4.95)], t0, t0 + 9_000), count([*noise, came(5, 4.95)], t0, t0 + 9_000)
    # Taken for the lamp's by its first words, and not by its better ones 1.5 s on: 1:42 of 31 December.
    first = [(t0 + 4_700, "hearing/line", {"line": "n", "final": True, "again": "coming", "sound": {"for_ms": 170}}), (t0 + 4_900, "call/verdict", {"line": "n", "settled": True, "called": {"open": True, "why": "for_me"}})]
    better = (t0 + 6_500, "call/verdict", {"line": "n", "settled": True, "called": {"open": False}, "said_to": "person", "again": "had"})
    both = count([*first, came(5, 4.9), better], t0, t0 + 9_000)
    assert "| 0 | **1.5** · yes |" in both and "**Taken back within 10 s: 1, and at 1 of them" in both, both
    assert "| 0 | no · yes |" in count([*first, came(5, 4.9)], t0, t0 + 9_000) and "Of the 1 that stood, 1 would have waited" in count([*first, came(5, 4.9)], t0, t0 + 9_000)
    # Said behind the "arrived", and seen before it: it stands in the first column and not in the last.
    late = (t0 + 5_100, "humans/faces/tracked", {"age_ms": 300, "faces": [{"id": "a", "xmin": 0.7, "xmax": 0.8, "ymin": 0.3, "ymax": 0.5, "confidence": 0.9}]})
    assert "| no. 1 | 1 · 1 |" in count([came(5, 4.9), late], t0, t0 + 9_000) and "| 0 · 0 |\n" in count([came(5, 4.9), late], t0, t0 + 9_000)
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    print(count(heapq.merge(*map(lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
