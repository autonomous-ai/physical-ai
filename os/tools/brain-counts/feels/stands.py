"""Of the feelings a new line took off the ring while the lamp still spoke: does its voice stand still, or wait for its next words, before it says on? By `voice/state`. Asks no model, prints nobody's words."""
import json,gzip,os,glob,collections
from concurrent.futures import ProcessPoolExecutor
def go(d):
    p=(glob.glob(d+'/bus.jsonl')+glob.glob(d+'/bus.jsonl.gz'))[0]; op=gzip.open if p.endswith('.gz') else open
    last=None;new={};sp=None;D=[];F=[];n=0
    for l in op(p,'rt',errors='replace'):
        h=l[:56]
        if '"speaker/played"' in h: sp=json.loads(l)['at']; continue
        if not any(x in h for x in('"world/state"','"hearing/turn"','"voice/state"')): continue
        try: r=json.loads(l)
        except Exception: continue
        t,b,at=r['t'],r['b'],r['at']
        if t=='hearing/turn': new.setdefault(b['line'],at)
        elif t=='voice/state':
            n+=1; s=(b.get('state') or b.get('voice') or b.get('now'),bool(b.get('holds')))
            if not F or F[-1][1:]!=s: F.append((at,)+s)
        else:
            f=((b.get('self') or {}).get('mood') or {}).get('felt'); k=f and f['kind']
            if last and not k and sp and at-sp<150 and any(at-600<=a<=at for a in new.values()): D.append(at)
            last=k
    out=[]
    for at in D:
        i=max((i for i,f in enumerate(F) if f[0]<=at-300),default=0); seq=[]
        for f in F[i:]:
            if f[1]=='resting' or f[0]>at+60000: break
            seq.append(f)
        out.append((os.path.basename(d),[(round((f[0]-at)/1000,1),f[1]+('+holds' if f[2] else '')) for f in seq][:7]))
    return n,out
if __name__=='__main__':
    D=[os.path.expanduser('~/lamp-camera/'+x) for x in 'i1-askskills28 i1-feels24long i1-feels24m i1-first18v i1-goon6 i1-habits10 i1-habits20 i1-persons24 i1-skillswitch18 i1-timers12 j1-feels24m'.split()]
    with ProcessPoolExecutor(5) as x: Q=list(x.map(go,D))
    print('voice/state read:',sum(n for n,_ in Q)); A=[o for _,q in Q for o in q]
    c=collections.Counter()
    for _,s in A:
        k=[x[1] for x in s]; c['stands still, then says on' if any(a=='listening+holds' and 'speaking' in k[i:] for i,a in enumerate(k)) else 'waits for its next words, then says on' if any(a=='thinking+holds' and 'speaking' in k[i:] for i,a in enumerate(k)) else 'sounds on to its end']+=1
    print(len(A),dict(c))
    says,cut=[],[]
    for _,q in A:
        i=next((i for i,x in enumerate(q) if x[1]=='listening+holds'),None)
        if i is None: continue
        nxt=next((x for x in q[i+1:] if x[1]!='listening+holds'),(60,''))
        (says if nxt[1]=='speaking' else cut).append(round(nxt[0]-q[i][0],1))
    for name,l in(('it says on',says),('it is cut',cut)):
        l.sort(); print(name,len(l),'times, after',l[len(l)//2] if l else None,'s in the middle, nine of ten within',l[int(.9*len(l))] if l else None)
