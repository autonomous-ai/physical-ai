"""Is the world state true? Each change of a source topic must stand in world/state (how soon, or never), and nothing may stand there that no source said.
usage: worldtruth.py RUN… [-v]"""
import json,sys,collections,statistics,time
runs=[a for a in sys.argv[1:] if a!='-v']; V='-v' in sys.argv; T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))
g=lambda d,*k:(g(d.get(k[0]) or {},*k[1:]) if len(k)>1 else (d or {}).get(k[0])) if isinstance(d,dict) else None
def last(w,kind):
    for e in reversed(g(w,'happened','entries') or []):
        if e.get(kind): return e
    return None
SRC={ # field: (topic, key of the source message (None = says nothing of it), key of the world)
 'own light':('light/state',lambda b:(b.get('colour'),b.get('level'),b.get('on')),lambda w:tuple(g(w,'signals','own_light',k) for k in('colour','level','on'))),
 'air':('air/state',lambda b:(b.get('co2_ppm'),b.get('dust'),b.get('feel')),lambda w:tuple(g(w,'air',k) for k in('co2_ppm','dust','feel'))),
 'line being said':('hearing/turn',lambda b:(b.get('line'),b.get('state')),lambda w:(g(w,'signals','turn','line'),g(w,'signals','turn','state'))),
 'verdict':('call/verdict',lambda b:(b.get('line'),bool(g(b,'called','open')),bool(b.get('settled'))) if b.get('line') else None,lambda w:(g(w,'signals','verdict','line'),bool(g(w,'signals','verdict','called','open')),bool(g(w,'signals','verdict','settled')))),
 'work':('tasks/progress',lambda b:tuple(sorted((t.get('id'),t.get('status')) for t in b.get('tasks') or [])),lambda w:tuple(sorted((t.get('id'),t.get('status')) for t in g(w,'self','tasks') or []))),
 'words heard':('hearing/line',lambda b:(b.get('line'),(b.get('words') or '').strip()) if b.get('final') and b.get('again')!='coming' else None,lambda w:(lambda e:(e.get('ref'),(g(e,'heard','words') or '').strip()) if e else None)(last(w,'heard'))),
 'words said':('voice/line',lambda b:(b.get('text') or '').strip()[:40] or None,lambda w:(lambda e:(g(e,'said','text') or '').strip()[:40] if e else None)(last(w,'said'))),
}
tot={f:collections.Counter() for f in SRC}; lat={f:[] for f in SRC}; gone=[]
for R in runs:
    cur={f:None for f in SRC}; hist={f:[] for f in SRC}; wk={f:None for f in SRC}; pend={f:None for f in SRC}; wt=0
    by=collections.defaultdict(list)
    for f,(t,_,_) in SRC.items(): by[t].append(f)
    for l in open(R+'/bus.jsonl',errors='replace'):
        i=l.find('"',6); t=l[7:l.find('"',7)]
        if t=='world/state':
            d=json.loads(l); w=d['b']; at=d['at']; wt=at
            for f,(_,_,kw) in SRC.items():
                k=kw(w)
                if pend[f] and k==pend[f][1]: lat[f].append(at-pend[f][0]); tot[f]['right']+=1; pend[f]=None
                if k!=wk[f]:
                    if k is not None and hist[f] and k not in [h[1] for h in hist[f][-40:]] and wk[f] is not None: tot[f]['said by nobody']+=1; gone.append((f,R,T(at),str(k)[:110])) 
                    wk[f]=k
        elif t in by:
            d=json.loads(l); at=d['at']
            for f in by[t]:
                k=SRC[f][1](d['b'])
                if k is None or k==cur[f]: continue
                if pend[f]:
                    if at-pend[f][0]>=1000 and wt>pend[f][0]: tot[f]['never']+=1; gone.append((f,R,T(pend[f][0]),'NEVER '+str(pend[f][1])[:110]))
                    else: tot[f]['too short to tell']+=1
                pend[f]=(at,k) if hist[f] else None; cur[f]=k; hist[f].append((at,k))
                if wk[f]==k: 
                    if pend[f]: tot[f]['right']+=1; lat[f].append(0); pend[f]=None
for f in SRC:
    v=sorted(lat[f]); n=tot[f]; print(f'{f:16s} changes {n["right"]+n["never"]:5d} · in the world state {n["right"]:5d} · never {n["never"]:3d} · said by nobody {n["said by nobody"]:3d} · middle {int(statistics.median(v)) if v else "-"} ms, nine in ten {v[int(len(v)*.9)] if v else "-"} ms, longest {v[-1] if v else "-"} ms')
r=sum(tot[f]['right'] for f in SRC); n=r+sum(tot[f]['never'] for f in SRC); print('ALL',r,'of',n)
if V:
    for x in gone[:60]: print('  ',*x)
