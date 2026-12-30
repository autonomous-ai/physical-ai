"""their_clips.py RECORD TIMES: did our lamp hear the clips that another team played to another lamp? TIMES: a file with one clip a line, "epoch-seconds name" (their own play log).
A clip is heard if a line of ours begins 0.3 s before to 1.2 s behind its start. The same clips moved by 11, 23 and 37 s, both ways, say what chance gives. Prints times, line numbers and counts, never a word. For counting alone, not for the lamp."""
import sys, os, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a).strftime('%H:%M:%S')
def near(on, t): return [l for a, l in on if -0.3 <= a - t <= 1.2]
def test():
    on = [(100.5, 'a'), (200.0, 'b')]; assert near(on, 100) == ['a'] and near(on, 200.2) == ['b'] and near(on, 150) == [] and near(on, 98) == []; print('test ok')
if __name__ == '__main__':
    if sys.argv[1:] == ['--test']: test(); sys.exit()
    C = [(float(x.split()[0]), x.split()[1]) for x in open(sys.argv[2]) if x.strip()]; L, V = {}, {}
    for at, t, b in messages(os.path.expanduser(sys.argv[1]), ('hearing/line', 'call/verdict')):
        if t == 'hearing/line': L.setdefault(b['line'], at / 1000)
        elif b.get('settled'): V[b['line']] = (b.get('called') or {}).get('open')
    on = sorted((a, l) for l, a in L.items()); hit = 0
    for t, n in C:
        q = near(on, t); hit += bool(q); print(T(t), n, *[f'{l[-8:]} {L[l] - t:+.2f} s {"TAKEN" if V.get(l) else "not taken"}' for l in q] or ['-'])
    print(f'heard {hit} of {len(C)}; by chance', *[sum(bool(near(on, t + s)) for t, _ in C) for s in (-37, -23, -11, 11, 23, 37)])
