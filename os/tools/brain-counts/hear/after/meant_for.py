"""whom_from_further's answers by what each line was played for: for the lamp, a stop, for others.   meant_for.py ASKS.json OUT.jsonl WHOSE.jsonl CASES.jsonl[.gz]…   counts alone"""
import sys,json,re,gzip,glob,os,collections,math; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from whom_from_further import *
X=json.load(open(sys.argv[1])); R={(r['n'],r['way'],r['turn']):r['text'] for r in map(json.loads,open(sys.argv[2]))}
at={r['line']:r['at_ms'] for r in map(json.loads,open(sys.argv[3]))}; lo,hi=min(at[x['line']] for x in X)-6e5,max(at[x['line']] for x in X)+6e5
C=[]
for p in sys.argv[4:]:
    if not lo-7.2e6<os.path.getmtime(p)*1000<hi+9e7: continue
    for l in (gzip.open if p.endswith('.gz') else open)(p,'rt'):
        h=l[:l.find('"events"')].rstrip().rstrip(',')+'}'
        try:c=json.loads(h)
        except ValueError: continue
        for k,s in enumerate(c.get('said') or []):
            if s.get('from') and lo<s['from']<hi: C.append((s['from'],s.get('to') or s['from'],p.split('/')[-2],c['id'],c.get('kind'),c.get('want'),k,s.get('voice'),s['words'],c['said'][0].get('voice')))
print(len(C),'played sentences'); w=lambda s:set(re.findall(r'[a-z0-9]+',s.lower())); out={}
for i,x in enumerate(X):
    t=at[x['line']]; h=re.findall(r'(?:heard|said): "(.*)"$',x['further'])[0]; B=[c for c in C if c[0]-3500<=t<=c[1]+3500]
    B=sorted(B,key=lambda c:(-len(w(c[8])&w(h)),abs(c[0]-t)))
    out[i]=(B[0],h) if B else None
s=lambda i,w:sum(word(R[i,w,t])=='lamp' for t in(0,1))
g=lambda o:'unknown' if not o else 'a stop' if 'stopped in' in str(o[0][4]) else 'for it' if o[0][4]=='to the lamp, over its voice' or 'the same one goes on' in str(o[0][4]) else 'for others'
for n in('for it','a stop','for others'):
    I=[i for i,o in out.items() if g(o)==n]; r=[n,len(I),'of',2*len(I)]
    for way in WAYS:
        d=[s(i,way)-s(i,'today') for i in I]; u=sum(x>0 for x in d); v=sum(x<0 for x in d); m=u+v; r+=[way,sum(s(i,way) for i in I),f'up {u} down {v} p {min(1,2*sum(math.comb(m,k) for k in range(min(u,v)+1))/2**m) if m else 1:.2f}']
    print(*r,'| both times lamp',[sum(s(i,way)==2 for i in I) for way in WAYS],'| lamp took',sum(X[i]['lamp'] for i in I))
