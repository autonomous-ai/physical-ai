"""Of the lines the judge took by their words (settled, open, for_me): which it let go again by the better reader's words, and to which the lamp said something. took_and_kept.py RECORD JOURNAL [-v]
Line ids, times and codes alone, no word."""
import sys, re, collections, datetime
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
V, L, S = collections.OrderedDict(), {}, collections.defaultdict(list)
norm = lambda w: re.sub(r'[^\w ]', '', w.lower()).split()
for at, t, b in messages(sys.argv[1], ('hearing/line', 'call/verdict', 'voice/line')):
    if t == 'call/verdict': V.setdefault(b['line'], []).append((at, b))
    elif t == 'hearing/line' and b.get('final'): L.setdefault(b['line'], []).append((at, (b.get('words') or '').strip(), b.get('again')))
    elif t == 'voice/line':
        for k in ('line', 'cause_id', 'answers', 'to_line', 'cause'):
            if isinstance(b.get(k), str): S[b[k]].append((at, bool((b.get('text') or b.get('words') or '').strip())))
J = collections.defaultdict(list)
for l in open(sys.argv[2], errors='replace'):
    m = re.search(r'line (\S+?):? (was said to: \w+|its better words are for somebody else|called by \w+)', l)
    if m: J[m[1].rstrip(',')].append(m[2])
took = [l for l, v in V.items() if next((b for _, b in v if b.get('settled')), {'called': {}})['called'].get('open') and next(b for _, b in v if b.get('settled'))['called'].get('why') == 'for_me']
C = collections.Counter(); keys = collections.Counter()
for l in took:
    v = [b for _, b in V[l]]; last = v[-1]; keys.update(k for b in v for k in b); W = L.get(l, []); q = W[0][1] if W else ''; e = W[-1][1] if W else ''
    let = 'its better words are for somebody else' in J[l] or not last['called'].get('open') or (last.get('said_to') not in (None, 'lamp', 'not_known'))
    words = 'none in the better' if W and not e else 'the same' if norm(q) == norm(e) else 'others'
    C[words, 'let go' if let else 'kept'] += 1
    if '-v' in sys.argv: print(l, T(V[l][0][0]), '| better words:', words, '|', 'LET GO' if let else 'kept', '| said_to', last.get('said_to'), '| judge:', ' > '.join(x.replace('was said to: ', '') for x in J[l] if 'said to' in x), '| voice', len(S[l]), any(w for _, w in S[l]))
print(len(took), 'taken'); [print(n, k) for k, n in sorted(C.items())]; print(dict(keys)); print('voice linked by', len(S))
