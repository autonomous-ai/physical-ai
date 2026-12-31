#!/usr/bin/env python3
"""A line that came out of a loudspeaker of ours was given to somebody in view: how often is that, and is there anything in the lips by which it could have been told?

    a_loudspeakers_line.py WHOSE.json BUS...     WHOSE: what `whose/played_by_us.py` wrote; BUS: `hearing/line`, `humans/faces/tracked`, `world/state` of that day, plain, .gz or .xz
    a_loudspeakers_line.py --test

- **played**: the line lies on a clip and its words are the clip's. Whoever it is given to didn't say it, so each is a fault.
- **beside**: it lies on a clip and has other words. Somebody may have talked. No fault by itself.
- **nobody's clip**: every EVERYth line with no clip near. Nearly all of those are people: what a rightful speaker's lips look like, *and who says it was rightful no script can*.
Of each line given to a face, by `world/state` as it last stood within LATE of its end: how many seconds of lips were read of that face in it (each more than half in the line, as `speaker.rs` has it),
their mean fit, and how many faces were in view. Then the mark a bar would set: were a face named only from so many seconds on, or from such a fit on, how many faults would go, and how many names of people with them.
Numbers alone, no ids, no words, no clock times: prints are public.
"""
import base64, collections, gzip, json, lzma, re, sys

from looked_there import middle

EVERY, LATE = 5, 35_000_000  # us: `speaker::KEPT_US` and some
TOPICS = ("hearing/line", "humans/faces/tracked", "world/state")
KINDS = {"played": "played, the clip's words", "beside": "beside a clip, other words", "nobody": "no clip near"}


