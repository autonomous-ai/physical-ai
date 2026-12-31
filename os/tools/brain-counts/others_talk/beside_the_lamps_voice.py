#!/usr/bin/env python3
"""Of a line the lamp sounded in, `pai-hear` asks for no voice. How much of the speech in such a line lies where the lamp was silent, so that
its voice could be asked of that alone? (#13392, 8261035926, 2.) Our own played lists, no model, no sound; prints numbers, never words.

    python3 -B -I beside_the_lamps_voice.py RUN...        folders with cases.jsonl.gz and bus.jsonl.gz
    python3 -B -I beside_the_lamps_voice.py --test

Each heard line, held against the sentences the list played in it: the time somebody spoke, less the time the lamp sounded (`speaker/played`, over 0.02
of its level) and the ECHO behind that. LIKE is what a voice known already is told by, 0.5 s; NEW what makes a new one, 1.2 s (`WhoseVoice`).
Bar, set on 1 January before any run: of the lines without a voice in which the lamp sounded, half have 0.5 s or more without it. Under 30 of
them: NOT COUNTED. It says how much there is to ask by, not whether the answer would be right."""
import gzip, json, os, statistics, sys, tempfile

ECHO_US, SOUNDS, LIKE, NEW = 250_000, .02, .5, 1.2


def joined(spans):
    out = []
    for since, end in sorted(spans):
        if out and since <= out[-1][1]:
            out[-1][1] = max(out[-1][1], end)
        else:
            out.append([since, end])
    return out


def common(some, others):
    return sum(max(0, min(a[1], b[1]) - max(a[0], b[0])) for a in some for b in others)


def lines_of(run):
    """Of each line: had it a voice, for how long did somebody speak in it, and for how long of that without the lamp, in seconds."""
    said, played, lines, ends, offs = [], [], {}, {}, []
    with gzip.open(os.path.join(run, "cases.jsonl.gz"), "rt") as file:
        for text in file:
            said += [(one["from"], one["to"]) for one in json.loads(text).get("said") or []]
    with gzip.open(os.path.join(run, "bus.jsonl.gz"), "rt") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"speaker/played"', '"call/verdict"')):
                continue
            row = json.loads(text)
            topic, at, body = row["t"], row["at"], row["b"]
            if topic == "speaker/played":
                if (body.get("level") or 0) > SOUNDS and body["end_us"] > body["start_us"]:
                    played.append((body["start_us"], body["end_us"] + ECHO_US))
            elif topic == "call/verdict":
                if body.get("line") and body.get("ended_us"):
                    ends[body["line"]] = max(ends.get(body["line"], 0), body["ended_us"])
                if body.get("at_us"):
                    offs.append(at * 1_000 - body["at_us"])
            elif body.get("start_us"):
                line = lines.setdefault(body["line"], [body["start_us"], False])
                line[1] = line[1] or bool((body.get("sound") or {}).get("voice"))
    if not offs or not played:
        sys.exit(f"{os.path.basename(run.rstrip('/'))}: no call/verdict or no speaker/played in it, nothing can be told")
    off, played = statistics.median_low(offs), joined(played)
    speech = joined((since * 1_000 - off, end * 1_000 - off) for since, end in said)
    for line, (since, voice) in lines.items():
        if line not in ends:
            continue
        spoke = [[max(since, a), min(ends[line], b)] for a, b in speech if min(ends[line], b) > max(since, a)]
        lamp = [span for span in played if span[1] > since and span[0] < ends[line]]
        if spoke:
            yield voice, bool(lamp), common(spoke, [[since, ends[line]]]) / 1e6, (common(spoke, [[since, ends[line]]]) - common(spoke, lamp)) / 1e6


def report(rows, out=print):
    for title, some in (("the lamp silent in it", [row for row in rows if not row[1]]), ("the lamp sounded in it", [row for row in rows if row[1]])):
        out(f"{title}: {len(some)} lines, {sum(row[0] for row in some)} with a voice")
    left = [row for row in rows if row[1] and not row[0]]
    if len(left) < 30:
        return out(f"{len(left)} without a voice in which the lamp sounded: NOT COUNTED")
    like, new = (sum(row[3] >= least for row in left) for least in (LIKE, NEW))
    out(f"of the {len(left)} without: speech in the middle {statistics.median(row[2] for row in left):.1f} s, without the lamp {statistics.median(row[3] for row in left):.1f} s; "
        f"{NEW} s or more without it {new}, {LIKE} s or more {like}")
    out(f"**{'HELD' if like * 2 >= len(left) else 'MISSED'}:** {like} of {len(left)}, half wanted")


def test():
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        put = lambda name, rows: gzip.open(os.path.join(run, name), "wt").write("\n".join(map(json.dumps, rows)) + "\n")
        put("cases.jsonl.gz", [{"id": 1, "said": [{"from": start, "to": start + 2_000}, {"from": start + 10_000, "to": start + 12_000}]}])
        line = lambda name, at, end, voice: [{"t": "hearing/line", "at": start + at, "b": {"line": name, "start_us": at * 1_000 + 7, "sound": {"voice": voice}}},
                                             {"t": "call/verdict", "at": start + end, "b": {"line": name, "at_us": end * 1_000 + 7, "ended_us": end * 1_000 + 7}}]
        # The lamp sounds till 0.75 s into the second one, and its echo till 1.0.
        put("bus.jsonl.gz", line("a", 0, 2_000, "3") + line("b", 10_000, 12_000, None)
            + [{"t": "speaker/played", "at": start, "b": {"level": .3, "start_us": 9_000_007, "end_us": 10_750_007}}, {"t": "speaker/played", "at": start, "b": {"level": 0, "start_us": 0, "end_us": 9_000_000}}])
        a, b = lines_of(run)
    assert a == (True, False, 2.0, 2.0) and b == (False, True, 2.0, 1.0), (a, b)
    for some, wanted in (([b] * 30, "**HELD"), ([b] * 14 + [(False, True, 2.0, .4)] * 16, "**MISSED"), ([b] * 29, "29 without")):
        told = []
        report(some, told.append)
        assert told[-1].startswith(wanted), told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        report([row for run in sys.argv[1:] for row in lines_of(run)])
    else:
        sys.exit(__doc__)
