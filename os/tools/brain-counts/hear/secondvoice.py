"""Each call played over the lamp's own voice: was it taken, and did another voice (the lamp by the window) talk in the same line? secondvoice.py [-v] RUN..."""
import json,os,re,sys,gzip,collections
from concurrent.futures import ProcessPoolExecutor
T=lambda t:re.findall(r"[a-z0-9']+",(t or '').lower()); G=lambda w:{tuple(w[i:i+3]) for i in range(len(w)-2)}
def rd(d,n): return open(d+n,errors='replace') if os.path.exists(d+n) else gzip.open(d+n+'.gz','rt',errors='replace')
def one(r):
    d=os.path.expanduser(f'~/lamp-camera/{r}/'); C=[json.loads(l) for l in rd(d,'cases.jsonl')]; S={}; PL=[]; out=[]
    for l in rd(d,'bus.jsonl'):
        h=l[:60]
        if '"voice/saying"' in h: b=json.loads(l)['b']; S.setdefault(b['of'],{})[b['at']]=b['words']
        elif '"speaker/played"' in h:
            e=json.loads(l); b=e['b']
            if b.get('of') and b.get('to',0)>b.get('from',0): PL.append(e['at'])
    own=set()
    for v in S.values(): own|=G(T(' '.join(v[k] for k in sorted(v))))
    PL.sort(); import bisect
    mine=set(); L={}; V=collections.defaultdict(list)
    for c in C:
        for s in c['said']:
            if isinstance(s,dict): mine|=G(T(s['words']))
        for e in c['events']:
            b=e['b'] or {}
            if e['t']=='hearing/line' and b.get('line'):
                x=L.setdefault(b['line'],dict(a=e['at'],z=e['at'],w='')); x['z']=max(x['z'],e['at']) if b.get('again')!='better' else x['z']
                if b.get('final') and not x['w']: x['w']=b.get('words') or ''
            elif e['t']=='call/verdict' and b.get('settled') and b.get('line'): V[b['line']].append((e['at'],b))
    for c in C:
        for s in c['said']:
            if not isinstance(s,dict) or not s.get('from') or not s.get('to') or not re.match(r'\W*(hey\W+)?lamp\b',s['words'],re.I): continue
            n=bisect.bisect_right(PL,s['from']+900)-bisect.bisect_left(PL,s['from']-900)
            if n<25: continue
            q=set(T(s['words'])); X=[(k,x) for k,x in L.items() if x['a']<=s['to']+1500 and x['z']>=s['from']-200]
            other=sum(len(G(T(x['w']))-mine-own) for _,x in X)
            took=any((v['called'] or {}).get('open') and len(q&set(T(L[k]['w'])))>=min(2,len(q)) for k,_ in X for _,v in V[k])
            out.append((r,c['id'],s['words'][:60],took,other,[x['w'][:90] for _,x in X]))
    return out
if __name__=='__main__':
    v='-v' in sys.argv; R=[a for a in sys.argv[1:] if a!='-v']; tot=collections.Counter()
    with ProcessPoolExecutor(6) as e:
        for o in e.map(one,R):
            if not o: continue
            k=collections.Counter(('second voice' if x[4]>=3 else 'its own alone','taken' if x[3] else 'lost') for x in o); tot+=k; print(o[0][0],{' '.join(a):b for a,b in k.items()})
            for x in o:
                if v and not x[3]: print('   lost',x[1],x[2],'| other',x[4],x[5])
    print('ALL',{' '.join(a):b for a,b in sorted(tot.items())})
