#!/usr/bin/env python3
"""Somebody across the room no longer holds the stay of one who has gone (contract 0.539, `World::who_is_with_it`). A day's record through two builds of `pai-world`: where the new one says that nobody is at the
lamp and the old one that somebody is, had they gone? No model.

    cargo build --release --locked -p pai-world      (from os/, once at each commit; keep both programs)
    python3 -B -I whose_stay.py OLD NEW --day YYYY-MM-DD --from HH:MM --to HH:MM REC...
    python3 -B -I whose_stay.py --test [OLD NEW]

REC: `pai-bus record-all`, plain, .gz or .xz, in the order it was recorded, every topic `pai-world` reads. Each stretch where the two differ so is one row. Who had been near the lamp in the stay the new world ended is
told by the eyes' own numbers (`people[].face`), tied together over the whole record by what they said later (`was`), and not by the track, which the mend itself goes by.
- **wrong, still in view:** one of them is in view in that stretch, near or far, before the old world too says that nobody is there
- *back near within two minutes:* they may have sat there unseen, or gone and come back. Shown, not judged
- *gone:* none of them is seen in it
- *nobody had been near:* it was a voice, a hand or a look. Not judged
Beside it: how often each says that somebody comes, and what that is for whoever sits down in such a stretch.

**Bar, set on 31 December before any record:** of ten judged or more (wrong and gone) at most one in ten is wrong. Fewer than ten say nothing. A record from before contract 0.580 has no look of the lamp's own in it, so there an
arm at the keyboard holds nobody, and the new world ends more stays than it would today.
The files made here lie in a folder that only this user can open, and are deleted at the end. Counts alone are printed: no clock time, no number of a face, no words.
"""
import argparse, base64, collections, datetime, gzip, json, lzma, pathlib, re, subprocess, sys, tempfile  # noqa: E401

ICT = datetime.timezone(datetime.timedelta(hours=7))
NAMED, WHEN = re.compile(r'"topic": ?"([^"\\]+)"'), re.compile(r'"at_unix_ms": ?(\d+)')
LARGE = ("camera/", "mic/", "mic2/")            # nothing of the world's
SOON_US, HOLE_US = 120_000_000, 5_000_000       # `world/state` is said each second
WRONG, BACK, GONE, NOBODY = "**wrong, still in view**", "back near within two minutes, not judged", "gone", "nobody had been near, not judged"


