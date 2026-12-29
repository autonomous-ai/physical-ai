"""kept_lines.py FOLDER…: lines of a sleeping lamp whose ears opened and that were never told with words: how each ended on hearing/line (no words: none are there)."""
import sys, os, collections; src = open('put_to_sleep.py').read(); exec(src[:src.index('for d in sys.argv')])
for d in sys.argv[1:]:
    d = os.path.expanduser(d); L = {}; A = None; C = collections.Counter(); W = []
    for at, t, b in sorted(rows(d, ('gate/senses', 'hearing/line')), key=lambda m: m[0]):
        if t == 'gate/senses': A = b.get('why')
        elif b.get('line'):
            x = L.setdefault(b['line'], dict(t=at, a=A, w=0, end=None)); x['w'] |= bool(b.get('words')); x['a'] = x['a'] or (A if A == 'like_its_name' else None)
            if b.get('final'): x['end'] = {k: v for k, v in b.items() if k in ('words_unknown', 'had_others', 'again', 'others')}
    for l, x in L.items():
        if x['a'] in ('like_its_name', 'put_to_sleep') and not x['w']: C[str(x['end'])] += 1; W.append(f(x['t']))
    print(os.path.basename(d), dict(C), W)
