"""Where was the name heard at 0.9 or more at night and no call of ours played? By what sounded just then: our lamp's own voice, one of our Mac's lines, or neither. others.py SESSION... ; numbers. Also how long after its first 0.9 a hearing has its last word."""
import sys,os,json,datetime,collections,gzip,glob,re
from cut import rows
def said():
    P=[]
    for f in glob.glob(os.path.expanduser('~/lamp-camera/*/cases.jsonl*')):
        if os.path.getmtime(f)<1798300000: continue
        for l in (gzip.open if f.endswith('gz') else open)(f,'rt',errors='replace'):
            try: c=json.loads(l)
            except Exception: continue
            P+=[(s['from'],s['to'],s.get('words') or '') for s in c.get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to')]
    return sorted(P)
def of(s,P):
    N={}; off=None
    for h,b in rows(s+'/name_heard.jsonl'):
        off=h['at_unix_ms']-h['at_us']/1000; x=N.setdefault(b['hearing'],dict(first=None,last=None,end=None,s=0)); x['s']=max(x['s'],b['score'])
        if b['score']>=.9 and x['first'] is None: x['first']=h['at_us']; x['end']=h['at_us']-b.get('ago_ms',0)*1000
        if not b.get('rising'): x['last']=h['at_us']
    V=[]; on=None
    for h,b in rows(s+'/voice_now.jsonl'):
        sp=bool(b.get('speaking') or b.get('said') or b.get('line') or b.get('state') in('speaking','saying'))
        V.append((h['at_us'],sp,b))
    return N,off,V
if __name__=='__main__':
    P=said(); L=[]; T=collections.Counter(); hrs=collections.Counter(); k0=None
    for s in sys.argv[1:]:
        N,off,V=of(s,P)
        if V and k0 is None: k0=1; print('voice/now looks like',{k:type(v).__name__ for k,v in V[len(V)//2][2].items()})
        for k,x in N.items():
            if x['first'] is None: continue
            if x['last']: L.append((x['last']-x['first'])/1000)
            ms=k/1000+off; near=[p for p in P if p[0]-1500<=ms<=p[1]+1500]
            g='a call' if any(re.search(r'\blamp\b',p[2],re.I) for p in near) else 'another line of ours' if near else 'nothing of ours'; T[g]+=1
            if g=='nothing of ours': hrs[datetime.datetime.fromtimestamp(ms/1000).strftime('%d %Hh')]+=1
    L.sort(); print(T,'| last word after the first 0.9, ms: middle',L[len(L)//2],'9 in 10',L[int(.9*len(L))]); print(sorted(hrs.items()))