def within(paths, start, end, out):
    """The recording's own lines in the window, as they came."""
    last, kept = 0, 0
    for path in paths:
        name = str(path)
        with (lzma.open if name.endswith(".xz") else gzip.open if name.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
            for line in lines:
                topic, when = NAMED.search(line, 0, 800), WHEN.search(line, 0, 800)
                if when and not start <= int(when[1]) < end or topic and topic[1].startswith(LARGE):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    sys.exit("No count: a line of the record is broken.")
                at = one.get("recv_us")
                if when and at is not None:
                    if at < last:
                        sys.exit("No count: the record isn't in the order it was received in, or the lamp began anew in it.")
                    last, kept = at, kept + 1
                out.write(json.dumps(one) + "\n")
    if not kept:
        sys.exit("NOTHING READ in that stretch")


def world(program, recording, folder):
    """(at, somebody is here, [(number, those it was, near)]) for each moment."""
    said = pathlib.Path(folder) / "said"
    with open(said, "w") as out:
        run = subprocess.run([program, "replay", str(recording)], stdout=out, stderr=subprocess.PIPE, text=True)
    if run.returncode:
        sys.exit("pai-world: " + run.stderr[-300:])
    moments = []
    with open(said) as lines:
        for one in map(json.loads, lines):
            if one["before_the_recording"]:
                continue
            state = one["replayed"]
            faces = [(p["face"]["n"], p["face"].get("was") or [], bool(p.get("near"))) for p in state.get("people") or [] if p.get("face")]
            moments.append((one["at_us"], bool((state.get("here") or {}).get("someone")), faces))
    said.unlink()
    return moments, run.stderr.strip()


def one_each(moments):
    """Whose each number is, by all that the eyes said of it in the whole record."""
    of = {}

    def top(n):
        while of.setdefault(n, n) != n:
            n = of[n]
        return n
    for _, _, faces in moments:
        for n, was, _ in faces:
            for other in was:
                of[top(other)] = top(n)
    return top


def judge(old, new):
    """How each stretch went that the new world alone calls empty: (kind, its length in us, how many came in it by the new world)."""
    if [one[0] for one in old] != [one[0] for one in new]:
        sys.exit("No count: the two worlds don't speak of the same moments.")
    top = one_each(new)
    seen = [({top(n) for n, _, _ in faces}, {top(n) for n, _, near in faces if near}) for _, _, faces in new]
    out, theirs, at = [], set(), 0
    while at < len(new):
        if new[at][1]:
            if at == 0 or not new[at - 1][1]:
                theirs = set()
            theirs |= seen[at][1]
        elif old[at][1] and at and old[at - 1][1] and new[at - 1][1]:
            # They differ from here on, until the old world says so too, or the record has a hole.
            end = at
            while end < len(new) and old[end][1] and new[end][0] - new[end - 1][0] <= HOLE_US:
                end += 1
            came = [n for n in range(at, end) if new[n][1] and not new[n - 1][1]]
            empty = came[0] if came else end
            back = any(theirs & seen[n][1] for n in range(empty, len(new)) if new[n][0] - new[at][0] <= SOON_US)
            kind = NOBODY if not theirs else WRONG if any(theirs & seen[n][0] for n in range(at, empty)) else BACK if back else GONE
            out.append((kind, new[empty - 1][0] - new[at][0], len(came)))
            at = empty
            continue
        at += 1
    return out


def came(moments):
    return sum(now[1] and not was[1] for was, now in zip(moments, moments[1:]))


def show(old, new):
    found = judge(old, new)
    kinds = collections.Counter(kind for kind, *_ in found)
    lasted = sorted(length for _, length, _ in found)
    hours = (new[-1][0] - new[0][0]) / 3_600_000_000
    judged = kinds[WRONG] + kinds[GONE]
    word = "SAYS NOTHING, fewer than ten judged" if judged < 10 else "held" if kinds[WRONG] * 10 <= judged else "MISSED"
    empty = lambda moments: 100 * sum(not one[1] for one in moments) / len(moments)
    return "\n".join([f"| {hours:.1f} hours, {len(new)} moments | the old world | the new |", "|---|---:|---:|", f"| somebody comes | {came(old)} | {came(new)} |",
                      f"| nobody at the lamp, of 100 moments | {empty(old):.0f} | {empty(new):.0f} |", "", f"| the new alone says nobody is there | {len(found)} |", "|---|---:|",
                      *(f"| {kind} | {kinds[kind]} |" for kind in (WRONG, GONE, BACK, NOBODY)),
                      f"| s, the middle · the longest | {f'{lasted[len(lasted) // 2] / 1e6:.0f} · {lasted[-1] / 1e6:.0f}' if lasted else '–'} |",
                      f"| somebody came into one of them, and the old world told of nobody | {sum(n > 0 for *_, n in found)} |", "", f"**{kinds[WRONG]} of {judged} wrong, bar 1 in 10: {word}**"])


def count(old, new, recording, folder):
    (was, _), (now, said) = world(old, recording, folder), world(new, recording, folder)
    if not now:
        sys.exit("NOTHING READ: no world/state in that stretch")
    return show(was, now) + "\n\n" + said.split("; ", 1)[-1]


def made_up(seconds, faces):
    """A recording: in each second what the eyes see, and the world's word."""
    start, n = 1_000_000_000, 0
    yield json.dumps({"recording": {"format": 1, "boot": None, "recv_us": start, "recv_unix_ms": 1_800_000_000_000}})
    for s in range(seconds):
        at = start + s * 1_000_000
        seen = [{"id": who, "xmin": x, "xmax": x + 0.1, "ymin": 0.1, "ymax": 0.1 + tall, "confidence": 0.9, "yaw": None, "facing": False} for who, x, tall in faces(s)]
        for off, topic, kind, source, body in ((0, "room/presence", "pai_msgs/RoomPresence", "pai-eyes", {"someone": bool(seen), "nobody_s": 0 if seen else 300}),
                                               (1, "humans/faces/tracked", "pai_msgs/Faces", "pai-eyes", {"stamp": 1.0, "faces": seen}), (2, "world/state", "pai_msgs/WorldState", "lamp_world", {})):
            n += 1
            header = {"topic": topic, "type": kind, "v": 1, "kind": "latest", "enc": "json", "source": source, "boot": "0123456789abcdef", "seq": s + 1, "at_us": at + off, "at_unix_ms": 1_800_000_000_000 + s * 1000}
            yield json.dumps({"n": n, "recv_us": at + off, "header": header, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})


def test(programs):
    second = 1_000_000

    def told(length, someone, faces):
        return [(s * second, someone(s), faces(s)) for s in range(length)]
    far = (9, [], False)
    sits = lambda s: s < 30
    comes = lambda until: lambda s: [(1, [], True), far] if s < until else [far]  # noqa: E731
    always = lambda s: True
    kinds = lambda found: [kind for kind, *_ in found]
    gone = judge(told(400, always, comes(20)), told(400, sits, comes(20)))
    assert gone == [(GONE, 369 * second, 0)], gone
    # Further off, and by the eyes' later word the same face under another number.
    later = lambda s: [(1, [], True)] if s < 20 else [(2, [], False)] if s < 200 else [(2, [1], False)]
    assert kinds(judge(told(400, always, later), told(400, sits, later))) == [WRONG]
    again = lambda s: [(1, [], True)] if s < 20 or 60 <= s < 70 else [far]
    assert kinds(judge(told(400, always, again), told(400, lambda s: s < 30 or 60 <= s < 140, again))) == [BACK, GONE]
    assert kinds(judge(told(400, always, lambda s: [far]), told(400, sits, lambda s: [far]))) == [NOBODY]
    # Another one sits down in it: they have come, and the old world didn't say so.
    other = lambda s: [(1, [], True)] if s < 20 else [(5, [], True)] if 100 <= s < 110 else [far]
    here = lambda s: s < 30 or 100 <= s < 190
    found = judge(told(400, always, other), told(400, here, other))
    assert [(kind, n) for kind, _, n in found] == [(GONE, 1), (GONE, 0)], found
    # Where both say it, there's nothing to judge, and ten are wanted.
    assert judge(told(99, sits, comes(20)), told(99, sits, comes(20))) == []
    assert show(told(99, always, comes(20)), told(99, sits, comes(20))).endswith("SAYS NOTHING, fewer than ten judged**")
    if programs:
        with tempfile.TemporaryDirectory(prefix="whose-stay-") as folder:
            # Once in five minutes somebody turns round to it for ten seconds, and always another one is across the room.
            recording = pathlib.Path(folder) / "rec.jsonl"
            recording.write_text("\n".join(made_up(3600, lambda s: ([(f"a{s // 300}", 0.1, 0.3)] if s % 300 < 10 else []) + [("c", 0.7, 0.05)])) + "\n")
            table = count(*programs, recording, folder)
            print(table)
            assert "| somebody comes | 0 | 11 |" in table and "**0 of 12 wrong" in table, "the two programs aren't the one before the mend and the one with it"
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("day", "from", "to"):
        parser.add_argument("--" + name, dest=name + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test(args.files)
    if len(args.files) < 3 or not (args.day_ and args.from_ and args.to_):
        parser.error("OLD, NEW, --day, --from, --to and REC, please")
    start, end = (int(datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000) for text in (args.from_, args.to_))
    if end <= start:
        end += 86_400_000   # past midnight
    old, new, *records = args.files
    with tempfile.TemporaryDirectory(prefix="whose-stay-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        with open(recording, "w") as out:
            within(records, start, end, out)
        print(count(old, new, recording, folder))


if __name__ == "__main__":
    main()
