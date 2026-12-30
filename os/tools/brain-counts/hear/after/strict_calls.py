"""strict_calls.py [-v] RUN… : calls by name taken, strictly: a taken line (last settled verdict) counts only if it was called by its name while the call was said, or carries at least half of the question's own words. Beside it: taken only by another line. Names every case that isn't plain; what was said and answered only with -v. Needs `lines.py` beside it, nothing else."""
import sys, os, re, gzip, json, collections, datetime, base64
from lines import messages
N = re.compile(r"^\W*((hey|hi|hello|ok|okay)\W+)?lamp\b\W*", re.I); f = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
STOPW = set('the a an is are to of in on it what how who which do does did with me you i and for'.split()); num = {'17': 'seventeen', '4': 'four', '25': 'twenty'}
W = lambda s: {num.get(w, w) for w in re.findall(r"[a-z0-9]+", s.lower())} - STOPW
def read(p):  # the lamp's own files of a play, or its bus file, in the order they were sent
    p = os.path.expanduser(p)
    if os.path.isfile(p): yield from messages(p, TT); return
    if os.path.exists(p + '/bus.jsonl.gz'): yield from messages(p + '/bus.jsonl.gz', TT); return
    A = []
    for t in TT:
        q = p + '/lamp/' + t.replace('/', '_') + '.jsonl'; q = q if os.path.exists(q) else q + '.gz'
        if not os.path.exists(q): continue
        for l in (gzip.open(q, 'rt') if q.endswith('gz') else open(q)):
            j = json.loads(l)
            if 'payload_b64' in j: A.append((j['header']['at_unix_ms'], t, json.loads(base64.b64decode(j['payload_b64']))))
    yield from sorted(A, key=lambda x: x[0])
TT = ('hearing/line', 'call/verdict', 'voice/line')
V = '-v' in sys.argv
for r in [x for x in sys.argv[1:] if x != '-v']:
    d = os.path.expanduser(r); p = d + '/cases.jsonl'; p = p if os.path.exists(p) else p + '.gz'
    C = [json.loads(l) for l in (gzip.open(p, 'rt') if p.endswith('gz') else open(p))]; L = {}; A = collections.defaultdict(list)
    for at, t, b in read(r):
        if t == 'voice/line': A[b.get('answers')].append((at, b.get('text'))); continue
        i = b.get('line')
        if not i: continue
        x = L.setdefault(i, dict(id=i, t=at, w=[], v=None)); x['last'] = at
        if t == 'hearing/line' and b.get('words'): x['w'].append(b['words'])
        elif t == 'call/verdict' and b.get('settled'): x['v'] = b; x['at'] = at
    n = collections.Counter(); out = []; CUT = {}
    for c in C:
        q = next((k for k in c['said'] if k.get('from') and N.search(k['words'])), c['said'][0])
        if not N.search(q['words']) or not W(N.sub('', q['words'])): continue
        n['calls'] += 1; want = W(N.sub('', q['words'])); nxt = min((j['from'] for k in C for j in k['said'] if k is not c and j.get('from') and j['from'] > q['from']), default=q['to'] + 40000); near = [x for x in L.values() if x['t'] <= q['to'] + 2500 and x['last'] >= q['from'] and x['v'] or q['to'] + 2500 < x['t'] < min(nxt, q['to'] + 40000) and x['v'] and (x['v'].get('called') or {}).get('open') and N.search((x['w'] or [''])[0]) and max(len(want & W(w)) / len(want) for w in x['w'] or ['']) >= .5]
        # a question cut out of a line that ran on is a line of its own, begun only as the long one was cut: found by its words, whenever it settled before the next call
        late = [x for x in L.values() if x not in near and q['to'] < x['t'] <= min(q['to'] + 30000, nxt) and x['v'] and x['at'] < nxt and x['w'] and len(want & W(x['w'][-1])) / len(want) >= .5]
        cut = [x for x in late if (x['v'].get('called') or {}).get('open')]
        if cut and not any((x['v'].get('called') or {}).get('open') and max([len(want & W(w)) / len(want) for w in x['w']] + [0]) >= .5 for x in near): CUT[c['id']] = (round((cut[0]['at'] - q['to']) / 1000, 1), [a[1][:50] for a in A.get(cut[0]['id'], [])][:1])
        op = [x for x in near if (x['v'].get('called') or {}).get('open')]
        good = lambda x: max([len(want & W(w)) / len(want) for w in x['w']] + [0])
        name = [x for x in op if x['v']['called'].get('why') == 'name']; words = [x for x in op if good(x) >= .5]
        k = 'by its name' if name else 'by the words' if words else 'only another line' if op else 'not taken'
        n[k] += 1; full = [x for x in name + words if good(x) >= .5]
        if k != 'by its name' or not full: out.append((c['id'], f(q['from']), q['words'][:48], k, [((x['w'] or [''])[-1][-90:], x['v']['called'].get('why') or x['v'].get('said_to')) for x in near][-3:], [a[1][:60] for x in op for a in A.get(x['id'], [])][:1]))
    if CUT: print(os.path.basename(d.rstrip('/')), 'counted as not taken, but cut out of a long line and taken behind it (s after the call):', CUT if V else {k: v[0] for k, v in CUT.items()}, file=sys.stderr)
    print(os.path.basename(d.rstrip('/')), dict(n)); [print('    ', *(o if V else (o[0], o[1], o[3], [w for _, w in o[4]]))) for o in out]
