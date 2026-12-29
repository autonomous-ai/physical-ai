"""put_to_sleep.py FOLDER…: each line that asks the lamp to go to sleep, on the lamp: was it awake (gate/senses), did the gate take the sleep within 25 s, how long after the line's last sound, what was said. Computer voice only."""
import sys, os, re, gzip, json, glob, base64, datetime
f = lambda a: datetime.datetime.fromtimestamp(a / 1e3).strftime('%H:%M:%S'); R = []; SHOW = os.environ.get('SHOW'); Z = re.compile(r'\b(go to sleep|got? (just )?(to )?(sleep|leave)|go sleep|sleep now|good ?night)\b', re.I)
def rows(d, topics):
    p = d + '/bus.jsonl.gz'
    if os.path.exists(p):
        from lines import messages
        yield from ((at, t, b) for at, t, b in messages(p, topics)); return
    for t in topics:
        for p in sorted(glob.glob(d + '/lamp/' + t.replace('/', '_') + '.jsonl*')):
            for l in (gzip.open(p, 'rt') if p.endswith('.gz') else open(p)):
                x = json.loads(l)
                if x.get('header') and 'payload_b64' in x:
                    try: yield x['header']['at_unix_ms'], t, json.loads(base64.b64decode(x['payload_b64']))
                    except ValueError: pass
for d in sys.argv[1:]:
    d = os.path.expanduser(d).rstrip('/'); M = sorted(rows(d, ('gate/senses', 'hearing/line', 'call/verdict', 'voice/line')), key=lambda m: m[0]); G = []; L = {}; V = []
    for at, t, b in M:
        if t == 'gate/senses':
            k = 'asleep' if b.get('why') in ('put_to_sleep', 'like_its_name') else 'awake' if b.get('open') else 'shut:' + str(b.get('why'))
            if not G or G[-1][1] != k: G.append((at, k))
        elif t == 'hearing/line' and b.get('words'):
            x = L.setdefault(b['line'], dict(t=at, w=[], u=0)); x['last'] = at; x['w'].append(b['words'])
        elif t == 'voice/line': V.append((at, b.get('text')))
    st = lambda at: ([k for a, k in G if a <= at] or ['?'])[-1]; n = [0, 0]; T = []
    print('##', os.path.basename(d), 'sleeps begun', sum(k == 'asleep' for _, k in G[1:]), 'state changes', len(G))
    Q = [x for _, x in sorted(L.items(), key=lambda z: z[1]['t']) if any(Z.search(w) for w in x['w'])]
    for j, x in enumerate(Q):
        s0 = st(x['t'] - 300); nx = Q[j + 1]['t'] if j + 1 < len(Q) else x['last'] + 25000
        on = next((a for a, k in G if a > x['t'] and k == 'awake'), 0) if s0 == 'asleep' else x['t']
        sl = next((a for a, k in G if k == 'asleep' and a > on and a < nx), None) if on else None
        nm = any(re.search(r'\blamp', w, re.I) for w in x['w'][-1:]); R.append((os.path.basename(d), s0, bool(sl), nm, sl and (sl - x['last']) / 1000))
        if not sl or SHOW: print('  ', f(x['t']), 'was', s0, '| asleep', f'{(sl - x["last"]) / 1000:+.1f}' if sl else 'NO, before the next request', '|', x['w'][-1][:60], '| says', [v for a, v in V if x['last'] - 3000 <= a <= min(nx, x['last'] + 12000)][:1])
import statistics as S
for s0 in ('awake', 'asleep'):
    for nm in (True, False):
        r = [x for x in R if x[1] == s0 and x[3] == nm]; t = sorted(x[4] for x in r if x[2])
        if r: print('SUM was', s0, '| name in the last words', nm, '|', sum(x[2] for x in r), 'of', len(r), '| s after last reading: middle', round(S.median(t), 1) if t else None, 'most', t and round(t[-1], 1))
print('others', [x for x in R if x[1] not in ('awake', 'asleep')])
