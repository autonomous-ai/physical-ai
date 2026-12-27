"""Lines played to somebody else who is called by a name: 'Lamp' in the first settled words, in the whole ones."""
import json,os,re,glob,gzip,collections
from concurrent.futures import ProcessPoolExecutor
T=lambda t:set(re.findall(r"[a-z0-9']+",(t or '').lower())); L=re.compile(r"\blamp\b",re.I); C=re.compile(r"^\W*(hey|hi|ok|okay|oh)?\W*(lamp)\b",re.I); N=re.compile(r"^\W*(hey|hi|hello|ok|okay|oh)\W+([A-Z][a-z]+)|^\W*([A-Z][a-z]+), ")
def one(d):
    f=d+'cases.jsonl'; o=[]
    try:
        for l in (open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt')):
            c=json.loads(l)
            for s in c['said']:
                if not s.get('from') or L.search(s['words']) or not N.search(s['words']): continue
                P={};F={}
                for e in c['events']:
                    b=e['b'] or {}
                    if e['t']!='hearing/line' or not b.get('words') or len(T(b['words'])&T(s['words']))<min(3,len(T(s['words']))): continue
                    if b.get('final'): F[b['line']]=b['words']
                    else: P[b['line']]=P.get(b['line'],False) or bool(L.search(b['words'][:20]))
                for k,w in F.items(): o.append((d.split('/')[-2],bool(P.get(k)),bool(L.search(w[:20])),s['words'][:50],w[:60]))
    except Exception: pass
    return o
if __name__=='__main__':
    D=[d for d in glob.glob(os.path.expanduser('~/lamp-camera/*/')) if glob.glob(d+'cases.jsonl*')]
    with ProcessPoolExecutor(6) as e: X=[x for v in e.map(one,D) for x in v]
    print(len(D),'lists',len(X),'lines to somebody else by name; (Lamp first, Lamp in the end):',collections.Counter((x[1],x[2]) for x in X)); print(collections.Counter(x[3] for x in X).most_common(12))
    for x in X:
        if x[1] or x[2]: print(*x)
