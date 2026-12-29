#!/usr/bin/env python3
"""begun_anew.py CASES.jsonl[.gz] RECORDING... : does the lamp hear its own voice where its canceller has just begun anew? `begun_anew.py --test`

`pai-sound` counts how often its canceller began anew (`canceller_begun` on `diagnostics`, about once a second): it does where the sound it is given beside the microphone's isn't in step any
more, and then learns the room from nothing. Here: how often that was; and of the lines that begin while the speaker sounds with no clip of CASES played, how many begin within 4 s behind
such a moment, against how much of its voice lies there. If one has nothing to do with the other, both shares are alike. For each such line: how long before it that was, and how long the
speaker had been sounding. A folder needs speaker_played, hearing_turn and diagnostics, each .jsonl or .gz. No model, no sound, no words."""
import bisect, gzip, json, os, sys, tempfile

from blip_kind import messages

STEP, BEHIND_US = 100_000, 4_000_000
TELLS = ("canceller_begun", "uncancelled_blocks", "speaker_ran_dry", "speaker_lost_samples", "microphone_stopped")


def counts(folder):
    """Each telling of `pai-sound`'s: when, and its counts."""
    out = []
    for header, body in messages(folder, "diagnostics"):
        if header.get("source") != "sound":
            continue
        told = {one["key"]: one["value"] for one in json.loads(body).get("values") or []}
        if TELLS[0] in told:
            out.append((header["at_us"], {name: int(told.get(name, 0)) for name in TELLS}, header["at_unix_ms"] - header["at_us"] / 1_000))
    return out


def table(folder, clips):
    begins, played = {}, set()
    for header, body in messages(folder, "hearing_turn"):
        turn = json.loads(body)
        if turn.get("state") == "speaking":
            begins.setdefault(turn["line"], turn["since_us"])
    for _, body in messages(folder, "speaker_played"):
        piece = json.loads(body)
        if piece.get("level", 0) > 0.03 and "start_us" in piece:
            played.update(range(piece["start_us"] // STEP, piece["end_us"] // STEP + 1))
    told = counts(folder)
    if not told:
        return None
    # The same clock for all of these programs: its zero in Unix ms, by the first telling. No line at all is a count too.
    offset, told = told[0][2], [(at, values) for at, values, _ in told]
    # Told once a second: it began anew between the telling before and this one. The earlier is taken.
    anew = [a for (a, before), (_, now) in zip(told, told[1:]) if now[TELLS[0]] > before[TELLS[0]]]
    rises = {name: sum(max(0, now[name] - before[name]) for (_, before), (_, now) in zip(told, told[1:])) for name in TELLS}
    quiet = lambda us: not any(a - 300 <= us / 1_000 + offset <= b + 1_200 for a, b in clips)
    behind = lambda us: (n := bisect.bisect_right(anew, us)) > 0 and us - anew[n - 1] <= BEHIND_US + 1_000_000
    talk = [tenth * STEP for tenth in played if quiet(tenth * STEP)]
    lines = []
    for since in sorted(begins.values()):
        if quiet(since) and any(t in played for t in range(since // STEP - 3, since // STEP + 2)):
            n, first = bisect.bisect_right(anew, since), since // STEP
            # Since when it sounds, without a pause of half a second.
            while any(t in played for t in range(first - 5, first)):
                first -= 1
            lines.append((since, behind(since), (since - anew[n - 1]) / 1e6 if n else None, (since - first * STEP) / 1e6))
    return dict(anew=len(anew), rises=rises, minutes=len(talk) / 600, near=sum(map(behind, talk)) / 600, lines=lines, offset=offset, long=(told[-1][0] - told[0][0]) / 6e7)


def show(name, row):
    if row is None:
        print(f"\n{name}: no counts of pai-sound on diagnostics")
        return
    lines, near = row["lines"], sum(one[1] for one in row["lines"])
    print(f"\n{name}: {row['long']:.1f} min; since its first telling {', '.join(f'{key} +{value}' for key, value in row['rises'].items())}")
    print(f"  its voice {row['minutes']:.1f} min, {row['near']:.1f} of them within 4 s behind a beginning anew; lines nobody said over it {len(lines)}, {near} of them there")
    for since, is_near, anew, sounding in lines:
        print(f"    {since / 1_000 + row['offset']:.0f}  {'behind one' if is_near else '-':10}  {'' if anew is None else f'{anew:.1f} s since the last'}  sounding for {sounding:.1f} s")


def test():
    import base64

    def put(folder, name, rows, **header):
        with gzip.open(f"{folder}/{name}.jsonl.gz", "wt") as file:
            for at, body in rows:
                file.write(json.dumps(dict(header=dict(at_us=at, at_unix_ms=1_000_000 + at // 1_000, **header), payload_b64=base64.b64encode(json.dumps(body).encode()).decode())) + "\n")
    with tempfile.TemporaryDirectory() as folder:
        # A minute of talk from the tenth second on; the canceller began anew in the 30th.
        put(folder, "speaker_played", [(n * 20_000, dict(start_us=n * 20_000, end_us=n * 20_000 + 20_000, level=0.5)) for n in range(500, 3_500)])
        put(folder, "diagnostics", [(n * 1_000_000, dict(values=[dict(key="canceller_begun", value="1" if n < 30 else "2"), dict(key="speaker_ran_dry", value="0")])) for n in range(75)], source="sound")
        turn = lambda line, at: (int(at * 1e6), dict(line=line, state="speaking", since_us=int(at * 1e6)))
        put(folder, "hearing_turn", [turn("a", 20.0), turn("b", 31.0), turn("c", 50.0), turn("d", 5.0)])
        row = table(folder, [(1_049_000, 1_051_000)])
    assert (row["anew"], row["rises"]["canceller_begun"]) == (1, 1), row
    assert [one[1] for one in row["lines"]] == [False, True], row
    assert 0.92 < row["minutes"] < 0.97 and 0.07 < row["near"] < 0.1, row
    assert abs(row["lines"][1][3] - 21.0) < 0.2 and abs(row["lines"][1][2] - 2.0) < 0.1, row
    show("made up", row)
    print("OK")


def main(cases, *folders):
    with (gzip.open if cases.endswith(".gz") else open)(cases, "rt") as stream:
        clips = [(c["from"], c["to"]) for line in stream for c in json.loads(line).get("said") or [] if c.get("from") and c.get("to")]
    for folder in folders:
        show(os.path.basename(folder.rstrip("/")), table(folder, clips))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*sys.argv[1:]) if len(sys.argv) > 2 else sys.exit(__doc__)
