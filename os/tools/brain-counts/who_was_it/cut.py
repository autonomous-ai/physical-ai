"""cut.py: from the free AMI meetings (CC BY 4.0), the microphone on the table alone: who was introduced, and who is asked about. No print, no count.
Introduced in a group's first meeting: a person's sentences in order, up to 60 s of them (the first 10 s are told apart). Asked: ten sentences each of their third meeting ("c", else the last), drawn by lot.
A sentence in which others speak for over a tenth is left out. Written: pieces.raw (16 kHz s16) and pieces.tsv: group, site, part, kind, person, meeting, seconds, first sample, samples, seconds of them before."""
import collections, glob, io, os, random, sys, wave, zlib
W = os.environ['WHO'] + '/'; D = os.environ['AMI'] + '/'; sys.path.insert(0, D + 'py')
import numpy as np, pyarrow.parquet as pq
TWELVE, LEAST_S, MOST_S, KNOWN_S, ASKED = ('ES2011', 'IS1008', 'TS3004'), .5, 10., 60., 10
def samples(b):
    """One channel at 16 kHz, floats or 16 bit, as 16 bit."""
    assert b[:4] == b'RIFF' and b[8:12] == b'WAVE'
    at, kind = 12, None
    while at <= len(b) - 8:
        name, size = b[at:at + 4], int.from_bytes(b[at + 4:at + 8], 'little')
        if name == b'fmt ':
            kind = tuple(int.from_bytes(b[at + 8 + o:at + 8 + o + n], 'little') for o, n in ((0, 2), (2, 2), (4, 4), (14, 2)))
        if name == b'data':
            x = b[at + 8:at + 8 + size]
            if kind == (3, 1, 16000, 32): return (np.clip(np.frombuffer(x[:len(x) // 4 * 4], '<f4'), -1, 1) * 32767).round().astype('<i2')
            assert kind == (1, 1, 16000, 16), kind
            return np.frombuffer(x[:len(x) // 2 * 2], '<i2')
        at += 8 + size + size % 2
    raise ValueError('no sound in it: ' + repr(b[:80]) + str(len(b)))
files = sorted(glob.glob(D + 'hf-train/*.parquet') + glob.glob(D + 'hf/*.parquet'))
rows = []
for n, f in enumerate(files):
    for i, r in enumerate(pq.read_table(f, columns=['meeting_id', 'speaker_id', 'begin_time', 'end_time']).to_pylist()):
        if r['meeting_id'][:2] in ('ES', 'IS', 'TS'):
            rows.append((r['meeting_id'], r['speaker_id'], r['begin_time'], r['end_time'], n, i))
by = collections.defaultdict(list)
for r in rows: by[r[0]].append(r)
def alone(r):
    a, b = r[2], min(r[3], r[2] + MOST_S)
    return sum(max(0, min(o[3], b) - max(o[2], a)) for o in by[r[0]] if o[1] != r[1]) <= .1 * (b - a)
groups = sorted({m[:6] for m in by}); rest = [g for g in groups if g not in TWELVE]
# Set before anything is looked at: by lot, nine of the 29 others to draw the line on.
lot = random.Random(20270102); setting = set(lot.sample(rest, 9))
part = {g: 'twelve' if g in TWELVE else 'setting' if g in setting else 'counted' for g in groups}
want = {}
for g in groups:
    ms = sorted(m for m in by if m[:6] == g); first = ms[0]; later = g + 'c' if g + 'c' in ms and g + 'c' != first else ms[-1]
    for p in sorted({r[1] for r in by[first]} & {r[1] for r in by[later]}):
        had = 0.
        for r in sorted((r for r in by[first] if r[1] == p), key=lambda r: r[2]):
            s = min(r[3] - r[2], MOST_S)
            if s < 1.2 or not alone(r): continue
            want[r[4], r[5]] = (g, 'known', p, first, had); had += s
            if had >= KNOWN_S: break
        its = [r for r in by[later] if r[1] == p and r[3] - r[2] >= LEAST_S and alone(r)]
        for r in random.Random(zlib.crc32((g + p).encode())).sample(its, min(ASKED, len(its))): want[r[4], r[5]] = (g, 'asked', p, later, 0.)
print(len(groups), 'groups;', collections.Counter(part.values()), len(want), 'pieces'); at = empty = 0
with open(W + 'pieces.raw', 'wb') as raw, open(W + 'pieces.tsv', 'w') as out:
    for n, f in enumerate(files):
        mine = {i: w for (k, i), w in want.items() if k == n}
        if not mine: continue
        i = 0
        for b in pq.ParquetFile(f).iter_batches(200, columns=['audio']):
            for r in b.to_pylist():
                w = mine.get(i); i += 1
                if not w: continue
                x = samples(r['audio']['bytes'])[:int(MOST_S * 16000)]
                if len(x) < LEAST_S * 16000: empty += 1; continue
                raw.write(x.tobytes()); g, kind, p, m, had = w
                out.write('\t'.join(map(str, (g, g[:2], part[g], kind, p, m, f'{len(x)/16000:.2f}', at, len(x), f'{had:.1f}'))) + '\n'); at += len(x)
print(round(at / 16000 / 60), 'minutes;', empty, 'without sound, left out')
