import json,sys,re,collections
import deeds
R=[json.loads(l) for l in open(sys.argv[1])]; A=collections.OrderedDict()
for r in R:
    x=A.setdefault((r['i'],r['new']),dict(words=[],called=False))
    if r['round']==1: x['called']=any(n==deeds.D[r['i']][2] for n,_ in r['calls'])
    if r['said']: x['words'].append(r['said'])
T=collections.Counter()
for (i,new),x in A.items():
    d=deeds.D[i]; t=' '.join(x['words']); n=len(t.split()); good=n<=3 if d[0]=='seen' else 0<n<=4 if d[0]=='timer' else bool(re.search(d[4],t,re.I)); k='new' if new else 'today'
    T[k,d[0],'of']+=1; T[k,d[0],'good']+=good; T[k,d[0],'called']+=x['called']; T[k,d[0],'words']+=n
    print(k,d[0],'ok ' if good else 'NO ',x['called'],d[1],'|',t[:200])
for k in ('today','new'):
    for w in ('seen','timer','must'): print(k,w,'good',T[k,w,'good'],'of',T[k,w,'of'],'called',T[k,w,'called'],'words, mean',round(T[k,w,'words']/max(1,T[k,w,'of']),1))
