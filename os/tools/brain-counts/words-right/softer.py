"""How much softer is a line than an earlier one, of the same person and of somebody else, at one microphone in a room? (Builder 4 on #13080, 8167537150)

  softer.py FOLDER      with NAME.wav, 16 kHz mono, and NAME.tsv: begin, end in s, who, how many words. Nine public meetings (AMI) here. No words, no names are printed.

The sound has to be the microphone on the TABLE (AMI: NAME.Array1-01.wav, CC BY 4.0). With the headsets' everybody is near, and it says nothing: a line then stands
35 to 50 dB over the room, at the table 12 to 19.

A line: one person's words with less than 0.6 s between them and nobody else at the same time. Its level: the loudest 0.1 s, as `hearing/line` has it (`over_room_db`).
Each line of a second and more is "the call" once, and each line in the two minutes behind it is held against it. How sure that is goes by whole meetings, not by pairs.
"""
import array, collections, glob, math, os, random, statistics, sys, wave

STEP = 1_600


def levels(path):
    with wave.open(path) as sound:
        assert sound.getframerate() == 16_000 and sound.getnchannels() == 1
        samples = array.array("h", sound.readframes(sound.getnframes()))
    return [10 * math.log10(sum(x * x for x in samples[k:k + STEP:2]) / (STEP // 2) + 1) for k in range(0, len(samples) - STEP, STEP)]


def lines(path):
    rows = sorted((float(a), float(b), who, int(n)) for a, b, who, n in (l.rstrip("\n").split("\t")[:4] for l in open(path)))
    out = []
    for a, b, who, n in rows:
        if out and out[-1][2] == who and a - out[-1][1] < 0.6:
            out[-1] = (out[-1][0], max(b, out[-1][1]), who, out[-1][3] + n)
        else:
            out.append((a, b, who, n))
    alone = lambda l: not any(o is not l and o[2] != l[2] and o[0] < l[1] and l[0] < o[1] for o in out)
    return [l for l in out if alone(l) and l[1] - l[0] >= 0.25]


def main(folder):
    pairs, quiet = collections.defaultdict(list), []
    for path in sorted(glob.glob(os.path.join(folder, "*.wav"))):
        name, db = os.path.basename(path)[:-4], levels(path)
        floor = sorted(db)[len(db) // 10]
        said = [(a, b, who, max(db[int(a * 10):max(int(a * 10) + 1, int(b * 10))], default=None)) for a, b, who, _ in lines(path[:-4] + ".tsv")]
        said = [s for s in said if s[3] is not None]
        by = collections.defaultdict(list)
        for s in said:
            by[s[2]].append(s[3])
        quiet.append((name, len(said), len(by), statistics.median(s[3] for s in said) - floor, sorted(round(statistics.median(v) - statistics.median(s[3] for s in said), 1) for v in by.values() if len(v) > 9)))
        for call in said:
            if call[1] - call[0] < 1:
                continue
            for s in said:
                if 0 < s[0] - call[1] < 120:
                    pairs[name].append((s[2] == call[2], s[1] - s[0], s[3] - call[3]))
    for name, n, people, over, each in quiet:
        print(f"{name}: {n} lines alone, {people} people, {over:.0f} dB over the room in the middle; each one against the middle of all, dB: {each}")
    for least, most, label in ((0.25, 0.7, "under 0.7 s"), (0.7, 1.2, "0.7 to 1.2 s"), (1.2, 2.0, "1.2 to 2 s"), (2.0, 999, "2 s and more"), (0.25, 999, "all")):
        print(f"\n{label}\n| softer than the call by | the same person | somebody else | so many times likelier somebody else |\n|---|---:|---:|---:|")
        for db in (5, 8, 11):
            share, spread = {}, []
            some = {name: [p for p in ps if least <= p[1] < most] for name, ps in pairs.items()}
            for same in (True, False):
                of = [p[2] <= -db for ps in some.values() for p in ps if p[0] == same]
                share[same] = (sum(of), len(of))
            chance = random.Random(3)
            for _ in range(400):
                pick = [p for name in (chance.choice(list(some)) for _ in some) for p in some[name]]
                a, b = ([p[2] <= -db for p in pick if p[0] == same] for same in (True, False))
                if a and b and sum(a):
                    spread.append((sum(b) / len(b)) / (sum(a) / len(a)))
            spread.sort()
            rate = lambda x: x[0] / max(1, x[1])
            if not spread:
                raise SystemExit("too few meetings to say how sure it is")
            print(f"| {db} dB | {100 * rate(share[True]):.0f} of 100 ({share[True][1]}) | {100 * rate(share[False]):.0f} of 100 ({share[False][1]}) | {rate(share[False]) / max(1e-9, rate(share[True])):.1f}, by meetings {spread[len(spread) // 20]:.1f} to {spread[-len(spread) // 20]:.1f} |")


if __name__ == "__main__":
    main(sys.argv[1])
