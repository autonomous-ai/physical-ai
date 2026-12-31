"""Lines in which the lamp spoke and no voice was asked: how much of them lies outside its own sound. Numbers only."""
import gzip,json,sys,collections
def iv(run):
    L={};S=[];off=[]
    for l in gzip.open(run+'/bus.jsonl.gz','rt'):
        h=l[:60]
        if '"speaker/played"' in h or '"voice/state"' in h: m=json.loads(l); S.append((m['at'],m['t'],m['b']))
        elif '"hearing/line"' in h:
            m=json.loads(l);b=m['b']; o=L.setdefault(b['line'],dict(v=False)); o['v']|=bool((b.get('sound') or {}).get('voice')); o['s']=b.get('start_us')
            if b.get('words'): o['w']=1
        elif '"call/verdict"' in h:
            m=json.loads(l);b=m['b']; off.append(m['at']-b['at_us']/1000)
            if b.get('line') and b.get('ended_us'): L.setdefault(b['line'],dict(v=False))['e']=b['ended_us']
    off.sort(); return L,S,off[len(off)//2]
T=collections.Counter(); free=[]; first=True
for run in sys.argv[1:]:
    L,S,off=iv(run); sp=[];on=None
    if first: print(collections.Counter(t for _,t,_ in S), next((b for _,t,b in S if t=='speaker/played'),None)); first=False
    for t,k,b in S:
        if k!='voice/state': continue
        if b.get('state')=='speaking' and on is None: on=t
        elif b.get('state')!='speaking' and on is not None: sp.append((on,t+300)); on=None
    for o in L.values():
        if o['v'] or not o.get('w') or not o.get('s') or not o.get('e'): continue
        a,e=o['s']/1000+off,o['e']/1000+off
        hit=[(max(a,x),min(e,y)) for x,y in sp if x<e and y>a]
        if not hit: continue
        edges=[a]+[z for h in hit for z in h]+[e]; gaps=[edges[i+1]-edges[i] for i in range(0,len(edges),2)]
        free.append(max(gaps)/1000)
free.sort(); n=len(free); print('lines',n,{f'>={s} s free of the lamp':sum(f>=s for f in free) for s in(.5,.8,1.0,1.8)},'middle',round(free[n//2],2))
