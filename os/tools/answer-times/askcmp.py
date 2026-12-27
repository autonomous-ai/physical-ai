import gzip,json,re,os,statistics as st,datetime,collections
P=re.compile(r'an ask: ([^,]+), told (\d+) bytes, functions (\d+), lines (\d+); (\d+) tokens, (\d+) known from before,?(?: (\d+) in the answer)?; headers at (\d+) ms, begun at (\d+) ms')
q=lambda v:(round(st.median(v)),round(sorted(v)[int(len(v)*.9)]))
R={}
for d,f in (('7v1-a3a77b0dc8','1556'),('7v1-a3a77b0dc8','1643'),('7v1-a3a77b0dc8','1730'),('7v2-71719bd5bc','2006'),('7v2-71719bd5bc','2053')):
    K=collections.defaultdict(list)
    for l in gzip.open(os.path.expanduser(f'~/lamp-sessions/{d}/loud-{f}-mind.json.gz'),'rt'):
        r=json.loads(l);m=r.get('MESSAGE');x=isinstance(m,str) and P.search(m)
        if x:
            g=x.groups(); K[g[0]].append((int(r['__REALTIME_TIMESTAMP'])/1e6,*[int(y or 0) for y in g[1:]]))
    R[f]=K
    print('==',f)
    for k in ('the talk','who a line is for','whether they have finished'):
        v=K[k]
        if not v: print(k,'-');continue
        print(f'{k:28} n {len(v):4} bytes {q([a[1] for a in v])} functions {q([a[2] for a in v])} tokens {q([a[4] for a in v])} known {q([a[5] for a in v])} headers {q([a[7] for a in v])} begun {q([a[8] for a in v])}')
T=R['2006']['the talk']; h=lambda x:datetime.datetime.fromtimestamp(x).strftime('%H:%M')
b=collections.defaultdict(list)
for a in T: b[int(a[0]//300)].append(a[8])
print({h(k*300):(len(v),round(st.median(v))) for k,v in b.items()})
print('-----')
for f,K in R.items():
    T=K['the talk']; print(f,'functions:',collections.Counter(a[2] for a in T).most_common(6))
    c=collections.Counter('all' if a[5]/a[4]>.9 else 'half' if a[5]/a[4]>.4 else 'quarter' if a[5]>6000 else 'none' for a in T); print('   known',dict(c))
    for n in ('all','half','quarter','none'):
        v=[a for a in T if ('all' if a[5]/a[4]>.9 else 'half' if a[5]/a[4]>.4 else 'quarter' if a[5]>6000 else 'none')==n]
        if len(v)>3: print('   ',n,len(v),'headers',q([a[7] for a in v]),'begun',q([a[8] for a in v]))
T=R['2006']['the talk']; last=None
for a in T:
    if a[2]!=last: print(h(a[0]),datetime.datetime.fromtimestamp(a[0]).strftime(':%S'),'functions',a[2]); last=a[2]
# excess of the talk over a small question near in time
for f,K in R.items():
    S=sorted(K['who a line is for']+K['whether they have finished']); e=[]
    for a in K['the talk']:
        n=[s[8] for s in S if abs(s[0]-a[0])<60]
        if len(n)>=3: e.append(a[8]-st.median(n))
    print(f,'talk begins later than a small question by',q(e),len(e))
print('=====')
for n,lo,hi in (('small set',44000,46000),('big set',53900,55000)):
    v=[a for a in T if lo<a[2]<hi]; print(n,len(v),'tokens',q([a[4] for a in v]),'headers',q([a[7] for a in v]),'begun',q([a[8] for a in v]))
    s=[x[8] for x in R['2006']['who a line is for'] if v[0][0]<=x[0]<=v[-1][0]]; print('   small question then',q(s),len(s))
print('#####')
D=datetime.datetime
def w(f,a,b):
    A,B=(D(2026,12,27,*x).timestamp() for x in (a,b))
    for k in ('the talk','who a line is for','whether they have finished'):
        v=[x for x in R[f][k] if A<=x[0]<=B]
        print(f,k,len(v),'headers',q([x[7] for x in v]),'begun',q([x[8] for x in v]),'known',q([x[5] for x in v]),'tokens',q([x[4] for x in v])) if len(v)>3 else print(f,k,len(v))
w('1643',(17,1),(17,12)); w('1730',(17,1),(17,12)); w('2006',(20,40),(20,51))
for f,K in R.items():
    b=collections.defaultdict(list)
    for a in K['who a line is for']+K['whether they have finished']: b[int(a[0]//300)].append(a[8])
    print(f,'small per 5 min',{h(k*300):(len(v),round(st.median(v))) for k,v in sorted(b.items())})
