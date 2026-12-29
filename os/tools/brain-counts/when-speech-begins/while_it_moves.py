#!/usr/bin/env python3
"""while_it_moves.py CASES.jsonl[.gz] RECORDING... : does the lamp break into its own voice where it moves? `while_it_moves.py --test`

The lines come from the record itself (`hearing/turn`): those that begin while the speaker sounds (`speaker/played`) with no clip of CASES played. For each, how fast the lamp's fastest
joint turned from 0.3 s before its beginning to 0.1 s behind it (`body/joint_states`); and for how many minutes of its voice, with nothing played, it turned as fast. So the last column says
how often it breaks in on itself in a minute of talk while it stands, and while it moves. If moving has nothing to do with it, that column is the same all the way down.
A folder needs mic2_audio, speaker_played, hearing_turn and body_joint_states, each .jsonl or .gz. No model, no sound is looked at, no words."""
import bisect, gzip, json, math, os, sys, tempfile

from blip_kind import messages

# Degrees a second. A joint that turns under 5 breathes.
BANDS = ((0, 5, "stands"), (5, 20, "5 to 20"), (20, 60, "20 to 60"), (60, 1e9, "over 60"))
STEP = 100_000


def speeds(folder, offset):
    """The fastest joint's speed for each tenth of a second, in degrees a second, by the clock of the ears. `offset`: that clock's zero, in Unix ms."""
    fastest, last = {}, None
    for header, body in messages(folder, "body_joint_states"):
        # The body stamps with a clock of its own: only the wall clock is the same for all.
        at, where = int(header["at_unix_ms"] * 1_000 - offset * 1_000), json.loads(body).get("position")
        if not where:
            continue
        # Over 80 ms and more: between two readings a joint's last digit alone would be a speed.
        if last is None or at - last[0] > 1_000_000 or len(where) != len(last[1]):
            last = (at, where)
            continue
        if at - last[0] < 80_000:
            continue
        fast = max(abs(math.degrees(b - a)) for a, b in zip(last[1], where)) / ((at - last[0]) / 1e6)
        for tenth in range(last[0] // STEP, at // STEP + 1):
            fastest[tenth] = max(fastest.get(tenth, 0.0), fast)
        last = (at, where)
    return fastest


def table(folder, clips):
    offset = None
    begins, played = {}, set()
    for header, body in messages(folder, "hearing_turn"):
        turn = json.loads(body)
        offset = header["at_unix_ms"] - header["at_us"] / 1_000
        if turn.get("state") == "speaking":
            begins.setdefault(turn["line"], turn["since_us"])
    if offset is None:
        sys.exit(f"{os.path.basename(folder)}: no line in hearing_turn")
    for _, body in messages(folder, "speaker_played"):
        piece = json.loads(body)
        if piece.get("level", 0) > 0.03 and "start_us" in piece:
            played.update(range(piece["start_us"] // STEP, piece["end_us"] // STEP + 1))
    fastest = speeds(folder, offset)
    quiet = lambda tenth: not any(a - 300 <= tenth * STEP / 1_000 + offset <= b + 1_200 for a, b in clips)
    # A pause between two words is still its talk.
    talk = {tenth for tenth in played if quiet(tenth) and tenth in fastest}
    lines = []
    for since in begins.values():
        tenth = since // STEP
        near = range(tenth - 3, tenth + 2)
        if quiet(tenth) and any(t in played for t in near) and any(t in fastest for t in near):
            lines.append(max(fastest.get(t, 0.0) for t in near))
    # What a minute of talk is counted as has to be looked at as a line is: by the fastest from 0.3 s before to 0.1 s behind.
    around = [max(fastest.get(t, 0.0) for t in range(tenth - 3, tenth + 2)) for tenth in talk]
    return [(name, sum(low <= fast < high for fast in around) / 600, sum(low <= fast < high for fast in lines)) for low, high, name in BANDS]


def show(name, rows):
    print(f"\n{name}\n| its fastest joint, degrees a second | minutes of its voice | lines nobody said | a minute |\n|---|---:|---:|---:|")
    for band, minutes, lines in rows:
        print(f"| {band} | {minutes:.1f} | {lines} | {lines / minutes:.1f} |" if minutes else f"| {band} | 0 | {lines} | |")


def test():
    import base64

    def put(folder, name, rows, ahead=0):
        with gzip.open(f"{folder}/{name}.jsonl.gz", "wt") as file:
            for at, body in rows:
                file.write(json.dumps(dict(header=dict(at_us=at, at_unix_ms=1_000_000 + (at + ahead) // 1_000), payload_b64=base64.b64encode(json.dumps(body).encode()).decode())) + "\n")
    with tempfile.TemporaryDirectory() as folder:
        put(folder, "speaker_played", [(n * 20_000, dict(start_us=n * 20_000, end_us=n * 20_000 + 20_000, level=0.5)) for n in range(6_000)])
        # Two minutes of talk; in the second one a joint goes to and fro at 80 degrees a second.
        def where(t):
            return 0.0 if t < 60 else math.radians(80 * abs((t - 60) % 2 - 1))
        put(folder, "body_joint_states", [(n * 80_000 - 7_000_000_000, dict(position=[0.1, where(n * 0.08)])) for n in range(1_501)], ahead=7_000_000_000)
        turn = lambda line, at: (int(at * 1e6), dict(line=line, state="speaking", since_us=int(at * 1e6)))
        put(folder, "hearing_turn", [turn("a", 20.05), turn("b", 70.55), turn("c", 80.55), turn("d", 95.55), turn("e", 130.0)])
        rows = table(folder, [(1_095_000, 1_096_000)])
    stands, _, _, fast = rows
    # The fourth is a clip's, the fifth began when the lamp had been silent for long.
    assert stands[2] == 1 and fast[2] == 2, rows
    assert 0.9 < stands[1] < 1.1 and 0.85 < fast[1] < 1.05, rows
    show("made up", rows)
    print("OK")


def main(cases, *folders):
    with (gzip.open if cases.endswith(".gz") else open)(cases, "rt") as stream:
        clips = [(c["from"], c["to"]) for line in stream for c in json.loads(line).get("said") or [] if c.get("from") and c.get("to")]
    together = [[name, 0.0, 0] for *_, name in BANDS]
    for folder in folders:
        rows = table(folder, clips)
        show(os.path.basename(folder.rstrip("/")), rows)
        for whole, (_, minutes, lines) in zip(together, rows):
            whole[1] += minutes
            whole[2] += lines
    if len(folders) > 1:
        show("together", together)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*sys.argv[1:]) if len(sys.argv) > 2 else sys.exit(__doc__)
