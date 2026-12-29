"""Lines played to the lamp without its name: at each pause, did the judge have them for somebody else, and would "have they finished?" behind a "for me" have been asked in time? half_is_no.py RUN...
Counts alone and the lists' own ids. By `call/pause` (`asked`, `to_others`, yes/no), `call/verdict`, and the world's `conversation_open` where the list kept it."""
import sys, os, json, re, collections
sys.path[:0] = [os.path.join(os.path.dirname(os.path.abspath(__file__)), d) for d in ('../sure', '../sure_sound')]; import sure_lines as q, gzip, base64
def pauses(run):
    p = os.path.join(run, 'lamp', 'call_pause.jsonl'); p = p if os.path.exists(p) else p + '.gz'
    with (gzip.open if p.endswith('gz') else open)(p, 'rt') as f:
        for l in f:
            try: r = json.loads(l); yield r['header']['at_unix_ms'], 'call/pause', json.loads(base64.b64decode(r['payload_b64']))
            except (ValueError, KeyError): pass
G = collections.defaultdict(list); T = collections.Counter()
for run in sys.argv[1:]:
    Q = list(pauses(run)); T['call/pause'] += len(Q)
    for l in q.opened(os.path.join(run, 'cases.jsonl')):
        c = json.loads(l); S = c.get('said') or []; E = [(e['at'], e['t'], e['b']) for e in c['events'] if e.get('b')]; T.update(t for _, t, _ in E if t.startswith(('call/', 'world/')))
        for i, s in enumerate(S):
            if re.search(r'\blamp\b', s['words'], re.I): continue
            end = S[i + 1]['from'] if i + 1 < len(S) else s['to'] + 12000; X = [(a, t, b) for a, t, b in E + Q if s['from'] <= a < end]
            w = [b.get('conversation_open') for a, t, b in E if t == 'world/state' and a <= s['from'] + 200]; talk = bool(w[-1]) if w else None
            P = [(a, b) for a, t, b in X if t == 'call/pause' and not b.get('leaves')]; asked = sorted({b['until_us'] for a, b in P if b['finished'] == 'asked'})
            others = {b['until_us'] for a, b in P if b.get('to_others')}; V = [(b['called'].get('open'), bool(b.get('settled'))) for a, t, b in X if t == 'call/verdict']; taken = any(o and z for o, z in V)
            G[os.path.basename(run.rstrip('/')).split('-', 1)[1], str(c.get('kind')), talk].append((c['id'] + ('' if not i else f'/{i + 1}'), len(asked), len(others), bool(asked) and asked[-1] in others, taken))
print(dict(T))
for k, r in sorted(G.items(), key=str): print(f'{k[0]:12} {k[1][:44]:44} talk open {str(k[2]):5} | lines {len(r):3} asked at a pause {sum(x[1] > 0 for x in r):3} | told for others at a pause {sum(x[2] > 0 for x in r):3}, at the last one {sum(x[3] for x in r):3} | taken {sum(x[4] for x in r):3}, of the told ones {sum(x[4] for x in r if x[2]):3}')
M = [x for (l, k, w), r in G.items() if l in ('friend24', 'pm-evening') or k in ('goes on', 'answers it') for x in r]; O = [x for (l, k, w), r in G.items() if l == 'whom50' and k not in ('goes on', 'answers it', 'called among others') for x in r]
for n, r in (('meant for the lamp', M), ('not meant for it', O)): print(f'{n}: {len(r)} lines | for others at a pause {sum(x[2] > 0 for x in r)}, at the last pause asked about {sum(x[3] for x in r)} | taken {sum(x[4] for x in r)}, of these for others at a pause before {sum(x[4] and x[2] > 0 for x in r)}, at the last one {sum(x[4] and x[3] for x in r)}')