def rows(path, topics, wanted=None):
    """(when, topic, body) of these topics. `wanted(topic, at_us)`: whether it is worth opening."""
    with (gzip.open if path.endswith(".gz") else lzma.open if path.endswith(".xz") else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if not any(f'"{topic}"' in line[:600] or f'"{topic}"' in line[-300:] for topic in topics):
                continue
            at = re.search(r'"at_us": ?(\d+)', line[:600]) or re.search(r'"at_us": ?(\d+)', line[-300:])
            if wanted and at and not wanted(int(at[1])):
                continue
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if "payload_b64" in row and row["header"]["topic"] in topics:
                yield row["header"]["at_us"], row["header"]["topic"], json.loads(base64.b64decode(row["payload_b64"]))


def of_a_line(start, end, face, looks):
    """The fits of each second of this face's lips that is mostly this line's, and the most faces near by as it was said."""
    fits, most = {}, 0
    for at, faces in looks:
        if not start <= at <= end + 3_000_000:
            continue
        if at <= end:
            most = max(most, len(faces))
        for one in faces:
            lips = (one.get("speaking") or {}).get("lips")
            if one["id"] == face and lips and 2 * (min(end, lips["end_us"]) - max(start, lips["end_us"] - 1_000_000)) > 1_000_000:
                fits[lips["end_us"]] = lips["fit"]
    return list(fits.values()), most


def count(whose, paths):
    lines = {}
    for path in paths:
        for at, _, body in rows(path, TOPICS[:1]):
            if body.get("final") and body.get("words") and body["line"] in whose:
                sound = (body.get("sound") or {}).get("for_ms")
                lines[body["line"]] = (body["start_us"], body["start_us"] + 1000 * sound if sound else at)
    if not lines:
        sys.exit("NOTHING READ: no line of WHOSE in hearing/line")
    others = sorted((line for line in lines if whose[line] == "nobody"), key=lambda line: lines[line])
    taken = {line for line in lines if whose[line] != "nobody"} | set(others[::EVERY])
    seconds = {second for line in taken for second in range(lines[line][0] // 1_000_000 - 1, (lines[line][1] + LATE) // 1_000_000 + 1)}
    last, looks = {}, collections.defaultdict(list)
    for path in paths:
        for at, topic, body in rows(path, TOPICS[1:], lambda at: at // 1_000_000 in seconds):
            if topic == "humans/faces/tracked":
                looks[at // 10_000_000].append((at, [one for one in body.get("faces") or [] if one["ymax"] - one["ymin"] >= 0.10]))
                continue
            said = (body.get("signals") or {}).get("line") or {}
            if said.get("line") in taken and at <= lines[said["line"]][1] + LATE and at >= last.get(said["line"], (0,))[0]:
                last[said["line"]] = (at, said.get("seen_by"), said.get("face"))
    sums, named, unread = {kind: collections.Counter() for kind in KINDS}, {kind: [] for kind in KINDS}, collections.Counter()
    for line in taken:
        kind, (_, by, face) = whose[line], last.get(line, (0, "the world never had it", None))
        sums[kind][by or "not known"] += 1
        if by == "face":
            start, end = lines[line]
            near = [look for ten in range(start // 10_000_000, (end + 3_000_000) // 10_000_000 + 1) for look in looks[ten]]
            fits, most = of_a_line(start, end, face, near)
            if fits:
                named[kind].append((len(fits), sum(fits) / len(fits), most, (end - start) / 1_000_000))
            unread[kind] += not fits
    out = [f"every {EVERY}th line with no clip near", "", "| | lines | **given to a face** | nobody in view | not looked | not known | the world never had it |", "|---|---:|---:|---:|---:|---:|---:|"]
    for kind, name in KINDS.items():
        one = sums[kind]
        out.append(f"| {name} | {sum(one.values())} | **{one['face']}** | {one['nobody_in_view']} | {one['not_looked']} | {one['not known']} | {one['the world never had it']} |")
    out += ["", "| given to a face | lines | seconds of lips read, 1 · 2 · 3 and more | fit, the middle | the lowest quarter | alone in view | how long the line, s, the middle | no lips found under that id |", "|---|---:|---|---:|---:|---:|---:|---:|"]
    for kind, name in KINDS.items():
        have = named[kind]
        if have:
            fits = sorted(fit for _, fit, *_ in have)
            out.append(f"| {name} | {len(have)} | {sum(n == 1 for n, *_ in have)} · {sum(n == 2 for n, *_ in have)} · {sum(n > 2 for n, *_ in have)} | {middle(fits):.2f} | {fits[len(fits) // 4]:.2f} "
                       f"| {sum(most == 1 for *_, most, _ in have)} | {middle([long for *_, long in have]):.1f} | {unread[kind]} |")
    out += ["", "| were a face named only … | faults that go | names of people that go with them |", "|---|---:|---:|"]
    bars = [(f"from {n} seconds of lips on", lambda one, n=n: one[0] >= n) for n in (2, 3)] + [(f"from a fit of {fit:.2f} on", lambda one, fit=fit: one[1] >= fit) for fit in (-0.5, -0.25, 0.0, 0.25, 0.5)]
    for name, holds in bars:
        gone = [sum(not holds(one) for one in named[kind]) for kind in ("played", "nobody")]
        out.append(f"| {name} | {gone[0]} of {len(named['played'])} | {gone[1]} of {len(named['nobody'])} |")
    return "\n".join(out)


def test():
    import os, tempfile
    second, out, whose = 1_000_000, [], {}

    def put(topic, at, body):
        out.append(json.dumps({"header": {"topic": topic, "at_us": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}))

    def said(name, kind, start, long, by, fits, faces=1):
        whose[name] = kind
        put("hearing/line", start + long * second, {"line": name, "final": True, "words": "secret", "start_us": start, "sound": {"for_ms": 1000 * long}})
        for n, fit in enumerate(fits):
            mine = {"id": "f1", "ymin": 0.1, "ymax": 0.4, "speaking": {"state": "yes", "score": 0, "lips": {"fit": fit, "end_us": start + (n + 1) * second}}}
            put("humans/faces/tracked", start + (n + 1) * second - 1, {"faces": [mine] + [{"id": "f2", "ymin": 0.1, "ymax": 0.4}] * (faces - 1)})
        put("world/state", start + (long + 1) * second, {"signals": {"line": {"line": name}}})
        put("world/state", start + (long + 2) * second, {"signals": {"line": {"line": name, **({"seen_by": by} if by else {}), **({"face": "f1"} if by == "face" else {})}}})

    said("a", "played", 100 * second, 2, "face", [-0.4])
    said("b", "played", 200 * second, 3, "nobody_in_view", [-2, -2, -2])
    said("c", "beside", 300 * second, 2, None, [0.0, 0.0])
    for n in range(10):  # Of these every fifth is taken: the first and the sixth.
        said(f"n{n}", "nobody", (400 + 50 * n) * second, 3, "face", [1.0, 2.0, 3.0] if n < 5 else [0.1, 0.1], 2)
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "bus.jsonl.xz")
        with lzma.open(path, "wt") as file:
            file.write("\n".join(out))
        told = count(whose, [path])
    for row in ("| played, the clip's words | 2 | **1** | 1 | 0 | 0 | 0 |", "| beside a clip, other words | 1 | **0** | 0 | 0 | 1 | 0 |", "| no clip near | 2 | **2** | 0 | 0 | 0 | 0 |",
                "| played, the clip's words | 1 | 1 · 0 · 0 | -0.40 | -0.40 | 1 | 2.0 | 0 |", "| no clip near | 2 | 0 · 1 · 1 | 2.00 | 0.10 | 0 | 3.0 | 0 |",
                "| from 2 seconds of lips on | 1 of 1 | 0 of 2 |", "| from 3 seconds of lips on | 1 of 1 | 1 of 2 |", "| from a fit of -0.50 on | 0 of 1 | 0 of 2 |", "| from a fit of 0.25 on | 1 of 1 | 1 of 2 |"):
        assert row in told, (row, told)
    assert "secret" not in told and "f1" not in told
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if len(argv) < 2:
        sys.exit(__doc__)
    with open(argv[0]) as file:
        whose = json.load(file)
    print(count(whose, argv[1:]))


if __name__ == "__main__":
    main(sys.argv[1:])
