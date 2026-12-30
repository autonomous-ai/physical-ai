"""bare_greeting.py [--played] RECORD[,HH:MM-HH:MM] …: "hey", "hi" or "hello" and nothing behind it, with a sound of 0.8 like the lamp's name: a call by its name, by a rule, and nobody is asked. How often does it happen, and is it right?
Lines called by the name in which no reading ever had "lamp" (nor "lamb", "lam"), apart by: some reading's last sentence is the bare greeting, or a greeting and a word begun "la". --played: the record is a list of ours, each such line is held against the played calls. Times, scores, counts; never a word."""
import sys, os, re, gzip, json, datetime, collections
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S'); LAMP = re.compile(r'\bla(mp|mb|m)s?\b', re.I)
BARE = re.compile(r'(^|[.,!?]\s*)(hey|hi|hello)\W*$', re.I); LA = re.compile(r'(^|[.,!?]\s*)(hey|hi|hello)\W+la\w*', re.I); CALL = re.compile(r'\b(hey|hi|hello)\W+lamp', re.I)
def find(p): return p if os.path.isfile(p) or not os.path.exists(p + '/cases.jsonl') and not os.path.exists(p + '/cases.jsonl.gz') else next(p + '/bus.jsonl' + e for e in ('', '.gz') if os.path.exists(p + '/bus.jsonl' + e))
def said(p):
    q = next((p + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(p + n)), None)
    return [(s['from'], s['to']) for x in (gzip.open(q, 'rt') if q.endswith('.gz') else open(q)) if x.strip() for s in json.loads(x).get('said') or [] if s.get('from') and CALL.search(s['words'])] if q else []
if __name__ == '__main__':
    A = sys.argv[1:]; pl = '--played' in A; tot = collections.Counter()
    for a in [x for x in A if x not in ('--played', '-v')]:
        p, _, w = a.partition(','); p = os.path.expanduser(p.rstrip('/')); F, U = w.split('-') if w else ('00:00', '24:00'); L, V = {}, {}; S = said(p) if pl else []
        for at, t, b in messages(find(p), ('hearing/line', 'call/verdict')):
            if not F <= T(at)[:5] < U: continue
            if t == 'hearing/line':
                x = L.setdefault(b['line'], [at, at, []]); x[1] = at
                if (b.get('words') or '').strip(): x[2].append(b['words'].strip())
            elif b.get('settled'): V[b['line']] = b
        n = collections.Counter(calls=len(S))
        for l, x in L.items():
            v = V.get(l); c = (v or {}).get('called') or {}
            if not c.get('open') or c.get('why') != 'name' or not x[2]: continue
            n['by name'] += 1
            if any(LAMP.search(q) for q in x[2]): n['"lamp" read'] += 1; continue
            k = 'bare greeting' if any(BARE.search(q) for q in x[2]) else 'greeting + la' if any(LA.search(q) for q in x[2]) else 'other'
            hit = any(a0 - 500 <= x[1] and x[0] <= z + 1500 for a0, z in S); n[k] += 1
            if pl: n[k + (', a played call' if hit else ', NO call')] += 1
            if '-v' in A: print('  ', T(x[0]), k, v.get('score'), hit)
        tot += n; print(os.path.basename(p), dict(n))
    print('TOGETHER', dict(tot))
