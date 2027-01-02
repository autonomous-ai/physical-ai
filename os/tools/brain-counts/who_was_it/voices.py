"""voices.py cut | tell: the voice's half of "who was it" for Look-up's own questions (21683e1bb1): how near each sentence is to each of the four who were introduced. AMI, CC BY 4.0, the microphone on the table (SDM1) alone.
cut: their seconds are cut out of the whole recordings, Array1-01, from the corpus' own mirror. tell: writes voices.tsv, numbers alone, no name decided."""
import collections, glob, io, os, sys
W = os.environ['WHO'] + '/'; D = os.environ['AMI'] + '/'; sys.path.insert(0, D + 'py')
import numpy as np, pyarrow.parquet as pq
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

def table(name):
    lines = [l.rstrip('\n').split('\t') for l in open(W + name) if not l.startswith('#')]
    return [dict(zip(lines[0], l)) for l in lines[1:]]
A = table('look_asked.tsv')
# Each introduction twice: its first 10 s and its first 60 s, to the second. What's left of a piece counts from 1 s on, as a shorter one says little of a voice.
I = []
for r in table('look_introduced.tsv'):
    for s in (10, 60):
        upto = min(float(r['ends']), float(r['begins']) + s - float(r['seconds_before']))
        if upto - float(r['begins']) >= .995: I.append({**r, 'ends': f'{upto:.2f}', 'by': s})
if sys.argv[1:] == ['cut']:
    import wave
    sound = {}
    for m in sorted({r['meeting'] for r in I + A}):
        with wave.open(W + f'full/{m}.wav') as v:
            assert (v.getframerate(), v.getnchannels(), v.getsampwidth()) == (16000, 1, 2); sound[m] = np.frombuffer(v.readframes(v.getnframes()), '<i2')
    # The same sentences as the copy cut by sentence has them: are the two clocks one?
    raw = np.fromfile(W + 'pieces.raw', '<i2'); apart = collections.defaultdict(list)
    for l, s in zip(open(W + 'pieces.tsv'), open(W + 'starts.tsv')):
        l, s = l.split('\t'), s.split()
        if l[5] in sound and len(apart[l[5]]) < 12 and float(l[6]) > 2:
            x = raw[int(l[7]):int(l[7]) + 32000].astype(float); at0 = round(float(s[0]) * 16000); y = sound[l[5]][max(0, at0 - 8000):at0 + 40000].astype(float); n = 1 << 17
            c = np.fft.irfft(np.fft.rfft(y, n) * np.conj(np.fft.rfft(x, n)), n)[:len(y) - len(x)]; k = int(c.argmax()); e = np.linalg.norm(x) * np.linalg.norm(y[k:k + len(x)])
            apart[l[5]].append((k - min(8000, at0), c[k] / e))
    print({m: (f'{np.median([a for a, _ in v]) / 16:.0f} ms', f'{np.median([c for _, c in v]):.2f}') for m, v in apart.items()})
    at, short = 0, 0
    with open(W + 'look.raw', 'wb') as raw, open(W + 'look_jobs.tsv', 'w') as jobs:
        for r in I + A:
            a, b = round(float(r['begins']) * 16000), round(float(r['ends']) * 16000); x = sound[r['meeting']][a:b]; short += len(x) < b - a
            raw.write(x.tobytes()); jobs.write(f'{at}\t{len(x)}\n'); at += len(x)
    import json; secs = collections.defaultdict(float)
    for r in I: secs[r['person'], r['by']] += float(r['ends']) - float(r['begins'])
    print('introduced with less than 9 of 10 s, or 54 of 60:', {f'{p} by {s}': round(v) for (p, s), v in secs.items() if v < .9 * s})
    print(len(I), 'and', len(A), 'pieces;', round(at / 16000), 's; cut off by the end:', short)
else:
    P = np.fromfile(W + 'look.f32', '<f4').reshape(-1, 192); long = np.linalg.norm(P, axis=1, keepdims=True); P = P / np.maximum(long, 1e-9)
    unit = lambda x: x / max(np.linalg.norm(x), 1e-9); known = collections.defaultdict(list)
    for r, p in zip(I, P): known[r['table' if 'table' in r else 'group'], r['person'], r['by']].append(p)
    near = lambda r, q, s, p: f"{float(unit(np.mean(known[r['table'], q, s], axis=0)) @ p):.4f}" if p.any() else '-'
    assert P.any(1).all(), 'a piece without a print'
    with open(W + 'voices.tsv', 'w') as out:
        out.write('# AMI Meeting Corpus, CC BY 4.0; written by voices.py for the questions of 21683e1bb1. near: the cosine of two voice prints, the whole sentence against the mean of what they were introduced with.\n')
        out.write('question\tintroduced\t' + '\t'.join(f'person{n}\tnear{n}' for n in range(1, 5)) + '\n')
        for r, p in zip(A, P[len(I):]):
            for s in (10, 60):
                its = sorted(k[1] for k in known if k[0] == r['table'] and k[2] == s); assert len(its) == 4
                out.write(f"{r['question']}\t{s}\t" + '\t'.join(f"{q}\t{near(r, q, s, p)}" for q in its) + '\n')
