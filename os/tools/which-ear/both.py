"""Which microphone names a sound right? Twenty sounds played beside a lamp and recorded at both (26 Dec, #12992), in ten window
positions: by the learned layer at the base, at the head, and by both together; and by the plain model.

    both.py KINDS FOLDER    KINDS: os/crates/ears/src/named_kinds.txt. FOLDER: the recording's features, on the team's own Mac alone.
    rule.py KINDS FOLDER    the plain names as contract 0.370 tells them"""
import csv,pickle,collections,sys
import numpy as np
S=sys.argv[2].rstrip('/')+'/'
sc,m,K=pickle.load(open(S+'train/layer00.pkl','rb')); T3={'laughter','music','speech','other','room'}; ix=[i for i,k in enumerate(K) if k not in T3]; NM=[K[i] for i in ix]
sg=lambda a:1/(1+np.exp(-np.clip(a,-60,60))); names521=open(sys.argv[1]).read().splitlines()
def q(F): return m.predict_proba(sc.transform(F[:,:1024]))[:,ix],sg(F[:,1024:])[:,[0,132,13]]
def told(v,t): return np.where((v>.5)&(v>t.max(1,keepdims=True)),v,0)
def ways(F1,F2):
    (v1,t1),(v2,t2)=q(F1),q(F2); a,b=told(v1,t1),told(v2,t2); s=(b.max(1)>a.max(1))[:,None]; hi=np.maximum(t1,t2); lo=np.minimum(t1,t2)
    lo_=lambda p:np.log(np.clip(p,1e-6,1-1e-6)/(1-np.clip(p,1e-6,1-1e-6)))
    agree=np.where((v1.argmax(1)==v2.argmax(1))[:,None]&((a>0)|(b>0)),np.maximum(v1,v2),0)
    # both layers as two witnesses: their odds for each kind added up
    add=sg(lo_(v1)+lo_(v2)-lo_(np.full(1,1/len(K)))); mean=(v1+v2)/2
    return {'base':(a,t1),'head':(b,t2),'surer':(np.where(s,b,a),hi),'both say it':(agree,lo),'odds added':(told(add,lo),lo),'mean':(told(mean,lo),lo)}
def names(a,t):
    s={NM[i] for i in np.flatnonzero(a.max(0)>0)}
    if (t[:,2]>.05).any(): s.add('laughter')
    if (t[:,1]>.6).any(): s.add('music')
    return s
RAW={'alarm':'Alarm|Telephone|Ringtone|Buzzer|Smoke detector|Fire alarm|Beep|Siren|clock','door':'Door|Slam|Doorbell','laughter':'augh|Giggle|Chuckle|Snicker','keys':'Keys jangling|Jingle','knock':'Knock|Tap','music':'usic|Guitar|Piano|instrument|Drum','typing':'Typing|keyboard|Typewriter','cups':'Dishes|Cutlery|Chink|Glass','cough':'Cough|Throat','dog':'Dog|Bark|Bow-wow|Yip|Howl|Growling|Whimper|Domestic animals'}
import re
place=set([494,*range(500,507),520]); keep=[i for i in range(521) if i not in place]
D=np.load(S+'twenty-b/both.npz'); P=list(csv.DictReader(open(S+'twenty-b/x/played.csv'))); B0=max(float(D['t1']),float(D['t2'])); Z=np.load(S+'twenty-b/ten.npz')
R=collections.defaultdict(list); H=collections.Counter(); ph=collections.defaultdict(list)
for o in range(10):
    F={i:Z[f'F{i}_{o}'] for i in(1,2)}; n=min(map(len,F.values())); F={i:f[:n] for i,f in F.items()}; ins=np.zeros(n,bool); J={}
    for p in P:
        s,e=float(p['begin_unix_s'])-B0-o*.05,float(p['end_unix_s'])-B0-o*.05; J[p['n']]=[i for i in range(n) if i*.5+.98>=s+.15 and i*.5<=e+.4]; ins[J[p['n']]]=1
    for w,(a,t) in ways(F[1],F[2]).items():
        r=x=0
        for p in P: g=names(a[J[p['n']]],t[J[p['n']]]); r+=p['kind'] in g; x+=len(g-{p['kind']}); H[w,p['kind']+p['n']]+=p['kind'] in g
        R[w].append((r,x,int((a.max(1)>0)[~ins].sum())))
    for i,w in((1,'raw base'),(2,'raw head')):
        L=sg(F[i][:,1024:]); r=x=0
        for p in P:
            g=set()
            for j in J[p['n']]:
                for k in keep:
                    if L[j,k]>.5: g.add(names521[k])
            ok=any(re.search(RAW[p['kind']],y) for y in g); bad=[y for y in g if not re.search(RAW[p['kind']],y)]; r+=ok; x+=bool(bad); H[w,p['kind']+p['n']]+=ok
            if p['kind']=='alarm' and o==0: ph[p['n'],w]=sorted(((round(float(L[J[p['n']],k].max()),2),names521[k]) for k in keep),reverse=True)[:4]
        R[w].append((r,x,int((L[:,keep]>.5).any(1)[~ins].sum())))
print('way            right mean (min-max) | wrong | half seconds named in the pauses')
for w,v in R.items(): v=np.array(v); print(f'{w:12} {v[:,0].mean():.1f} ({v[:,0].min()}-{v[:,0].max()}) | {v[:,1].mean():.1f} | {v[:,2].sum()/10:.1f}   ',{k[1]:c for k,c in sorted(H.items()) if k[0]==w and c})
for k,v in ph.items(): print(k,v)
a,b=np.load(S+'own/r0609f.npz'),np.load(S+'own/m2jf.npz'); ta,tb=a['t'],b['t']; i=np.array([np.abs(tb-x).argmin() for x in ta]); good=np.abs(tb[i]-ta)<.13; W=ways(a['F'][good],b['F'][i][good])
print('06:09, minutes',round(good.sum()/120,1),'half seconds with a false name',{w:int((x.max(1)>0).sum()) for w,(x,_) in W.items()})
M=pickle.load(open(S+'twenty-b/made480.pkl','rb')); G=collections.defaultdict(collections.Counter)
for k,_,_,F1,F2 in M:
    n=min(len(F1),len(F2))
    for w,(x,_) in ways(F1[:n],F2[:n]).items(): s={NM[i] for i in np.flatnonzero(x.max(0)>0)}; G[w]['right']+=k in s; G[w]['wrong']+=bool(s-{k}); G[w]['kinds']+=k in NM
print('480 laid over noise',{w:dict(g) for w,g in G.items()})
