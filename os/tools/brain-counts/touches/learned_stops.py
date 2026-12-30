"""A joint that stopped short of its goal twice at one place is taken for one that can't go farther (`pai-body`, "kept as how far it goes"). A head that only
sticks may be taught such a stop by its own friction. How often, and in which joint?

    python3 -B -I learned_stops.py JOURNAL... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I learned_stops.py --test

JOURNAL: what `journalctl` wrote of `pai-body`, also packed, as for `stop_word_asked.py`. Nothing is started. It prints counts, times and motor counts.

- **Kept:** `stops at A short of its goal B: kept as how far it goes until it is seen past it, the arm moves or 5 min pass`. Each is one; the same place within
  five minutes of the last isn't a new one.
- **How far short,** in counts, and **where:** a real end of the way is one place over the whole day, friction stops it anywhere. So: how many places, 20 counts
  apart or more, in each joint.
- **Resistance:** `met resistance`, beside it, by the growth of its three counts (pitch, roll, base).

**Bar, set before any run (30 Dec 2026):** for the head's pitch 0 kept stops in ten hours, and what #13202 leaves over on the bench ("stays there") is the bench's
alone. One or more, and it belongs in the mend."""
import argparse, collections, os, re, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stop_word_asked import clock, lines, seconds, within  # noqa: E402

KEPT = re.compile(r"pai-body: step \d+ (\S+) stops at (\d+) short of its goal (\d+): kept as how far it goes")
MET = re.compile(r"pai-body: step \d+ met resistance and stopped pushing; so far \[(\d+), (\d+), (\d+)\]")
JOINTS = ("wrist_pitch", "wrist_roll", "base_yaw")  # As the body counts them; from nought again when it begins anew.
APART, AGAIN_S = 20, 300


def read(texts, first=None, last=None):
    kept, met, seen, whole, so_far = [], collections.Counter(), {}, 0, None
    for text in texts:
        if "pai-body" not in text or not within(at := clock(text), first, last):
            continue
        whole += 1
        if found := KEPT.search(text):
            joint, where, goal = found[1], int(found[2]), int(found[3])
            before = seen.get(joint)
            if before is None or at is None or abs(before[1] - where) >= APART or (at - before[0]) % 86400 > AGAIN_S:
                kept.append((at, joint, where, goal))
            seen[joint] = (at or 0, where)
        elif found := MET.search(text):
            now = [int(n) for n in found.groups()]
            for joint, n, before in zip(JOINTS, now, so_far or now):
                met[joint] += n - before if n >= before else n
            so_far = now
    return kept, met, whole


def places(of):
    spots = []
    for where in sorted(of):
        if not spots or where - spots[-1] >= APART:
            spots.append(where)
    return len(spots)


def show(kept, met, whole):
    print(f"{whole} lines of pai-body")
    if not whole:
        print("nothing of pai-body in it: no verdict")
        return None
    print("| joint | stops kept | short of its goal, middle and most | places | met resistance |\n|---|---:|---:|---:|---:|")
    for joint in sorted({j for _, j, *_ in kept} | set(met)):
        short = sorted(abs(where - goal) for _, j, where, goal in kept if j == joint)
        print(f"| {joint} | {len(short)} | {f'{short[len(short) // 2]}, {short[-1]}' if short else '–'} | {places([w for _, j, w, _ in kept if j == joint])} | {met[joint]} |")
    for at, joint, where, goal in kept[:20]:
        print(f"    {'?' if at is None else f'{at // 3600:02}:{at // 60 % 60:02}:{at % 60:02}'} {joint} at {where}, asked to {goal}")
    pitch = sum("pitch" in joint for _, joint, *_ in kept)
    print(f"\nthe head's pitch: {pitch} kept; bar 0: {'held' if not pitch else 'MISSED'}")
    return pitch == 0


def test():
    line = lambda s, joint, at, goal: f"Dec 30 08:{s // 60:02}:{s % 60:02} lamp pai-body[9]: pai-body: step {s} {joint} stops at {at} short of its goal {goal}: kept as how far it goes until it is seen past it, the arm moves or 5 min pass"  # noqa: E731
    kept, met, whole = read([line(1, "wrist_pitch", 1986, 1932), line(60, "wrist_pitch", 1988, 1930), line(120, "wrist_pitch", 2040, 1990), line(700, "wrist_pitch", 2041, 1990), line(800, "base_yaw", 1800, 1760),
                             *(f"Dec 30 08:14:0{n} lamp pai-body[9]: pai-body: step 5 met resistance and stopped pushing; so far {so}; positions [1, 2, 3] loads [4, 5, 6]" for n, so in enumerate(([7, 1, 0], [9, 1, 0], [1, 0, 0]))), "Dec 30 08:15:00 lamp pai-mind[7]: other"])
    assert [(j, w) for _, j, w, _ in kept] == [("wrist_pitch", 1986), ("wrist_pitch", 2040), ("wrist_pitch", 2041), ("base_yaw", 1800)], kept
    assert places([1986, 2040, 2041]) == 2 and +met == {"wrist_pitch": 3} and whole == 8
    assert show(kept, met, whole) is False and show([], met, 5) is True and show([], met, 0) is None
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser()
    ask.add_argument("files", nargs="*")
    ask.add_argument("--from", dest="first", type=seconds)
    ask.add_argument("--to", dest="last", type=seconds)
    ask.add_argument("--test", action="store_true")
    said = ask.parse_args()
    if said.test:
        sys.exit(test())
    show(*read(lines(said.files), said.first, said.last))
