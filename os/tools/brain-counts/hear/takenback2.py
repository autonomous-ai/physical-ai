"""Lines called by the lamp's name in their first words, whose whole words have another name or none: what became of them, and who was meant. takenback2.py PATTERN..."""
import json,os,re,sys,glob,gzip,collections
from concurrent.futures import ProcessPoolExecutor
T=lambda t:set(re.findall(r"[a-z0-9']+",(t or '').lower())); L=re.compile(r"\blamp\b",re.I)
def one(d):
    f=d+'cases.jsonl'; out=[]; seen=set()
    try:
        for l in (open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt')):
            c=json.loads(l); B={}; F={}; O={}; W={}
            for e in c['events']:
                b=e['b'] or {}; k=b.get('line')
                if not k: continue
                if e['t']=='hearing/line':
                    if b.get('final'):
                        if not b.get('again') or b['again']=='coming': F.setdefault(k,b.get('words') or '')
                    elif b.get('words') and L.search(b['words']): W[k]=b['words']
                if e['t']=='call/verdict':
                    if b['called'].get('why')=='name' and not b.get('settled') and k not in F: B[k]=1
                    if b.get('settled'): O.setdefault(k,b['called'].get('open'))
            for k in B:
                w=F.get(k)
                if w is None or L.search(w) or k in seen or k not in W: continue
                seen.add(k); q=T(w)|T(W[k]); s=max((x for x in c['said'] if x.get('from')),key=lambda x:len(q&T(x['words'])),default=None)
                mine=bool(s) and len(q&T(s['words']))>=min(3,len(T(s['words']))); out.append((d.split('/')[-2],k[-3:],'a played call' if mine and L.search(s['words'][:14]) else 'another played line' if mine else 'the room',O.get(k),W[k][-70:],w[-70:]))
    except Exception: pass
    return out
if __name__=='__main__':
    D=sorted({d for p in sys.argv[1:] for d in glob.glob(os.path.expanduser(f'~/lamp-camera/{p}/')) if glob.glob(d+'cases.jsonl*')})
    with ProcessPoolExecutor(6) as e: X=[x for v in e.map(one,D) for x in v]
    print(len(D),'lists',len(X),'lines'); 
    for k,n in sorted(collections.Counter((x[2],{True:'taken all the same',False:'left alone',None:'no verdict'}[x[3]]) for x in X).items()): print(n,*k)
    for x in X:
        if x[2]!='a played call' or not x[3]: print(*x,sep=' | ')
