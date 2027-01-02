"""turns.py cut | tell: the voice's word for Look-up's turns.tsv (e0b8f8874c): how near each turn is to each of the four of that group, introduced with their first 10 s. As voices.py; AMI, CC BY 4.0, Array1-01.
line, lead: as in who.py, "the whole sentence", by the turn's length, unchanged. heard_before: how many of the turn's seconds lie within those 10 s of somebody; such a turn is known too easily."""
import collections, os, sys, wave
W = os.environ['WHO'] + '/'; sys.path.insert(0, os.environ['AMI'] + '/py')
import numpy as np
LINES = {'under 1.2 s': (0.3304, 0.0509), 'to 3 s': (0.4413, 0.0222), 'longer': (0.5121, 0.0136)}
def table(name):
    lines = [l.rstrip('\n').split('\t') for l in open(W + name) if not l.startswith('#')]
    return [dict(zip(lines[0], l)) for l in lines[1:]]
T, I = table('look_turns.tsv'), []
for r in table('look_introduced.tsv'):
    upto = min(float(r['ends']), float(r['begins']) + 10 - float(r['seconds_before']))
    if upto - float(r['begins']) >= .995: I.append({**r, 'ends': f'{upto:.2f}'})
if sys.argv[1:] == ['cut']:
    at, sound = 0, {}
    with open(W + 'turns.raw', 'wb') as raw, open(W + 'turns_jobs.tsv', 'w') as jobs:
        for r in I + T:
            if r['meeting'] not in sound:
                with wave.open(W + f"full/{r['meeting']}.wav") as v: sound[r['meeting']] = np.frombuffer(v.readframes(v.getnframes()), '<i2')
            a, b = (round(float(r[k]) * 16000) for k in ('begins', 'ends')); x = sound[r['meeting']][a:b]; assert len(x) == b - a
            raw.write(x.tobytes()); jobs.write(f'{at}\t{len(x)}\n'); at += len(x)
    print(len(I), 'pieces to introduce them,', len(T), 'turns')
else:
    P = np.fromfile(W + 'turns.f32', '<f4').reshape(-1, 192); assert len(P) == len(I) + len(T) and P.any(1).all()
    unit = lambda x: x / np.linalg.norm(x, axis=-1, keepdims=True); P, known = unit(P), collections.defaultdict(list)
    for r, p in zip(I, P): known[r['group'], r['person']].append(p)
    say = collections.Counter()
    with open(W + 'voices-of-turns.tsv', 'w') as out:
        out.write('# AMI Meeting Corpus, CC BY 4.0; written by turns.py for the turns of e0b8f8874c. near: as in voices.tsv, introduced with 10 s. heard_before: seconds of the turn that lie within those 10 s.\n')
        out.write('turn\t' + '\t'.join(f'person{n}\tnear{n}' for n in range(1, 5)) + '\tline\tlead\theard_before\n')
        for r, p in zip(T, P[len(I):]):
            a, b = float(r['begins']), float(r['ends']); s = b - a; line, lead = LINES['under 1.2 s' if s < 1.2 else 'to 3 s' if s <= 3 else 'longer']
            v = [(float(unit(np.mean(known[r['group'], q], axis=0)) @ p), q) for q in sorted(k[1] for k in known if k[0] == r['group'])]; assert len(v) == 4
            before = sum(max(0., min(b, float(i['ends'])) - max(a, float(i['begins']))) for i in I if i['meeting'] == r['meeting'])
            out.write(r['turn'] + ''.join(f'\t{q}\t{x:.4f}' for x, q in v) + f'\t{line}\t{lead}\t{before:.2f}\n')
            o = sorted(v, reverse=True); named = o[0][1] if o[0][0] >= line and o[0][0] - o[1][0] >= lead else None
            say['heard before' if before > .1 else 'new', 'right' if named == r['person'] else 'not sure' if named is None else 'wrong'] += 1
    print(dict(say))
