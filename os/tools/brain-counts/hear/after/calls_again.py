"""calls_again.py DAY[,HH:MM-HH:MM]…: somebody calls, the lamp lets it go, do they call again? A miss = a line let go (last settled verdict) in which something like its name was heard (0.6 and more). Behind it within 30 and 60 s: another such sound in a later line, and whether that one was taken.
Beside it the same for lines let go with no such sound at all: what follows by itself while people talk. The difference is what a repeated call adds, at most. Counts and times only, no word."""
import sys, os, re, collections
from bare_greeting import find, LAMP
from lines import messages
def day(path, a, z):
    L, V, H = {}, {}, []
    for at, t, b in messages(path, ('hearing/line', 'call/verdict', 'name/heard')):
        if not a <= at <= z: continue
        if t == 'hearing/line':
            x = L.setdefault(b['line'], [at, at, '']); x[1] = at; x[2] = b.get('words') or x[2]
        elif t == 'call/verdict':
            if b.get('settled'): V[b['line']] = b.get('called') or {}
        else: H.append((at - (b.get('ago_ms') or 0), b.get('score') or 0))
    out = []
    for l, (s, e, w) in sorted(L.items(), key=lambda x: x[1][0]):
        if l not in V or not w.strip(): continue
        out.append(dict(s=s, e=e, n=len(w.split()), top=max([v for at, v in H if s - 1500 <= at <= e], default=0), open=bool(V[l].get('open')), why=V[l].get('why'), lamp=bool(LAMP.search(w))))
    return out
def tell(R, mark=.6):
    for name, pick in (('sounded like its name, let go', lambda x: not x['open'] and x['top'] >= mark), ('  of these up to 4 words', lambda x: not x['open'] and x['top'] >= mark and x['n'] <= 4), ('no such sound, let go', lambda x: not x['open'] and x['top'] < .1), ('  of these up to 4 words', lambda x: not x['open'] and x['top'] < .1 and x['n'] <= 4)):
        for sec in (30, 60):
            n = again = taken = byname = 0
            for i, x in enumerate(R):
                if not pick(x): continue
                n += 1; f = [y for y in R[i + 1:i + 60] if y['s'] - x['e'] <= sec * 1000]
                again += any(y['top'] >= mark for y in f); taken += any(y['open'] and y['top'] >= mark for y in f); byname += any(y['open'] and y['lamp'] for y in f)
            print(f"{name:32} {n:5} | within {sec} s: another such sound {again:4} ({100 * again / max(1, n):4.1f}) | and it was taken {taken:3} ({100 * taken / max(1, n):4.1f}) | taken with 'lamp' written {byname:3} ({100 * byname / max(1, n):4.1f})")
if __name__ == '__main__':
    R = []
    for p in sys.argv[1:]: R += day(os.path.expanduser(p), 0, 9e15)
    print('lines with a verdict', len(R)); tell(R)
    for k in (2, 3):   # that many let-go lines with such a sound within half a minute, counted once: the next only behind the end of the one before
        n = hit = named = 0; till = 0; M = [x for x in R if not x['open'] and x['top'] >= .6]
        for i in range(len(M) - k + 1):
            if M[i]['s'] < till or M[i + k - 1]['s'] - M[i]['s'] > 30_000: continue
            till = M[i + k - 1]['e']; n += 1; near = [y for y in R if y['open'] and 0 <= y['s'] - till <= 60_000]; hit += bool(near); named += any(y['lamp'] for y in near)
        print(f"{k} of them in half a minute: {n} times that day | a call taken within the minute behind {hit}, with 'lamp' written {named}")
